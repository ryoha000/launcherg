mod registrations;

use domain::repository::work_lnk::{NewWorkLnk, WorkLnk as DomainWorkLnk, WorkLnkRepository};
use domain::work_link_pending_exe::WorkLinkPendingExeRepository;
use domain::{
    repository::works::{
        DlsiteWorkRepository, DmmWorkRepository, LocalRegistrationSnapshot, NewLocalRegistration,
        NewStoreWork, StoreRegistration, WorkRegistrationCandidate, WorkRepository,
    },
    works::{
        DlsiteWork, DmmWork, NewDlsiteWork, NewDmmWork, NewWork, NewWorkLike, Work, WorkDetails,
        WorkLike,
    },
    Id, StrId,
};
use sqlx::{query_as, FromRow, Row};

use crate::sqliterepository::{
    models::works::{WorkDetailsRow, WorkLinkPendingExeRow, WorkLnkRow, WorkTable},
    sqliterepository::RepositoryImpl,
};

// 同じ作品の商品が複数ある場合は各ストアの先に登録した1件を採用し、直積を避ける。
// ダウンロード先のIDとパスは同じ最新行から取得する。
const WORK_DETAILS_SELECT: &str = r#"
    SELECT
        w.id   as work_id,
        w.title as work_title,
        w.is_hidden,
        COALESCE(ce.created_at, w.created_at) as registered_at,
        dw.id   as dmm_id,
        dw.store_id as dmm_store_id,
        dw.category as dmm_category,
        dw.subcategory as dmm_subcategory,
        wpp.parent_pack_store_id as parent_dmm_store_id,
        wpp.parent_pack_category as parent_dmm_category,
        wpp.parent_pack_subcategory as parent_dmm_subcategory,
        wem.erogamescape_id as egs_erogamescape_id,
        ei.gamename_ruby as egs_info_gamename_ruby,
        ei.brandname as egs_info_brandname,
        ei.brandname_ruby as egs_info_brandname_ruby,
        ei.sellday as egs_info_sellday,
        ei.is_nukige as egs_info_is_nukige,
        ei.created_at as egs_info_created_at,
        ei.updated_at as egs_info_updated_at,
        wt.thumbnail_width as cet_width,
        wt.thumbnail_height as cet_height,
        wi.install_at as install_install_at,
        wi.original_path as install_original_path,
        wp.last_play_at as play_last_play_at,
        lw.id   as dlsite_id,
        lw.store_id as dlsite_store_id,
        lw.category as dlsite_category,
        wdp.id as latest_path_id,
        wdp.download_path as latest_path_download_path,
        wl.id as like_id,
        wl.like_at as like_like_at,
        wl.created_at as like_created_at,
        wl.updated_at as like_updated_at
"#;

// 詳細と一覧の代表商品・最新パスの選択条件は必ず揃える。
const WORK_DETAILS_FROM: &str = r#"
    FROM works w
    -- V3で移行した作品のworks.created_atは移行日時のため、元の登録日時を優先する。
    LEFT JOIN collection_elements ce ON ce.id = w.id
    LEFT JOIN dmm_works dw ON dw.id = (
        SELECT id FROM dmm_works WHERE work_id = w.id ORDER BY id LIMIT 1
    )
    LEFT JOIN work_erogamescape_map wem ON wem.work_id = w.id
    LEFT JOIN erogamescape_information ei ON ei.id = wem.erogamescape_id
    LEFT JOIN work_thumbnails AS wt ON wt.work_id = w.id
    LEFT JOIN work_installs AS wi ON wi.work_id = w.id
    LEFT JOIN work_plays AS wp ON wp.work_id = w.id
    LEFT JOIN work_parent_packs wpp ON wpp.work_id = w.id
    LEFT JOIN dlsite_works lw ON lw.id = (
        SELECT id FROM dlsite_works WHERE work_id = w.id ORDER BY id LIMIT 1
    )
    LEFT JOIN work_download_paths wdp ON wdp.id = (
        SELECT id FROM work_download_paths WHERE work_id = w.id ORDER BY id DESC LIMIT 1
    )
    LEFT JOIN work_likes wl ON wl.work_id = w.id
"#;

const UNLINKED_PURCHASE: &str = "
    NOT EXISTS (SELECT 1 FROM work_erogamescape_map m WHERE m.work_id = w.id)
    AND (EXISTS (SELECT 1 FROM dmm_works d WHERE d.work_id = w.id)
        OR EXISTS (SELECT 1 FROM dlsite_works l WHERE l.work_id = w.id))";

