use chrono::{DateTime, Local};
use domain::{
    all_game_cache::{
        AllGameCache, AllGameCacheOne, AllGameCacheOneWithThumbnailUrl, NewAllGameCacheOne,
    },
    repository::all_game_cache::AllGameCacheRepository,
};
use sqlx::Row;

use crate::sqliterepository::sqliterepository::RepositoryImpl;

impl AllGameCacheRepository for RepositoryImpl<domain::all_game_cache::AllGameCache> {
    async fn get_by_ids(
        &mut self,
        ids: Vec<i32>,
    ) -> anyhow::Result<Vec<AllGameCacheOneWithThumbnailUrl>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows = sqlx::query(
                        "SELECT id, gamename, thumbnail_url FROM all_game_caches WHERE id IN (SELECT value FROM json_each(?))",
                    )
                    .bind(serde_json::to_string(&ids)?)
                    .fetch_all(conn).await?;
                    Ok::<Vec<sqlx::sqlite::SqliteRow>, anyhow::Error>(rows)
                })
            })
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| AllGameCacheOneWithThumbnailUrl {
                id: row.get(0),
                gamename: row.get(1),
                thumbnail_url: row.get(2),
            })
            .collect())
    }

    async fn list_invalid_thumbnail_ids(&mut self) -> anyhow::Result<Vec<i32>> {
        self.executor.with_conn(|conn| Box::pin(async move {
            let ids = sqlx::query_scalar::<_, i32>(
                "SELECT id FROM all_game_caches a WHERE thumbnail_url = 'https://www.suruga-ya.jp/database/pics/game/0.jpg' ORDER BY EXISTS (SELECT 1 FROM work_erogamescape_map m WHERE m.erogamescape_id = a.id) DESC, id"
            ).fetch_all(conn).await?;
            Ok(ids)
        })).await
    }

    async fn get_all(&mut self) -> anyhow::Result<AllGameCache> {
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    // タイトル辞書は毎回全件を読む。SQLite のワーカースレッドから行単位で
                    // 受け渡さず、一つのスナップショットをまとめて取得する。
                    let row = sqlx::query(
                        "SELECT json_group_array(json_array(id, gamename)) FROM all_game_caches",
                    )
                    .fetch_one(conn)
                    .await?;
                    let rows: Vec<(i32, String)> = serde_json::from_str(row.try_get(0)?)?;
                    Ok(rows
                        .into_iter()
                        .map(|(id, name)| AllGameCacheOne::new(id, name))
                        .collect())
                })
            })
            .await
    }

    async fn get_last_updated(&mut self) -> anyhow::Result<(i32, DateTime<Local>)> {
        let (id, ts): (i32, sqlx::types::chrono::NaiveDateTime) = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let last_updated: (i32, sqlx::types::chrono::NaiveDateTime) =
                        sqlx::query_as("SELECT MAX(id), MAX(created_at) from all_game_caches")
                            .fetch_one(conn)
                            .await?;
                    Ok(last_updated)
                })
            })
            .await?;
        Ok((id, ts.and_utc().with_timezone(&Local)))
    }

    async fn update(&mut self, cache: Vec<NewAllGameCacheOne>) -> anyhow::Result<()> {
        if cache.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let mut rows = cache.into_iter();
                    while rows.len() > 0 {
                        let mut qb = sqlx::query_builder::QueryBuilder::new(
                            "INSERT INTO all_game_caches (id, gamename, thumbnail_url) ",
                        );
                        qb.push_values(rows.by_ref().take(1000), |mut b, new| {
                            b.push_bind(new.id);
                            b.push_bind(new.gamename);
                            b.push_bind(new.thumbnail_url);
                        });
                        qb.build().execute(&mut **conn).await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    async fn delete_by_ids(&mut self, ids: Vec<i32>) -> anyhow::Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    sqlx::query(
                        "DELETE FROM all_game_caches WHERE id IN (SELECT value FROM json_each(?))",
                    )
                    .bind(serde_json::to_string(&ids)?)
                    .execute(conn)
                    .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await?;
        Ok(())
    }

    async fn search_by_name(
        &mut self,
        name: &str,
    ) -> anyhow::Result<Vec<AllGameCacheOneWithThumbnailUrl>> {
        let name = name.to_string();
        let rows = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let literal = name.replace('!', "!!").replace('%', "!%").replace('_', "!_");
                    let rows = sqlx::query(
                        r#"SELECT id, gamename, thumbnail_url FROM all_game_caches
             WHERE gamename LIKE ? ESCAPE '!'
             ORDER BY
                CASE
                    WHEN gamename = ? COLLATE NOCASE THEN 1
                    WHEN gamename LIKE ? ESCAPE '!' THEN 2
                    ELSE 3
                END,
                LENGTH(gamename), id
             LIMIT 50"#,
                    )
                    .bind(format!("%{literal}%"))
                    .bind(&name)
                    .bind(format!("{literal}%"))
                    .fetch_all(conn)
                    .await?;
                    Ok::<Vec<sqlx::sqlite::SqliteRow>, anyhow::Error>(rows)
                })
            })
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| AllGameCacheOneWithThumbnailUrl {
                id: row.get(0),
                gamename: row.get(1),
                thumbnail_url: row.get(2),
            })
            .collect())
    }
}
