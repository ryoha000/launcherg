use std::path::Path;

use sqlx::{SqliteConnection, SqlitePool};

use super::works::registration_candidates;
use crate::work_registration::matching::local_match_score;

pub(super) async fn repair(pool: &SqlitePool, data_root: &Path) -> anyhow::Result<()> {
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
    let image_root: Option<String> =
        sqlx::query_scalar("SELECT image_storage_dir FROM app_settings WHERE id = 1")
            .fetch_optional(&mut tx)
            .await?
            .flatten();
    let image_root = image_root
        .as_deref()
        .filter(|path| !path.trim().is_empty())
        .map(Path::new)
        .unwrap_or(data_root);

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
        // 作品IDをファイル名に使うユーザーデータは、DBだけでは安全に統合できない。
        if data_root.join("game-memos").join(from).try_exists()?
            || data_root
                .join("play-histories")
                .join(format!("{from}.jsonl"))
                .try_exists()?
        {
            continue;
        }
        if parent_packs_conflict(&mut tx, from, to).await? {
            continue;
        }
        for folder in ["game-icons", "thumbnails"] {
            let dir = image_root.join(folder);
            carry_over_image(&mut tx, &dir, from, to).await?;
        }
        merge_store_registration(&mut tx, from, to).await?;
    }

    sqlx::query("DROP TABLE pending_work_registration_repairs")
        .execute(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(())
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

async fn merge_store_registration(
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