impl WorkRepository for RepositoryImpl<Work> {
    async fn set_hidden(
        &mut self,
        work_ids: Vec<StrId<Work>>,
        hidden: bool,
    ) -> anyhow::Result<Vec<StrId<Work>>> {
        let ids: Vec<_> = work_ids.into_iter().map(|id| id.value).collect();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let changed: Vec<String> = sqlx::query_scalar(
                        "UPDATE works SET is_hidden = ?1, updated_at = CURRENT_TIMESTAMP
                         WHERE is_hidden <> ?1 AND id IN (SELECT value FROM json_each(?2))
                         RETURNING id",
                    )
                    .bind(hidden)
                    .bind(serde_json::to_string(&ids)?)
                    .fetch_all(conn)
                    .await?;
                    Ok(changed.into_iter().map(StrId::new).collect())
                })
            })
            .await
    }

    async fn update_title(&mut self, work_id: StrId<Work>, title: &str) -> anyhow::Result<()> {
        let title = title.to_owned();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE works SET title = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
                    )
                    .bind(title)
                    .bind(work_id.value)
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }
    async fn local_registration_snapshot(
        &mut self,
        keys: &[(String, Option<i32>)],
    ) -> anyhow::Result<LocalRegistrationSnapshot> {
        if keys.is_empty() {
            return Ok(LocalRegistrationSnapshot::default());
        }
        let sources =
            serde_json::to_string(&keys.iter().map(|(path, _)| path).collect::<Vec<_>>())?;
        let count = keys.len();
        let catalog = keys.iter().filter_map(|(_, id)| *id).collect();
        self.executor
            .with_conn(move |conn| {
                Box::pin(registrations::local_snapshot(conn, sources, count, catalog))
            })
            .await
    }

    async fn insert_local_registrations(
        &mut self,
        rows: Vec<NewLocalRegistration>,
    ) -> anyhow::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(move |conn| Box::pin(registrations::insert_local(conn, rows)))
            .await
    }

    async fn list_local_registrations(
        &mut self,
    ) -> anyhow::Result<Vec<domain::repository::works::LocalWorkRegistration>> {
        let rows: Vec<(String, String, Option<i32>, String)> = self.executor.with_conn(|conn| {
            Box::pin(async move {
                Ok(sqlx::query_as("SELECT w.id, w.title, m.erogamescape_id, p.path FROM works w JOIN (SELECT work_id, original_path AS path FROM work_installs UNION SELECT work_id, lnk_path AS path FROM work_lnks UNION SELECT work_id, source_path AS path FROM work_local_sources) p ON p.work_id = w.id LEFT JOIN work_erogamescape_map m ON m.work_id = w.id ORDER BY w.id, p.path").fetch_all(conn).await?)
            })
        }).await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, title, egs_id, path)| domain::repository::works::LocalWorkRegistration {
                    work_id: StrId::new(id),
                    title,
                    egs_id,
                    path,
                },
            )
            .collect())
    }

    async fn find_store_registrations(
        &mut self,
        dmm_ids: Vec<String>,
        dlsite_ids: Vec<String>,
    ) -> anyhow::Result<Vec<StoreRegistration>> {
        use domain::service::work_registration::UniqueWorkKey;

        if dmm_ids.is_empty() && dlsite_ids.is_empty() {
            return Ok(Vec::new());
        }
        let dmm = serde_json::to_string(&dmm_ids)?;
        let dlsite = serde_json::to_string(&dlsite_ids)?;
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    // DMM の subcategory は NOT NULL。両ストアで商品IDが同じ場合も別々に返す。
                    let rows = query_as::<_, (String, String, Option<String>, String, Option<i32>)>(
                "SELECT s.store_id, s.category, s.subcategory, s.work_id, m.erogamescape_id
                 FROM dmm_works s LEFT JOIN work_erogamescape_map m ON m.work_id = s.work_id
                 WHERE s.store_id IN (SELECT value FROM json_each(?))
                 UNION ALL
                 SELECT s.store_id, s.category, NULL, s.work_id, m.erogamescape_id
                 FROM dlsite_works s LEFT JOIN work_erogamescape_map m ON m.work_id = s.work_id
                 WHERE s.store_id IN (SELECT value FROM json_each(?))"
            ).bind(dmm).bind(dlsite).fetch_all(conn).await?;
                    Ok(rows
                        .into_iter()
                        .map(|(store_id, category, subcategory, id, erogamescape_id)| {
                            StoreRegistration {
                                key: match subcategory {
                                    Some(subcategory) => UniqueWorkKey::Dmm {
                                        store_id,
                                        category,
                                        subcategory,
                                    },
                                    None => UniqueWorkKey::Dlsite { store_id, category },
                                },
                                work_id: StrId::new(id),
                                erogamescape_id,
                            }
                        })
                        .collect())
                })
            })
            .await
    }

    async fn find_registration_candidates(
        &mut self,
        erogamescape_id: i32,
    ) -> anyhow::Result<Vec<WorkRegistrationCandidate>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move { registration_candidates(conn, erogamescape_id).await })
            })
            .await
    }
    async fn insert_store_works(&mut self, rows: Vec<NewStoreWork>) -> anyhow::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(move |conn| Box::pin(registrations::insert_store(conn, rows)))
            .await
    }

    async fn upsert(&mut self, new_work: &NewWork) -> anyhow::Result<StrId<Work>> {
        let title = new_work.title.clone();
        let work_id = uuid::Uuid::new_v4().to_string();
        let id = self
            .executor
            .with_conn(|conn| {
                let work_id = work_id.clone();
                Box::pin(async move {
                    let (id,): (String,) = sqlx::query_as(
                        r#"INSERT INTO works (id, title) VALUES (?, ?)
                       RETURNING id"#,
                    )
                    .bind(work_id)
                    .bind(title)
                    .fetch_one(conn)
                    .await?;
                    Ok::<String, anyhow::Error>(id)
                })
            })
            .await?;

        Ok(StrId::new(id))
    }

    async fn find_by_title(&mut self, title: &str) -> anyhow::Result<Option<Work>> {
        let title = title.to_string();
        let row: Option<WorkTable> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<WorkTable> =
                        query_as(r#"SELECT id, title FROM works WHERE title=? LIMIT 1"#)
                            .bind(title)
                            .fetch_optional(conn)
                            .await?;
                    Ok(row)
                })
            })
            .await?;

        Ok(row.map(|t| t.try_into()).transpose()?)
    }

    async fn list_unlinked_purchases(&mut self) -> anyhow::Result<Vec<Work>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let sql =
                        format!("SELECT w.id, w.title FROM works w WHERE {UNLINKED_PURCHASE}");
                    let rows = sqlx::query(&sql)
                        .try_map(|row: sqlx::sqlite::SqliteRow| {
                            Ok(Work {
                                id: StrId::new(row.try_get(0)?),
                                title: row.try_get(1)?,
                            })
                        })
                        .fetch_all(conn)
                        .await?;
                    Ok(rows)
                })
            })
            .await
    }

    async fn link_unmapped_purchases(
        &mut self,
        matches: Vec<(Work, i32)>,
    ) -> anyhow::Result<usize> {
        if matches.is_empty() {
            return Ok(0);
        }
        let data: Vec<_> = matches
            .into_iter()
            .map(|(work, id)| (work.id.value, work.title, id))
            .collect();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let sql = format!(
                        "INSERT INTO work_erogamescape_map (work_id, erogamescape_id)
                 SELECT w.id, json_extract(j.value, '$[2]') FROM json_each(?) j
                 JOIN works w ON w.id = json_extract(j.value, '$[0]')
                 WHERE w.title = json_extract(j.value, '$[1]') AND {UNLINKED_PURCHASE}
                 ON CONFLICT(work_id) DO NOTHING"
                    );
                    let result = sqlx::query(&sql)
                        .bind(serde_json::to_string(&data)?)
                        .execute(conn)
                        .await?;
                    Ok(result.rows_affected() as usize)
                })
            })
            .await
    }

    async fn list_entries(&mut self) -> anyhow::Result<Vec<domain::works::WorkListEntry>> {
        use domain::works::{DmmPackKey, WorkListEntry, WorkThumbnailSize};

        // 多数の列を1セルずつ SQLx で複製せず、1作品分の表示項目だけをまとめて転送する。
        // json_array とフィールドの順序を揃える。日時の旧形式は従来の SQLx のデコーダーで扱う。
        #[derive(serde::Deserialize)]
        struct Fields {
            id: String,
            title: String,
            hidden: i64,
            dmm: Option<String>,
            dlsite: Option<String>,
            pack_id: Option<String>,
            pack_category: Option<String>,
            pack_subcategory: Option<String>,
            erogamescape_id: Option<i32>,
            gamename_ruby: Option<String>,
            brandname: Option<String>,
            brandname_ruby: Option<String>,
            sellday: Option<String>,
            is_nukige: Option<i64>,
            width: Option<i32>,
            height: Option<i32>,
            has_path: i64,
        }

        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let sql = format!(
                        r#"
                SELECT json_array(
                    w.id, w.title, w.is_hidden, dw.store_id, lw.store_id,
                    wpp.parent_pack_store_id, wpp.parent_pack_category, wpp.parent_pack_subcategory,
                    wem.erogamescape_id, ei.gamename_ruby, ei.brandname, ei.brandname_ruby,
                    ei.sellday, ei.is_nukige, wt.thumbnail_width, wt.thumbnail_height,
                    COALESCE(wdp.download_path <> '', 0)
                ) AS fields, COALESCE(ce.created_at, w.created_at) AS registered_at,
                    wl.like_at, wi.install_at, wp.last_play_at
                {WORK_DETAILS_FROM}
                ORDER BY w.id
            "#
                    );
                    let rows = sqlx::query(&sql)
                        .try_map(|row: sqlx::sqlite::SqliteRow| {
                            let local = |dt: chrono::NaiveDateTime| {
                                dt.and_utc().with_timezone(&chrono::Local)
                            };
                            let fields: Fields = serde_json::from_str(row.try_get("fields")?)
                                .map_err(|err| sqlx::Error::Decode(Box::new(err)))?;
                            let parent_pack = match (
                                fields.pack_id,
                                fields.pack_category,
                                fields.pack_subcategory,
                            ) {
                                (Some(store_id), Some(category), Some(subcategory)) => {
                                    Some(DmmPackKey {
                                        store_id,
                                        category,
                                        subcategory,
                                    })
                                }
                                _ => None,
                            };
                            Ok(WorkListEntry {
                                work: Work {
                                    id: StrId::new(fields.id),
                                    title: fields.title,
                                },
                                is_hidden: fields.hidden != 0,
                                dmm_store_id: fields.dmm,
                                dlsite_store_id: fields.dlsite,
                                parent_pack,
                                erogamescape_id: fields.erogamescape_id,
                                gamename_ruby: fields.gamename_ruby,
                                brandname: fields.brandname,
                                brandname_ruby: fields.brandname_ruby,
                                sellday: fields.sellday,
                                is_nukige: fields.is_nukige.map(|flag| flag != 0),
                                has_path: fields.has_path != 0,
                                like_at: row.try_get::<Option<_>, _>("like_at")?.map(local),
                                install_at: row.try_get::<Option<_>, _>("install_at")?.map(local),
                                last_play_at: row
                                    .try_get::<Option<_>, _>("last_play_at")?
                                    .map(local),
                                registered_at: local(row.try_get("registered_at")?),
                                thumbnail_size: fields
                                    .width
                                    .zip(fields.height)
                                    .map(|(w, h)| WorkThumbnailSize::new(w, h)),
                            })
                        })
                        .fetch_all(conn)
                        .await?;
                    Ok(rows)
                })
            })
            .await
    }

    async fn list_all_details(&mut self) -> anyhow::Result<Vec<WorkDetails>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let sql = format!("{WORK_DETAILS_SELECT} {WORK_DETAILS_FROM} ORDER BY w.id");
                    let rows = sqlx::query(&sql)
                        .try_map(|row: sqlx::sqlite::SqliteRow| {
                            WorkDetailsRow::from_row(&row).map(WorkDetails::from)
                        })
                        .fetch_all(conn)
                        .await?;
                    Ok(rows)
                })
            })
            .await
    }

    async fn find_details_by_work_id(
        &mut self,
        work_id: StrId<Work>,
    ) -> anyhow::Result<Option<WorkDetails>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let sql = format!("{WORK_DETAILS_SELECT} {WORK_DETAILS_FROM} WHERE w.id = ?");
                    let row: Option<WorkDetailsRow> = query_as(&sql)
                        .bind(work_id.value)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row.map(WorkDetails::from))
                })
            })
            .await
    }

    async fn find_work_ids_by_erogamescape_ids(
        &mut self,
        erogamescape_ids: &[i32],
    ) -> anyhow::Result<Vec<(i32, StrId<Work>)>> {
        if erogamescape_ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids = serde_json::to_string(erogamescape_ids)?;
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows = query_as::<_, (i32, String)>(
                        "SELECT erogamescape_id, work_id FROM work_erogamescape_map
                 WHERE erogamescape_id IN (SELECT value FROM json_each(?))",
                    )
                    .bind(ids)
                    .fetch_all(conn)
                    .await?;
                    Ok(rows
                        .into_iter()
                        .map(|(egs, wid)| (egs, StrId::new(wid)))
                        .collect())
                })
            })
            .await
    }

    async fn upsert_erogamescape_map(
        &mut self,
        work_id: StrId<Work>,
        erogamescape_id: i32,
    ) -> anyhow::Result<()> {
        let wid = work_id.value;
        let egs_id = erogamescape_id as i64;
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        r#"INSERT INTO work_erogamescape_map (work_id, erogamescape_id)
                        VALUES (?, ?)
                        ON CONFLICT(work_id) DO UPDATE SET
                            erogamescape_id = excluded.erogamescape_id,
                            updated_at = CURRENT_TIMESTAMP
                        "#,
                    )
                    .bind(wid)
                    .bind(egs_id)
                    .execute(&mut *conn)
                    .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await?;
        Ok(())
    }

    async fn delete(&mut self, id: StrId<Work>) -> anyhow::Result<()> {
        let idv = id.value.clone();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(r#"DELETE FROM works WHERE id = ?"#)
                        .bind(idv)
                        .execute(conn)
                        .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await
    }

    async fn list_catalog_thumbnail_sources(&mut self) -> anyhow::Result<Vec<(String, String)>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    Ok(query_as(
                        "SELECT m.work_id, c.thumbnail_url
                 FROM work_erogamescape_map m
                 JOIN all_game_caches c ON c.id = m.erogamescape_id
                 WHERE c.thumbnail_url <> '' ORDER BY m.work_id",
                    )
                    .fetch_all(conn)
                    .await?)
                })
            })
            .await
    }

    async fn fill_missing_thumbnail_sizes(
        &mut self,
        sizes: Vec<(String, i32, i32)>,
    ) -> anyhow::Result<usize> {
        if sizes.is_empty() {
            return Ok(0);
        }
        self.executor.with_conn(|conn| Box::pin(async move {
            // 読み取り中に削除された作品は除外し、新しく取得済みのサイズは上書きしない。
            let result = sqlx::query(
                "INSERT INTO work_thumbnails(work_id, thumbnail_width, thumbnail_height)
                 SELECT w.id, json_extract(j.value, '$[1]'), json_extract(j.value, '$[2]')
                 FROM json_each(?) j JOIN works w ON w.id = json_extract(j.value, '$[0]')
                 WHERE true
                 ON CONFLICT(work_id) DO UPDATE SET
                    thumbnail_width = excluded.thumbnail_width,
                    thumbnail_height = excluded.thumbnail_height,
                    updated_at = CURRENT_TIMESTAMP
                 WHERE work_thumbnails.thumbnail_width IS NULL OR work_thumbnails.thumbnail_height IS NULL"
            ).bind(serde_json::to_string(&sizes)?).execute(conn).await?;
            Ok(result.rows_affected() as usize)
        })).await
    }

    async fn list_work_ids_missing_thumbnail_size(&mut self) -> anyhow::Result<Vec<StrId<Work>>> {
        let rows: Vec<(String,)> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows: Vec<(String,)> = sqlx::query_as(
                        r#"
                        SELECT w.id
                        FROM works w
                        LEFT JOIN work_thumbnails wt ON wt.work_id = w.id
                        WHERE wt.work_id IS NULL 
                           OR wt.thumbnail_width IS NULL 
                           OR wt.thumbnail_height IS NULL
                        "#,
                    )
                    .fetch_all(conn)
                    .await?;
                    Ok(rows)
                })
            })
            .await?;
        Ok(rows.into_iter().map(|(id,)| StrId::new(id)).collect())
    }

    async fn upsert_work_thumbnail_size(
        &mut self,
        work_id: StrId<Work>,
        width: i32,
        height: i32,
    ) -> anyhow::Result<()> {
        let wid = work_id.value.clone();
        let width = width as i64;
        let height = height as i64;
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        r#"
                        INSERT INTO work_thumbnails (work_id, thumbnail_width, thumbnail_height)
                        VALUES (?, ?, ?)
                        ON CONFLICT(work_id) DO UPDATE SET
                            thumbnail_width = excluded.thumbnail_width,
                            thumbnail_height = excluded.thumbnail_height,
                            updated_at = CURRENT_TIMESTAMP
                        "#,
                    )
                    .bind(wid)
                    .bind(width)
                    .bind(height)
                    .execute(conn)
                    .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await?;
        Ok(())
    }

    async fn update_last_play_at_by_work_id(
        &mut self,
        work_id: StrId<Work>,
        last_play_at: chrono::DateTime<chrono::Local>,
    ) -> anyhow::Result<()> {
        let wid = work_id.value.clone();
        let last_play_at_naive = last_play_at.naive_utc();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        r#"
                        INSERT INTO work_plays (work_id, last_play_at)
                        VALUES (?, ?)
                        ON CONFLICT(work_id) DO UPDATE SET
                            last_play_at = excluded.last_play_at,
                            updated_at = CURRENT_TIMESTAMP
                        "#,
                    )
                    .bind(wid)
                    .bind(last_play_at_naive)
                    .execute(conn)
                    .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await?;
        Ok(())
    }

    async fn update_install_by_work_id(
        &mut self,
        work_id: StrId<Work>,
        install_at: chrono::DateTime<chrono::Local>,
        original_path: String,
    ) -> anyhow::Result<()> {
        let wid = work_id.value.clone();
        let install_at_naive = install_at.naive_utc();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        r#"
                        INSERT INTO work_installs (work_id, install_at, original_path)
                        VALUES (?, ?, ?)
                        ON CONFLICT(work_id) DO UPDATE SET
                            install_at = excluded.install_at,
                            original_path = excluded.original_path,
                            updated_at = CURRENT_TIMESTAMP
                        "#,
                    )
                    .bind(wid)
                    .bind(install_at_naive)
                    .bind(original_path)
                    .execute(conn)
                    .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await?;
        Ok(())
    }
}

