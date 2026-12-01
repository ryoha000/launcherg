use std::sync::Arc;

use derive_new::new;
use domain::repository::{
    all_game_cache::AllGameCacheRepository as _, manager::RepositoryManager,
    save_image_queue::ImageSaveQueueRepository as _, works::WorkRepository as _, RepositoriesExt,
};
use domain::save_image_queue::{ImagePreprocess, ImageSrcType};
use domain::service::save_path_resolver::SavePathResolver;
use std::marker::PhantomData;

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
                        let dst = resolver.thumbnail_png_path(&work.work.id.value);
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
                            if url.is_empty()
                                || url == "https://www.suruga-ya.jp/database/pics/game/0.jpg"
                            {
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
                            let path = resolver.thumbnail_png_path(&id.value);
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
