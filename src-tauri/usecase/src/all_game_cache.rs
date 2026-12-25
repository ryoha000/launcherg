use std::sync::Arc;

use chrono::{DateTime, Local};

use domain::all_game_cache::{AllGameCache, AllGameCacheOneWithThumbnailUrl, NewAllGameCacheOne};
use domain::game_matcher::{resolve_purchase_title, GameMatcher};
use domain::repository::{
    all_game_cache::AllGameCacheRepository, manager::RepositoryManager, works::WorkRepository,
    RepositoriesExt,
};
use std::marker::PhantomData;
use tokio::sync::{Mutex, OwnedMutexGuard};

pub struct AllGameCacheUseCase<M, R>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
{
    manager: Arc<M>,
    _marker: PhantomData<R>,
    matcher: Arc<dyn GameMatcher + Send + Sync>,
    // 更新の直列化と、DB への反映後に読み直しが失敗した場合の再試行を兼ねる。
    index_dirty: Arc<Mutex<bool>>,
}

impl<M, R> AllGameCacheUseCase<M, R>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
{
    /// 既存テスト互換のためのデフォルトコンストラクタ（NopMatcher を使用）
    pub fn new(manager: Arc<M>) -> Self {
        Self::with_matcher(manager, Arc::new(NopMatcher))
    }

    /// 明示的に Matcher を注入して生成
    pub fn with_matcher(manager: Arc<M>, matcher: Arc<dyn GameMatcher + Send + Sync>) -> Self {
        Self {
            manager,
            _marker: PhantomData,
            matcher,
            index_dirty: Arc::default(),
        }
    }
    pub async fn get(&self, id: i32) -> anyhow::Result<Option<AllGameCacheOneWithThumbnailUrl>> {
        self.manager
            .run(move |repos| {
                Box::pin(async move {
                    Ok(repos
                        .all_game_cache()
                        .get_by_ids(vec![id])
                        .await?
                        .into_iter()
                        .next())
                })
            })
            .await
    }
    pub async fn get_by_ids(
        &self,
        ids: Vec<i32>,
    ) -> anyhow::Result<Vec<AllGameCacheOneWithThumbnailUrl>> {
        self.manager
            .run(move |repos| Box::pin(async move { repos.all_game_cache().get_by_ids(ids).await }))
            .await
    }
    pub async fn list_invalid_thumbnail_ids(&self) -> anyhow::Result<Vec<i32>> {
        self.manager
            .run(|repos| {
                Box::pin(async move { repos.all_game_cache().list_invalid_thumbnail_ids().await })
            })
            .await
    }
    pub async fn get_all_game_cache(&self) -> anyhow::Result<AllGameCache> {
        self.manager
            .run(|repos| Box::pin(async move { repos.all_game_cache().get_all().await }))
            .await
    }
    pub async fn link_unmapped_dmm_titles(&self) -> anyhow::Result<usize> {
        // 照合中はメモリ上のカタログの世代だけを固定し、SQLite の書き込みを塞がない。
        let guard = self.index_dirty.clone().lock_owned().await;
        let unlinked = self
            .manager
            .run(|repos| Box::pin(async move { repos.work().list_unlinked_purchases().await }))
            .await?;
        if unlinked.is_empty() {
            return Ok(0);
        }
        let _guard = self.refresh_index_if_needed(guard).await?;
        let matcher = self.matcher.clone();
        let matches: Vec<_> = tokio::task::spawn_blocking(move || {
            unlinked
                .into_iter()
                .filter_map(|work| {
                    let id = resolve_purchase_title(matcher.find_scan_candidates(&work.title))?;
                    Some((work, id))
                })
                .collect()
        })
        .await?;
        if matches.is_empty() {
            return Ok(0);
        }
        self.manager
            .run(move |repos| {
                Box::pin(async move { repos.work().link_unmapped_purchases(matches).await })
            })
            .await
    }
    pub async fn get_cache_last_updated(&self) -> anyhow::Result<(i32, DateTime<Local>)> {
        self.manager
            .run(|repos| Box::pin(async move { repos.all_game_cache().get_last_updated().await }))
            .await
    }
    pub async fn update_all_game_cache(
        &self,
        cache: Vec<NewAllGameCacheOne>,
    ) -> anyhow::Result<()> {
        if cache.is_empty() {
            return Ok(());
        }
        // DB の更新順とメモリ上の索引の世代を一致させる。検索は旧世代のまま継続可能。
        let mut dirty = self.index_dirty.clone().lock_owned().await;
        if !*dirty && !self.matcher.contains_catalog_titles(&cache) {
            // DB のコミット直後に呼び出し元がキャンセルされても、次の照合で復旧できる。
            *dirty = true;
        }
        let ids: Vec<i32> = cache.iter().map(|v| v.id).collect();
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    repos.all_game_cache().delete_by_ids(ids).await?;
                    repos.all_game_cache().update(cache).await
                })
            })
            .await?;

        drop(self.refresh_index_if_needed(dirty).await?);
        Ok(())
    }

    async fn refresh_index_if_needed(
        &self,
        mut dirty: OwnedMutexGuard<bool>,
    ) -> anyhow::Result<OwnedMutexGuard<bool>> {
        if *dirty {
            let all = self.get_all_game_cache().await?;
            let matcher = self.matcher.clone();
            dirty = tokio::task::spawn_blocking(move || {
                matcher.update_all_game_cache(all);
                *dirty = false;
                dirty
            })
            .await?;
        }
        Ok(dirty)
    }

    pub async fn search_games_by_name(
        &self,
        name: &str,
    ) -> anyhow::Result<Vec<AllGameCacheOneWithThumbnailUrl>> {
        let name = name.to_string();
        self.manager
            .run(move |repos| {
                Box::pin(async move { repos.all_game_cache().search_by_name(&name).await })
            })
            .await
    }
}

/// 何もしないデフォルト Matcher（テスト・後方互換用）
struct NopMatcher;

impl GameMatcher for NopMatcher {
    fn find_candidates(
        &self,
        _queries: &[String],
    ) -> Vec<(domain::all_game_cache::AllGameCacheOne, f32)> {
        Vec::new()
    }
    fn update_all_game_cache(&self, _new_cache: domain::all_game_cache::AllGameCache) {}
}