pub(super) async fn registration_candidates(
    conn: &mut sqlx::SqliteConnection,
    erogamescape_id: i32,
) -> anyhow::Result<Vec<WorkRegistrationCandidate>> {
    let rows = sqlx::query_as::<_, (String, String, bool, bool, Option<String>, Option<String>)>(
        "SELECT work_id, title, has_store, has_local, local_source, install_path
         FROM work_registration_candidates WHERE erogamescape_id = ?",
    )
    .bind(erogamescape_id)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, title, has_store, has_local, local_source, install_path)| {
                WorkRegistrationCandidate {
                    work_id: StrId::new(id),
                    title,
                    has_store,
                    has_local,
                    local_source,
                    install_path,
                }
            },
        )
        .collect())
}

impl DmmWorkRepository for RepositoryImpl<domain::works::DmmWork> {
    async fn list_unlinked_works(&mut self) -> anyhow::Result<Vec<Work>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows = query_as::<_, WorkTable>(
                        "SELECT w.id, w.title FROM works w
                 WHERE EXISTS (SELECT 1 FROM dmm_works d WHERE d.work_id = w.id)
                   AND NOT EXISTS (SELECT 1 FROM work_erogamescape_map m WHERE m.work_id = w.id)",
                    )
                    .fetch_all(conn)
                    .await?;
                    rows.into_iter().map(Work::try_from).collect()
                })
            })
            .await
    }

    async fn upsert(&mut self, new_work: &NewDmmWork) -> anyhow::Result<Id<DmmWork>> {
        let new_work = new_work.clone();
        let dmm_id: i64 = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    // dmm_works を UPSERT。RETURNING で常に行を返す
                    let (id,): (i64,) = query_as(
                        r#"INSERT INTO dmm_works (store_id, category, subcategory, work_id)
                        VALUES (?, ?, ?, ?)
                        ON CONFLICT(store_id) DO UPDATE SET
                            category = excluded.category,
                            subcategory = excluded.subcategory,
                            work_id = excluded.work_id,
                            updated_at = CURRENT_TIMESTAMP
                        RETURNING id"#,
                    )
                    .bind(&new_work.store_id)
                    .bind(&new_work.category)
                    .bind(&new_work.subcategory)
                    .bind(new_work.work_id.value.clone())
                    .fetch_one(&mut *conn)
                    .await?;

                    Ok::<i64, anyhow::Error>(id)
                })
            })
            .await?;

        Ok(Id::new(dmm_id as i32))
    }

    async fn find_by_store_key(
        &mut self,
        store_id: &str,
        category: &str,
        subcategory: &str,
    ) -> anyhow::Result<Option<DmmWork>> {
        let store_id = store_id.to_string();
        let category = category.to_string();
        let subcategory = subcategory.to_string();
        let row = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<crate::sqliterepository::models::works::DmmWorkTable> =
                        sqlx::query_as(
                            r#"SELECT w.id as id, w.store_id, w.category, w.subcategory, w.work_id
                       FROM dmm_works w
                       WHERE w.store_id=? AND w.category=? AND w.subcategory=?
                       LIMIT 1"#,
                        )
                        .bind(store_id)
                        .bind(category)
                        .bind(subcategory)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|t| t.try_into()).transpose()?)
    }

    async fn find_by_store_id(&mut self, store_id: &str) -> anyhow::Result<Option<DmmWork>> {
        let store_id = store_id.to_string();
        let row = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<crate::sqliterepository::models::works::DmmWorkTable> =
                        sqlx::query_as(
                            r#"SELECT w.id as id, w.store_id, w.category, w.subcategory, w.work_id
                       FROM dmm_works w
                       WHERE w.store_id=?
                       LIMIT 1"#,
                        )
                        .bind(store_id)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|t| t.try_into()).transpose()?)
    }

    async fn find_by_store_keys(
        &mut self,
        keys: &[(String, String, String)],
    ) -> anyhow::Result<Vec<DmmWork>> {
        use sqlx::QueryBuilder;
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let keys = keys.to_vec();
        let rows = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let mut qb = QueryBuilder::new(
                        r#"WITH keys(store_id, category, subcategory) AS (VALUES "#,
                    );
                    for (idx, (store_id, category, subcategory)) in keys.iter().enumerate() {
                        if idx > 0 {
                            qb.push(", ");
                        }
                        qb.push("(");
                        qb.push_bind(store_id);
                        qb.push(", ");
                        qb.push_bind(category);
                        qb.push(", ");
                        qb.push_bind(subcategory);
                        qb.push(")");
                    }
                    qb.push(
                        r#")
SELECT w.id as id, w.store_id, w.category, w.subcategory, w.work_id
FROM dmm_works w
INNER JOIN keys k
  ON k.store_id = w.store_id
 AND k.category = w.category
 AND k.subcategory = w.subcategory"#,
                    );

                    let rows: Vec<crate::sqliterepository::models::works::DmmWorkTable> =
                        qb.build_query_as().fetch_all(conn).await?;
                    Ok(rows)
                })
            })
            .await?;
        Ok(rows
            .into_iter()
            .map(|t| t.try_into())
            .collect::<anyhow::Result<Vec<_>>>()?)
    }

    async fn find_by_work_id(&mut self, work_id: StrId<Work>) -> anyhow::Result<Option<DmmWork>> {
        let idv = work_id.value.clone();
        let row = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<crate::sqliterepository::models::works::DmmWorkTable> =
                        sqlx::query_as(
                            r#"SELECT w.id as id, w.store_id, w.category, w.subcategory, w.work_id
                       FROM dmm_works w
                       WHERE w.work_id=?
                       LIMIT 1"#,
                        )
                        .bind(idv)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|t| t.try_into()).transpose()?)
    }
}

