use std::path::Path;

use domain::all_game_cache::AllGameCacheOne;
use domain::game_matcher::{
    config::IGNORE_GAME_ID, registration_title_score, resolve_purchase_title, ScanTitleIndex,
};
use sqlx::{SqliteConnection, SqlitePool};

use super::works::registration_candidates;
use crate::work_registration::matching::local_match_score;

pub(super) async fn repair(pool: &SqlitePool, data_root: &Path) -> anyhow::Result<()> {
    repair_v1(pool, data_root).await?;
    repair_v2(pool, data_root).await?;
    Ok(())
}

async fn repair_v1(pool: &SqlitePool, data_root: &Path) -> anyhow::Result<()> {
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM sqlite_schema WHERE name = 'pending_work_registration_repairs'
        )",
    )
    .fetch_one(pool)
    .await?;
    if !pending {
        return Ok(());
    }

    let mut tx = pool.begin().await?;
    let ids: Vec<i32> =
        sqlx::query_scalar("SELECT erogamescape_id FROM pending_work_registration_repairs")
            .fetch_all(&mut tx)
            .await?;
    let image_root = resolve_image_root(&mut tx, data_root).await?;

    for id in ids {
        let candidates = registration_candidates(&mut tx, id).await?;
        let [first, second] = candidates.as_slice() else {
            continue;
        };
        let (store, local) = if first.has_store {
            (first, second)
        } else {
            (second, first)
        };
        if !store.has_store
            || store.has_local
            || local.has_store
            || !local.has_local
            || local_match_score(
                &store.title,
                &[local.local_source.as_deref(), local.install_path.as_deref()],
            ) == 0
        {
            continue;
        }

        let from = &store.work_id.value;
        let to = &local.work_id.value;
        if has_user_files(data_root, from)? {
            continue;
        }
        if parent_packs_conflict(&mut tx, from, to).await? {
            continue;
        }
        for folder in ["game-icons", "thumbnails"] {
            let dir = image_root.join(folder);
            carry_over_image(&mut tx, &dir, from, to).await?;
        }
        merge_work_registration(&mut tx, from, to).await?;
    }

    sqlx::query("DROP TABLE pending_work_registration_repairs")
        .execute(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

struct RepairCandidate {
    work_id: String,
    title: String,
    has_store: bool,
    has_local: bool,
    local_source: Option<String>,
    install_path: Option<String>,
    created_at: String,
    has_user_data: bool,
}

async fn repair_v2(pool: &SqlitePool, data_root: &Path) -> anyhow::Result<()> {
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM sqlite_schema WHERE name = 'pending_work_registration_repairs_v2'
        )",
    )
    .fetch_one(pool)
    .await?;
    if !pending {
        return Ok(());
    }

    let mut tx = pool.begin().await?;
    let image_root = resolve_image_root(&mut tx, data_root).await?;

    // フェーズ1: カタログ未連携の DMM / DLsite 作品へタイトル一致で EGS ID を補完する。
    let cache_rows: Vec<(i32, String)> = sqlx::query_as("SELECT id, gamename FROM all_game_caches")
        .fetch_all(&mut tx)
        .await?;
    if !cache_rows.is_empty() {
        let catalog: Vec<AllGameCacheOne> = cache_rows
            .into_iter()
            .map(|(id, gamename)| AllGameCacheOne::new(id, gamename))
            .collect();
        let index = ScanTitleIndex::new(&catalog, &IGNORE_GAME_ID);
        let unlinked_stores: Vec<(String, String)> = sqlx::query_as(
            "SELECT w.id, w.title FROM works w
             WHERE (EXISTS (SELECT 1 FROM dmm_works d WHERE d.work_id = w.id)
                 OR EXISTS (SELECT 1 FROM dlsite_works dl WHERE dl.work_id = w.id))
               AND NOT EXISTS (SELECT 1 FROM work_erogamescape_map m WHERE m.work_id = w.id)",
        )
        .fetch_all(&mut tx)
        .await?;
        for (work_id, title) in unlinked_stores {
            if let Some(egs_id) = resolve_purchase_title(index.find(&title)) {
                sqlx::query(
                    "INSERT OR IGNORE INTO work_erogamescape_map (work_id, erogamescape_id)
                     VALUES (?1, ?2)",
                )
                .bind(&work_id)
                .bind(egs_id)
                .execute(&mut tx)
                .await?;
            }
        }
    }

    // フェーズ2: 同一 EGS ID を持つ重複登録を、パス・タイトル一致とユーザーデータ保護を確認したうえで統合する。
    let duplicated_egs_ids: Vec<i32> = sqlx::query_scalar(
        "SELECT erogamescape_id
         FROM work_registration_candidates
         GROUP BY erogamescape_id
         HAVING count(*) > 1",
    )
    .fetch_all(&mut tx)
    .await?;

    for egs_id in duplicated_egs_ids {
        let rows: Vec<(
            String,
            String,
            bool,
            bool,
            Option<String>,
            Option<String>,
            String,
        )> = sqlx::query_as(
            "SELECT c.work_id, c.title, c.has_store, c.has_local, c.local_source, c.install_path, w.created_at
             FROM work_registration_candidates c
             JOIN works w ON w.id = c.work_id
             WHERE c.erogamescape_id = ?1",
        )
        .bind(egs_id)
        .fetch_all(&mut tx)
        .await?;
        if rows.len() < 2 {
            continue;
        }
        let mut candidates = Vec::with_capacity(rows.len());
        for (work_id, title, has_store, has_local, local_source, install_path, created_at) in rows {
            let has_user_data = has_user_files(data_root, &work_id)?;
            candidates.push(RepairCandidate {
                work_id,
                title,
                has_store,
                has_local,
                local_source,
                install_path,
                created_at,
                has_user_data,
            });
        }
        candidates.sort_by(|a, b| {
            b.has_user_data
                .cmp(&a.has_user_data)
                .then_with(|| (b.has_local && b.has_store).cmp(&(a.has_local && a.has_store)))
                .then_with(|| b.has_local.cmp(&a.has_local))
                .then_with(|| b.has_store.cmp(&a.has_store))
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.work_id.cmp(&b.work_id))
        });

        let primary = &candidates[0];
        let primary_paths = [
            primary.local_source.as_deref(),
            primary.install_path.as_deref(),
        ];

        for other in &candidates[1..] {
            if other.has_user_data {
                continue;
            }
            if parent_packs_conflict(&mut tx, &other.work_id, &primary.work_id).await? {
                continue;
            }
            let other_paths = [other.local_source.as_deref(), other.install_path.as_deref()];
            let matched = if primary.has_local || other.has_local {
                local_match_score(&primary.title, &other_paths)
                    .max(local_match_score(&other.title, &primary_paths))
                    > 0
            } else {
                registration_title_score(&primary.title, &other.title) > 0
            };
            if !matched {
                continue;
            }

            for folder in ["game-icons", "thumbnails"] {
                let dir = image_root.join(folder);
                carry_over_image(&mut tx, &dir, &other.work_id, &primary.work_id).await?;
            }
            merge_work_registration(&mut tx, &other.work_id, &primary.work_id).await?;
        }
    }

    sqlx::query("DROP TABLE pending_work_registration_repairs_v2")
        .execute(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn resolve_image_root(
    conn: &mut SqliteConnection,
    data_root: &Path,
) -> Result<std::path::PathBuf, sqlx::Error> {
    let image_root: Option<String> =
        sqlx::query_scalar("SELECT image_storage_dir FROM app_settings WHERE id = 1")
            .fetch_optional(conn)
            .await?
            .flatten();
    Ok(image_root
        .as_deref()
        .filter(|path| !path.trim().is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| data_root.to_path_buf()))
}

fn has_user_files(data_root: &Path, work_id: &str) -> std::io::Result<bool> {
    // 作品IDをファイル名に使うユーザーデータは、DBだけでは安全に統合できない。
    Ok(data_root.join("game-memos").join(work_id).try_exists()?
        || data_root
            .join("play-histories")
            .join(format!("{work_id}.jsonl"))
            .try_exists()?)
}

async fn parent_packs_conflict(
    conn: &mut SqliteConnection,
    from: &str,
    to: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM work_parent_packs a JOIN work_parent_packs b
              ON a.work_id = ?1 AND b.work_id = ?2
            WHERE (a.parent_pack_store_id, a.parent_pack_category, a.parent_pack_subcategory)
               <> (b.parent_pack_store_id, b.parent_pack_category, b.parent_pack_subcategory)
        )",
    )
    .bind(from)
    .bind(to)
    .fetch_one(conn)
    .await
}

