use std::sync::Arc;

use derive_new::new;
use domain::repository::{
    all_game_cache::AllGameCacheRepository as _, manager::RepositoryManager,
    save_image_queue::ImageSaveQueueRepository as _, works::WorkRepository as _, RepositoriesExt,
};
use domain::save_image_queue::{ImagePreprocess, ImageSrcType};
use domain::service::save_path_resolver::SavePathResolver;
use domain::{thumbnail::ThumbnailService, works::Work, StrId};
use std::marker::PhantomData;

fn valid_thumbnail_url(url: &str) -> bool {
    !url.is_empty() && url != "https://www.suruga-ya.jp/database/pics/game/0.jpg"
}

#[derive(new)]
pub struct WorkThumbnailUseCase<M, R>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
{
    manager: Arc<M>,
    resolver: Arc<dyn SavePathResolver>,
    _marker: PhantomData<R>,
}

impl<M, R> WorkThumbnailUseCase<M, R>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
{
    pub async fn get_original_image(
        &self,
        work_id: String,
        service: &(impl ThumbnailService + Sync),
    ) -> anyhow::Result<Option<String>> {
        let id = StrId::<Work>::new(work_id);
        let lookup = id.clone();
        let Some(work) = self
            .manager
            .run(move |repos| {
                Box::pin(async move { repos.work().find_details_by_work_id(lookup).await })
            })
            .await?
        else {
            return Ok(None);
        };
        if let Some(path) = service.cached_original(&id) {
            return Ok(Some(path));
        }

        let lookup = id.value.clone();
        let url = self
            .manager
            .run(move |repos| {
                Box::pin(async move {
                    if let Some(url) = repos.image_queue().latest_thumbnail_url(&lookup).await? {
                        return Ok(Some(url));
                    }
                    let Some(egs_id) = work.erogamescape_id else {
                        return Ok(None);
                    };
                    let rows = repos.all_game_cache().get_by_ids(vec![egs_id]).await?;
                    Ok(rows.into_iter().next().map(|game| game.thumbnail_url))
                })
            })
            .await?;
        let Some(url) = url
            .as_deref()
            .map(str::trim)
            .filter(|url| valid_thumbnail_url(url))
        else {
            return Ok(None);
        };

        // ネットワークと画像処理の間は DB 接続を保持しない。
        let path = service.save_thumbnail(&id, url).await?;
        if let Some((width, height)) = service.get_thumbnail_size(&id).await? {
            self.manager
                .run(move |repos| {
                    Box::pin(async move {
                        repos
                            .work()
                            .upsert_work_thumbnail_size(id, width as i32, height as i32)
                            .await?;
                        Ok(())
                    })
                })
                .await?;
        }
        Ok(Some(path))
    }

    pub async fn enqueue_missing_catalog_thumbnails(&self) -> anyhow::Result<usize> {
        let resolver = self.resolver.clone();
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    let works = repos.work().list_all_details().await?;
                    let mut pending = Vec::new();
                    for work in works {
                        let Some(egs_id) = work.erogamescape_id else {
                            continue;
                        };
                        let dst = resolver.thumbnail_path(&work.work.id.value);
                        if !std::path::Path::new(&dst).exists() {
                            pending.push((egs_id, dst));
                        }
                    }
                    let mut enqueued = 0;
                    for chunk in pending.chunks(500) {
                        let ids = chunk.iter().map(|(id, _)| *id).collect();
                        let rows = repos.all_game_cache().get_by_ids(ids).await?;
                        for (id, dst) in chunk {
                            let Some(game) = rows.iter().find(|game| game.id == *id) else {
                                continue;
                            };
                            let url = game.thumbnail_url.trim();
                            if !valid_thumbnail_url(url) {
                                continue;
                            }
                            repos
                                .image_queue()
                                .enqueue(
                                    url,
                                    ImageSrcType::Url,
                                    dst,
                                    ImagePreprocess::ResizeForWidth400,
                                )
                                .await?;
                            enqueued += 1;
                        }
                    }
                    Ok(enqueued)
                })
            })
            .await
    }

    pub async fn backfill_thumbnail_sizes(&self) -> anyhow::Result<usize> {
        let resolver = self.resolver.clone();
        let updated = self
            .manager
            .run(|repos| {
                let resolver = resolver.clone();
                Box::pin(async move {
                    let mut work_repo = repos.work();
                    let ids = work_repo.list_work_ids_missing_thumbnail_size().await?;
                    let mut updated: usize = 0;
                    if !ids.is_empty() {
                        for id in ids.into_iter() {
                            let path = resolver.thumbnail_path(&id.value);
                            match image::image_dimensions(&path) {
                                Ok((w, h)) => {
                                    let _ = work_repo
                                        .upsert_work_thumbnail_size(id, w as i32, h as i32)
                                        .await;
                                    updated += 1;
                                }
                                Err(_) => {}
                            }
                        }
                    }
                    Ok::<usize, anyhow::Error>(updated)
                })
            })
            .await?;
        Ok(updated)
    }
}