impl DlsiteWorkRepository for RepositoryImpl<domain::works::DlsiteWork> {
    async fn list_unlinked_works(&mut self) -> anyhow::Result<Vec<Work>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows = query_as::<_, WorkTable>(
                        "SELECT w.id, w.title FROM works w
                 WHERE EXISTS (SELECT 1 FROM dlsite_works d WHERE d.work_id = w.id)
                   AND NOT EXISTS (SELECT 1 FROM work_erogamescape_map m WHERE m.work_id = w.id)",
                    )
                    .fetch_all(conn)
                    .await?;
                    rows.into_iter().map(Work::try_from).collect()
                })
            })
            .await
    }

    async fn upsert(&mut self, new_work: &NewDlsiteWork) -> anyhow::Result<Id<DlsiteWork>> {
        let new_work = new_work.clone();
        let dl_id: i64 = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    // dlsite_works を UPSERT。RETURNING で常に行を返す
                    let (id,): (i64,) = query_as(
                        r#"INSERT INTO dlsite_works (store_id, category, work_id)
                        VALUES (?, ?, ?)
                        ON CONFLICT(store_id) DO UPDATE SET
                            category = excluded.category,
                            work_id = excluded.work_id,
                            updated_at = CURRENT_TIMESTAMP
                        RETURNING id"#,
                    )
                    .bind(&new_work.store_id)
                    .bind(&new_work.category)
                    .bind(new_work.work_id.value.clone())
                    .fetch_one(&mut *conn)
                    .await?;

                    Ok::<i64, anyhow::Error>(id)
                })
            })
            .await?;

        Ok(Id::new(dl_id as i32))
    }

    async fn find_by_store_key(
        &mut self,
        store_id: &str,
        category: &str,
    ) -> anyhow::Result<Option<DlsiteWork>> {
        let store_id = store_id.to_string();
        let category = category.to_string();
        let row = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<crate::sqliterepository::models::works::DlsiteWorkTable> =
                        sqlx::query_as(
                            r#"SELECT w.id as id, w.store_id, w.category, w.work_id
                       FROM dlsite_works w
                       WHERE w.store_id=? AND w.category=?
                       LIMIT 1"#,
                        )
                        .bind(store_id)
                        .bind(category)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|t| t.try_into()).transpose()?)
    }

    async fn find_by_store_id(&mut self, store_id: &str) -> anyhow::Result<Option<DlsiteWork>> {
        let store_id = store_id.to_string();
        let row = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<crate::sqliterepository::models::works::DlsiteWorkTable> =
                        sqlx::query_as(
                            r#"SELECT w.id as id, w.store_id, w.category, w.work_id
                       FROM dlsite_works w
                       WHERE w.store_id=?
                       LIMIT 1"#,
                        )
                        .bind(store_id)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|t| t.try_into()).transpose()?)
    }
}