async fn carry_over_image(
    conn: &mut SqliteConnection,
    dir: &Path,
    from: &str,
    to: &str,
) -> anyhow::Result<()> {
    let old_path = dir.join(format!("{from}.png"));
    let new_path = dir.join(format!("{to}.png"));
    if new_path.try_exists()? {
        return Ok(());
    }
    let new_path = new_path.to_string_lossy();
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM save_image_queue WHERE dst_path = ? AND finished_at IS NULL
        )",
    )
    .bind(new_path.as_ref())
    .fetch_one(&mut *conn)
    .await?;
    if pending {
        return Ok(());
    }

    let old_path_exists = old_path.try_exists()?;
    let old_path = old_path.to_string_lossy();
    if old_path_exists {
        sqlx::query(
            "INSERT INTO save_image_queue (src, src_type, dst_path, preprocess)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(old_path.as_ref())
        .bind(domain::save_image_queue::ImageSrcType::Path as i32)
        .bind(new_path.as_ref())
        .bind(domain::save_image_queue::ImagePreprocess::None as i32)
        .execute(conn)
        .await?;
    } else {
        sqlx::query(
            "UPDATE save_image_queue SET dst_path = ?1
             WHERE dst_path = ?2 AND finished_at IS NULL",
        )
        .bind(new_path.as_ref())
        .bind(old_path.as_ref())
        .execute(conn)
        .await?;
    }
    Ok(())
}

