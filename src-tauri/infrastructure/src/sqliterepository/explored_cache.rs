use crate::sqliterepository::sqliterepository::RepositoryImpl;
use domain::{explored_cache::ExploredCache, repository::explored_cache::ExploredCacheRepository};

impl ExploredCacheRepository for RepositoryImpl<domain::explored_cache::ExploredCache> {
    async fn get_all(&mut self) -> anyhow::Result<ExploredCache> {
        let paths: Vec<(String,)> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    Ok(sqlx::query_as("SELECT path from explored_caches")
                        .fetch_all(conn)
                        .await?)
                })
            })
            .await?;
        Ok(paths.into_iter().map(|v| v.0).collect())
    }
    async fn add(&mut self, cache: ExploredCache) -> anyhow::Result<()> {
        if cache.is_empty() {
            return Ok(());
        }
        self.executor
            .with_conn(|conn| {
                Box::pin(async move {
                    // UNIQUE(path) で既存パスを除き、件数が多くてもバインド変数は1つにする。
                    sqlx::query(
                        "INSERT INTO explored_caches (path)
                         SELECT value FROM json_each(?) WHERE true
                         ON CONFLICT(path) DO NOTHING",
                    )
                    .bind(serde_json::to_string(&cache)?)
                    .execute(conn)
                    .await?;
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await?;
        Ok(())
    }
}