impl WorkLnkRepository for RepositoryImpl<domain::repository::work_lnk::WorkLnk> {
    async fn find_by_id(
        &mut self,
        id: Id<domain::repository::work_lnk::WorkLnk>,
    ) -> anyhow::Result<Option<DomainWorkLnk>> {
        let idv = id.value as i64;
        let row: Option<WorkLnkRow> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<WorkLnkRow> = sqlx::query_as(
                        r#"SELECT id, work_id, lnk_path FROM work_lnks WHERE id = ? LIMIT 1"#,
                    )
                    .bind(idv)
                    .fetch_optional(conn)
                    .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|r| r.into()))
    }
    async fn list_by_work_id(
        &mut self,
        work_id: StrId<domain::works::Work>,
    ) -> anyhow::Result<Vec<DomainWorkLnk>> {
        let idv = work_id.value.clone();
        let rows: Vec<WorkLnkRow> = self.executor.with_conn(|conn| {
            Box::pin(async move {
                let rows: Vec<WorkLnkRow> = sqlx::query_as(
                    r#"SELECT id, work_id, lnk_path FROM work_lnks WHERE work_id = ? ORDER BY id ASC"#,
                )
                .bind(idv)
                .fetch_all(conn)
                .await?;
                Ok(rows)
            })
        }).await?;

        Ok(rows.into_iter().map(|r| r.into()).collect())
    }

    async fn insert(
        &mut self,
        new_lnk: &NewWorkLnk,
    ) -> anyhow::Result<Id<domain::repository::work_lnk::WorkLnk>> {
        let work_id = new_lnk.work_id.value.clone();
        let lnk_path = new_lnk.lnk_path.clone();
        let id: i64 = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let (id,): (i64,) = sqlx::query_as(
                        r#"INSERT INTO work_lnks (work_id, lnk_path) VALUES (?, ?) RETURNING id"#,
                    )
                    .bind(work_id)
                    .bind(lnk_path)
                    .fetch_one(conn)
                    .await?;
                    Ok::<i64, anyhow::Error>(id)
                })
            })
            .await?;

        Ok(Id::new(id as i32))
    }

    async fn delete(
        &mut self,
        id: Id<domain::repository::work_lnk::WorkLnk>,
    ) -> anyhow::Result<()> {
        let idv = id.value as i64;
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(r#"DELETE FROM work_lnks WHERE id = ?"#)
                        .bind(idv)
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .await
    }
}