async fn merge_work_registration(
    conn: &mut SqliteConnection,
    from: &str,
    to: &str,
) -> Result<(), sqlx::Error> {
    for statement in [
        "UPDATE dmm_works SET work_id = ?1 WHERE work_id = ?2",
        "UPDATE dlsite_works SET work_id = ?1 WHERE work_id = ?2",
        "UPDATE work_download_paths SET work_id = ?1 WHERE work_id = ?2",
        "UPDATE work_parent_packs SET work_id = ?1 WHERE work_id = ?2
         AND NOT EXISTS (SELECT 1 FROM work_parent_packs WHERE work_id = ?1)",
        "UPDATE OR IGNORE work_local_sources SET work_id = ?1 WHERE work_id = ?2",
        "UPDATE work_installs SET work_id = ?1 WHERE work_id = ?2
         AND NOT EXISTS (SELECT 1 FROM work_installs WHERE work_id = ?1)",
        "UPDATE work_lnks SET work_id = ?1 WHERE work_id = ?2
         AND NOT EXISTS (SELECT 1 FROM work_lnks WHERE work_id = ?1)",
        "INSERT INTO work_plays (work_id, last_play_at, created_at, updated_at)
         SELECT ?1, last_play_at, created_at, updated_at FROM work_plays WHERE work_id = ?2
         ON CONFLICT (work_id) DO UPDATE SET
            last_play_at = max(last_play_at, excluded.last_play_at),
            created_at = min(created_at, excluded.created_at),
            updated_at = max(updated_at, excluded.updated_at)",
        "INSERT INTO work_likes (work_id, like_at, created_at, updated_at)
         SELECT ?1, like_at, created_at, updated_at FROM work_likes WHERE work_id = ?2
         ON CONFLICT (work_id) DO UPDATE SET
            like_at = max(like_at, excluded.like_at),
            created_at = min(created_at, excluded.created_at),
            updated_at = max(updated_at, excluded.updated_at)",
        "UPDATE works SET
            is_hidden = max(is_hidden, (SELECT is_hidden FROM works WHERE id = ?2)),
            created_at = min(created_at, (SELECT created_at FROM works WHERE id = ?2))
         WHERE id = ?1",
    ] {
        sqlx::query(statement)
            .bind(to)
            .bind(from)
            .execute(&mut *conn)
            .await?;
    }
    sqlx::query("DELETE FROM works WHERE id = ?")
        .bind(from)
        .execute(conn)
        .await?;
    Ok(())
}
