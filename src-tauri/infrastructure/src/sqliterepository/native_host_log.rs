use crate::sqliterepository::models::native_host_log::NativeHostLogTable;
use crate::sqliterepository::sqliterepository::RepositoryImpl;
use chrono::TimeZone;
use domain::native_host_log::{HostLogLevel, HostLogType, NativeHostLogRow};
use domain::repository::native_host_log::NativeHostLogRepository;
use domain::Id;

impl NativeHostLogRepository for RepositoryImpl<domain::native_host_log::NativeHostLogRow> {
    async fn insert_logs(
        &mut self,
        logs: Vec<domain::native_host_log::NewNativeHostLog>,
    ) -> anyhow::Result<()> {
        if logs.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let mut logs = logs.into_iter();
                    while logs.len() > 0 {
                        let mut query = sqlx::QueryBuilder::new(
                            "INSERT INTO native_messaging_host_logs (level, type, message, created_at) ",
                        );
                        query.push_values(logs.by_ref().take(500), |mut row, log| {
                            row.push_bind(log.level as i64)
                                .push_bind(log.r#type as i64)
                                .push_bind(log.message)
                                .push_bind(log.created_at.naive_utc());
                        });
                        query.build().execute(&mut **conn).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    async fn insert_log(
        &mut self,
        level: HostLogLevel,
        typ: HostLogType,
        message: &str,
    ) -> anyhow::Result<()> {
        self.insert_logs(vec![domain::native_host_log::NewNativeHostLog {
            level,
            r#type: typ,
            message: message.to_owned(),
            created_at: chrono::Utc::now(),
        }])
        .await
    }

    async fn list_logs(
        &mut self,
        limit: i64,
        offset: i64,
        level: Option<HostLogLevel>,
        typ: Option<HostLogType>,
        preview_chars: Option<u32>,
    ) -> anyhow::Result<Vec<NativeHostLogRow>> {
        let rows = self.executor.with_conn(|conn| {
            Box::pin(async move {
                // 次の1文字を含めて取得し、巨大な購入ログの全文を SQLx へコピーしない。
                // SQLite の TEXT の substr は NUL で止まるので、先頭に NUL がある場合
                // だけ Rust 側で切る。UTF-8 は1文字あたり最大4バイト。
                let message = if preview_chars.is_some() {
                    "CASE WHEN instr(substr(CAST(message AS BLOB), 1, ? * 4), X'00') \
                        THEN message ELSE substr(message, 1, ?) END"
                } else {
                    "message"
                };
                let mut sql = format!(
                    "SELECT id, level, type, {message} AS message, created_at FROM native_messaging_host_logs"
                );
                if level.is_some() {
                    sql.push_str(" WHERE level = ?");
                }
                if typ.is_some() {
                    sql.push_str(if level.is_some() { " AND type = ?" } else { " WHERE type = ?" });
                }
                sql.push_str(" ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?");
                let mut q = sqlx::query_as::<_, NativeHostLogTable>(&sql);
                if let Some(chars) = preview_chars {
                    let sample = i64::from(chars) + 1;
                    q = q.bind(sample).bind(sample);
                }
                if let Some(level) = level {
                    q = q.bind(level as i64);
                }
                if let Some(typ) = typ {
                    q = q.bind(typ as i64);
                }
                Ok(q.bind(limit).bind(offset).fetch_all(conn).await?)
            })
        }).await?;
        Ok(rows
            .into_iter()
            .map(|mut t| {
                let end = preview_chars.and_then(|n| t.message.char_indices().nth(n as usize));
                if let Some((index, _)) = end {
                    t.message.truncate(index);
                }
                NativeHostLogRow {
                    truncated: end.is_some(),
                    id: Id::new(t.id as i32),
                    level: match t.level {
                        0 => HostLogLevel::Debug,
                        1 => HostLogLevel::Info,
                        2 => HostLogLevel::Warn,
                        3 => HostLogLevel::Error,
                        _ => HostLogLevel::Info,
                    },
                    r#type: match t.r#type {
                        0 => HostLogType::Unknown,
                        1 => HostLogType::ReceiveDmmSyncGamesRequest,
                        2 => HostLogType::ReceiveDlsiteSyncGamesRequest,
                        10 => HostLogType::ImageQueueWorkerStarted,
                        11 => HostLogType::ImageQueueWorkerFinished,
                        20 => HostLogType::ImageQueueItemStarted,
                        21 => HostLogType::ImageQueueItemSucceeded,
                        22 => HostLogType::ImageQueueItemFailed,
                        30 => HostLogType::ReceiveRequest,
                        31 => HostLogType::Response,
                        32 => HostLogType::EndProcessImageQueue,
                        33 => HostLogType::AppSignalDispatchFailed,
                        _ => HostLogType::Unknown,
                    },
                    message: t.message,
                    created_at: chrono::Local.from_utc_datetime(&t.created_at),
                }
            })
            .collect())
    }

    async fn find_message(&mut self, id: i32) -> anyhow::Result<Option<String>> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    Ok(sqlx::query_scalar(
                        "SELECT message FROM native_messaging_host_logs WHERE id = ?",
                    )
                    .bind(id)
                    .fetch_optional(conn)
                    .await?)
                })
            })
            .await
    }

    async fn count_logs(
        &mut self,
        level: Option<HostLogLevel>,
        typ: Option<HostLogType>,
    ) -> anyhow::Result<i64> {
        let (cnt,): (i64,) = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let mut sql =
                        String::from("SELECT COUNT(*) as cnt FROM native_messaging_host_logs");
                    let mut where_added = false;
                    if level.is_some() {
                        sql.push_str(" WHERE level = ?");
                        where_added = true;
                    }
                    if typ.is_some() {
                        sql.push_str(if where_added {
                            " AND type = ?"
                        } else {
                            " WHERE type = ?"
                        });
                    }
                    let mut q = sqlx::query_as::<_, (i64,)>(&sql);
                    if let Some(level) = level {
                        q = q.bind(level as i64);
                    }
                    if let Some(typ) = typ {
                        q = q.bind(typ as i64);
                    }
                    let row = q.fetch_one(conn).await?;
                    Ok::<(i64,), anyhow::Error>(row)
                })
            })
            .await?;
        Ok(cnt)
    }
}