impl WorkLinkPendingExeRepository
    for RepositoryImpl<domain::work_link_pending_exe::WorkLinkPendingExe>
{
    async fn list_all(
        &mut self,
    ) -> anyhow::Result<Vec<domain::work_link_pending_exe::WorkLinkPendingExe>> {
        let rows: Vec<WorkLinkPendingExeRow> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows: Vec<WorkLinkPendingExeRow> = sqlx::query_as(
                    r#"SELECT id, work_id, exe_path FROM work_link_pending_exe ORDER BY id ASC"#,
                )
                .fetch_all(conn)
                .await?;
                    Ok(rows)
                })
            })
            .await?;

        Ok(rows.into_iter().map(|r| r.into()).collect())
    }

    async fn complete_links(&mut self, links: Vec<NewWorkLnk>) -> anyhow::Result<()> {
        if links.is_empty() {
            return Ok(());
        }
        let rows: Vec<_> = links
            .into_iter()
            .map(|row| (row.work_id.value, row.lnk_path))
            .collect();
        let values = serde_json::to_string(&rows)?;
        self.executor.with_conn(|conn| {
            Box::pin(async move {
                // 旧版の移行中に別の登録が先に完了した場合、その起動先を保持する。
                sqlx::query(
                    "INSERT INTO work_lnks (work_id, lnk_path)
                     SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]')
                     FROM json_each(?)
                     WHERE json_extract(value, '$[0]') IN (SELECT work_id FROM work_link_pending_exe)
                       AND NOT EXISTS (SELECT 1 FROM work_lnks WHERE work_id = json_extract(value, '$[0]'))",
                ).bind(&values).execute(&mut **conn).await?;
                sqlx::query(
                    "DELETE FROM work_link_pending_exe
                     WHERE work_id IN (SELECT json_extract(value, '$[0]') FROM json_each(?))"
                ).bind(values).execute(conn).await?;
                Ok(())
            })
        }).await
    }
}

