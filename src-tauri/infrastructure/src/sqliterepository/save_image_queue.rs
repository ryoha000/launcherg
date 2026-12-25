use crate::sqliterepository::models::save_image_queue::SaveImageQueueTable;
use crate::sqliterepository::sqliterepository::RepositoryImpl;
use domain::{
    repository::save_image_queue::ImageSaveQueueRepository,
    save_image_queue::{ImagePreprocess, ImageSaveQueueRow, ImageSrcType, NewImageSave},
    Id,
};

// V16 の式索引で先に候補を絞る。元のパス末尾判定も行い、旧形式の区切りと ID を照合する。
pub(super) const LATEST_THUMBNAIL_URL: &str = r"
    SELECT src FROM save_image_queue
    WHERE preprocess = ?1 AND src_type = ?2
      AND finished_at IS NOT NULL AND last_error IS NULL
      AND substr(
          substr(dst_path, -12),
          length(rtrim(substr(dst_path, -12), replace(replace(substr(dst_path, -12), '\', ''), '/', ''))) + 1
      ) IN (substr(substr(?3, 2), -12), substr(substr(?4, 2), -12))
      AND (substr(replace(dst_path, '\', '/'), -length(?3)) = ?3
        OR substr(replace(dst_path, '\', '/'), -length(?4)) = ?4)
    ORDER BY id DESC LIMIT 1";

impl ImageSaveQueueRepository for RepositoryImpl<domain::save_image_queue::ImageSaveQueueRow> {
    async fn ensure_catalog_thumbnails(
        &mut self,
        images: Vec<(String, String)>,
    ) -> anyhow::Result<()> {
        if images.is_empty() {
            return Ok(());
        }
        self.executor.with_conn(|conn| Box::pin(async move {
            sqlx::query(
                "WITH requested(src, dst) AS (
                    SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?1)
                 )
                 INSERT INTO save_image_queue (src, src_type, dst_path, preprocess)
                 SELECT DISTINCT r.src, ?2, r.dst, ?3 FROM requested r
                 WHERE NOT EXISTS (
                     SELECT 1 FROM save_image_queue q
                     WHERE q.dst_path = r.dst AND q.src = r.src
                       AND q.finished_at IS NULL AND q.src_type = ?2 AND q.preprocess = ?3
                 )"
            )
            .bind(serde_json::to_string(&images)?)
            .bind(ImageSrcType::Url as i32)
            .bind(ImagePreprocess::ResizeForWidth400 as i32)
            .execute(conn).await?;
            Ok(())
        })).await
    }

    async fn enqueue_batch(&mut self, jobs: Vec<NewImageSave>) -> anyhow::Result<()> {
        if jobs.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let mut jobs = jobs.into_iter();
                    while jobs.len() > 0 {
                        let mut query = sqlx::QueryBuilder::new(
                            "INSERT INTO save_image_queue (src, src_type, dst_path, preprocess) ",
                        );
                        query.push_values(jobs.by_ref().take(500), |mut row, job| {
                            row.push_bind(job.src)
                                .push_bind(job.src_type as i32)
                                .push_bind(job.dst_path)
                                .push_bind(job.preprocess as i32);
                        });
                        query.build().execute(&mut **conn).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    async fn enqueue(
        &mut self,
        src: &str,
        src_type: ImageSrcType,
        dst_path: &str,
        preprocess: ImagePreprocess,
    ) -> anyhow::Result<Id<ImageSaveQueueRow>> {
        let src = src.to_string();
        let dst_path = dst_path.to_string();
        let (id,): (i64,) = self.executor.with_conn(|conn| {
            Box::pin(async move {
                let rec: (i64,) = sqlx::query_as("INSERT INTO save_image_queue (src, src_type, dst_path, preprocess) VALUES (?, ?, ?, ?) RETURNING id")
                    .bind(src)
                    .bind(src_type as i32)
                    .bind(dst_path)
                    .bind(preprocess as i32)
                    .fetch_one(conn)
                    .await?;
                Ok::<(i64,), anyhow::Error>(rec)
            })
        }).await?;
        Ok(Id::new(id as i32))
    }

    async fn latest_thumbnail_url(&mut self, work_id: &str) -> anyhow::Result<Option<String>> {
        // 保存先の変更後も、過去に成功したサムネイルの取得元を使えるようにする。
        let png = format!("/{work_id}.png");
        let webp = format!("/{work_id}.webp");
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let url = sqlx::query_scalar(LATEST_THUMBNAIL_URL)
                        .bind(ImagePreprocess::ResizeForWidth400 as i32)
                        .bind(ImageSrcType::Url as i32)
                        .bind(png)
                        .bind(webp)
                        .fetch_optional(conn)
                        .await?;
                    Ok(url)
                })
            })
            .await
    }

    async fn list(
        &mut self,
        unfinished: bool,
        limit: i64,
    ) -> anyhow::Result<Vec<ImageSaveQueueRow>> {
        let (condition, order) = if unfinished {
            ("finished_at IS NULL", "created_at ASC, id ASC")
        } else {
            ("finished_at IS NOT NULL", "finished_at DESC")
        };
        let query = format!(
            "SELECT id, src, src_type, dst_path, preprocess, last_error FROM save_image_queue WHERE {} ORDER BY {} LIMIT ?",
            condition, order
        );
        let rows: Vec<SaveImageQueueTable> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows: Vec<SaveImageQueueTable> =
                        sqlx::query_as(&query).bind(limit).fetch_all(conn).await?;
                    Ok(rows)
                })
            })
            .await?;
        let mapped = rows
            .into_iter()
            .map(|t| ImageSaveQueueRow {
                id: Id::new(t.id as i32),
                src: t.src,
                src_type: match t.src_type {
                    1 => ImageSrcType::Url,
                    2 => ImageSrcType::Path,
                    3 => ImageSrcType::Exe,
                    4 => ImageSrcType::Shortcut,
                    _ => ImageSrcType::Path,
                },
                dst_path: t.dst_path,
                preprocess: match t.preprocess {
                    0 => ImagePreprocess::None,
                    1 => ImagePreprocess::ResizeAndCropSquare256,
                    _ => ImagePreprocess::ResizeForWidth400,
                },
                last_error: t.last_error,
            })
            .collect();
        Ok(mapped)
    }

    async fn count(&mut self, unfinished: bool) -> anyhow::Result<i64> {
        let condition = if unfinished {
            "finished_at IS NULL"
        } else {
            "finished_at IS NOT NULL"
        };
        let query = format!("SELECT COUNT(*) FROM save_image_queue WHERE {}", condition);
        let (count,): (i64,) = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let row: (i64,) = sqlx::query_as(&query).fetch_one(conn).await?;
                    Ok::<(i64,), anyhow::Error>(row)
                })
            })
            .await?;
        Ok(count)
    }

    async fn mark_results(
        &mut self,
        rows: &[(ImageSaveQueueRow, Option<String>)],
    ) -> anyhow::Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        // 取得したジョブのIDは一意。バッチ内で成功と失敗が混在しても一つの文で確定する。
        let updates: Vec<_> = rows
            .iter()
            .map(|(item, error)| (item.id.value, error.as_deref()))
            .collect();
        let data = serde_json::to_string(&updates)?;
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE save_image_queue AS q
                 SET finished_at = CURRENT_TIMESTAMP, last_error = json_extract(j.value, '$[1]')
                 FROM json_each(?) AS j WHERE q.id = json_extract(j.value, '$[0]')",
                    )
                    .bind(data)
                    .execute(conn)
                    .await?;
                    Ok(())
                })
            })
            .await
    }

    async fn mark_finished(&mut self, id: Id<ImageSaveQueueRow>) -> anyhow::Result<()> {
        self.executor.with_conn(|conn| {
            Box::pin(async move {
                sqlx::query("UPDATE save_image_queue SET finished_at = CURRENT_TIMESTAMP, last_error = NULL WHERE id = ?")
                    .bind(id.value)
                    .execute(conn)
                    .await?;
                Ok::<(), anyhow::Error>(())
            })
        }).await?;
        Ok(())
    }

    async fn mark_failed(&mut self, id: Id<ImageSaveQueueRow>, error: &str) -> anyhow::Result<()> {
        let error = error.to_string();
        self.executor.with_conn(|conn| {
            Box::pin(async move {
                sqlx::query("UPDATE save_image_queue SET finished_at = CURRENT_TIMESTAMP, last_error = ? WHERE id = ?")
                    .bind(error)
                    .bind(id.value)
                    .execute(conn)
                    .await?;
                Ok::<(), anyhow::Error>(())
            })
        }).await?;
        Ok(())
    }
}