impl domain::repository::work_like::WorkLikeRepository for RepositoryImpl<domain::works::WorkLike> {
    async fn upsert(&mut self, like: &NewWorkLike) -> anyhow::Result<Id<WorkLike>> {
        let work_id = like.work_id.value.clone();
        let like_at = like.like_at.naive_utc();
        let (id,): (i64,) = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let (id,): (i64,) = sqlx::query_as(
                        r#"INSERT INTO work_likes (work_id, like_at) VALUES (?, ?)
                        ON CONFLICT(work_id) DO UPDATE SET like_at = excluded.like_at, updated_at = CURRENT_TIMESTAMP
                        RETURNING id"#,
                    )
                    .bind(work_id)
                    .bind(like_at)
                    .fetch_one(conn)
                    .await?;
                    Ok::<(i64,), anyhow::Error>((id,))
                })
            })
            .await?;
        Ok(Id::new(id as i32))
    }

    async fn delete_by_work_id(&mut self, work_id: StrId<Work>) -> anyhow::Result<()> {
        let idv = work_id.value.clone();
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(r#"DELETE FROM work_likes WHERE work_id = ?"#)
                        .bind(idv)
                        .execute(conn)
                        .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await
    }

    async fn get_by_work_id(&mut self, work_id: StrId<Work>) -> anyhow::Result<Option<WorkLike>> {
        let idv = work_id.value.clone();
        let row: Option<crate::sqliterepository::models::works::WorkLikeRow> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: Option<crate::sqliterepository::models::works::WorkLikeRow> =
                        sqlx::query_as(
                            r#"SELECT id, work_id, like_at, created_at, updated_at FROM work_likes WHERE work_id = ? LIMIT 1"#,
                        )
                        .bind(idv)
                        .fetch_optional(conn)
                        .await?;
                    Ok(row)
                })
            })
            .await?;
        Ok(row.map(|r| r.try_into()).transpose()?)
    }

    async fn update_like_at_by_work_id(
        &mut self,
        work_id: StrId<Work>,
        like_at: Option<chrono::DateTime<chrono::Local>>,
    ) -> anyhow::Result<()> {
        match like_at {
            Some(at) => {
                let like = NewWorkLike::new(work_id, at);
                let _ = self.upsert(&like).await?;
                Ok(())
            }
            None => self.delete_by_work_id(work_id).await,
        }
    }
}
