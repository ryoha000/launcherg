use std::{io::Read, path::Path, sync::Arc};

use derive_new::new;
use domain::repository::{
    all_game_cache::AllGameCacheRepository as _, manager::RepositoryManager,
    save_image_queue::ImageSaveQueueRepository as _, works::WorkRepository as _, RepositoriesExt,
};
use domain::service::image_paths::ImagePaths;
use domain::service::save_path_resolver::SavePathResolver;
use domain::{thumbnail::ThumbnailService, works::Work, StrId};
use std::marker::PhantomData;

// image 0.24 の WebP デコーダーは寸法の取得だけでも画素を展開する。
// 生成済みの表紙では RIFF の長さを確認し、先頭だけで判別できる場合はそこまでで終える。
pub(crate) fn thumbnail_dimensions(path: &Path) -> Option<(u32, u32)> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("webp"))
    {
        let mut file = std::fs::File::open(path).ok()?;
        let length = file.metadata().ok()?.len();
        let mut head = [0u8; 64];
        let size = length.min(head.len() as u64) as usize;
        file.read_exact(&mut head[..size]).ok()?;
        if size < 20 || &head[..4] != b"RIFF" || &head[8..12] != b"WEBP" {
            return None;
        }
        let riff_end = 8 + u64::from(u32::from_le_bytes(head[4..8].try_into().ok()?));
        let chunk_end = 20 + u64::from(u32::from_le_bytes(head[16..20].try_into().ok()?));
        if riff_end > length || chunk_end > riff_end {
            return None;
        }
        if let Some(info) = webp::BitstreamFeatures::new(&head[..size]) {
            return Some((info.width(), info.height()));
        }
    }
    // 旧形式の PNG や、先頭だけではサイズが判明しないファイルは既存の経路で読む。
    image::image_dimensions(path).ok()
}

fn read_sizes(files: &mut [(String, std::path::PathBuf)]) -> Vec<(String, i32, i32)> {
    files
        .iter_mut()
        .filter_map(|(id, path)| {
            let (width, height) = thumbnail_dimensions(path)?;
            Some((std::mem::take(id), width as i32, height as i32))
        })
        .collect()
}

fn collect_sizes(ids: Vec<StrId<Work>>, paths: &ImagePaths) -> Vec<(String, i32, i32)> {
    let mut files: Vec<_> = ids
        .into_iter()
        .filter_map(|id| {
            let path = paths.existing(&id.value)?;
            Some((id.value, path))
        })
        .collect();

    // ファイルのある作品数だけで並列度を決める。未取得の作品が多い起動時には分割しない。
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    let chunk_size = files.len().div_ceil(workers).max(256);
    if files.len() <= chunk_size {
        return read_sizes(&mut files);
    }
    std::thread::scope(|scope| {
        let tasks: Vec<_> = files
            .chunks_mut(chunk_size)
            .map(|chunk| scope.spawn(move || read_sizes(chunk)))
            .collect();
        tasks
            .into_iter()
            .flat_map(|task| task.join().unwrap())
            .collect()
    })
}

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
        let sources = self
            .manager
            .run(|repos| {
                Box::pin(async move { repos.work().list_catalog_thumbnail_sources().await })
            })
            .await?;
        if sources.is_empty() {
            return Ok(0);
        }

        let resolver = self.resolver.clone();
        let pending = tokio::task::spawn_blocking(move || {
            let paths = ImagePaths::thumbnails(resolver.as_ref(), sources.len());
            sources
                .into_iter()
                .filter_map(|(id, url)| {
                    let url = url.trim();
                    if !valid_thumbnail_url(url) || paths.existing(&id).is_some() {
                        return None;
                    }
                    Some((
                        url.to_owned(),
                        paths.destination(&id).to_string_lossy().into_owned(),
                    ))
                })
                .collect::<Vec<_>>()
        })
        .await?;

        // 前回中断した未完了ジョブも処理を再開できるよう、必要な件数を返す。
        let count = pending.len();
        if count > 0 {
            self.manager
                .run(move |repos| {
                    Box::pin(
                        async move { repos.image_queue().ensure_catalog_thumbnails(pending).await },
                    )
                })
                .await?;
        }
        Ok(count)
    }

    pub async fn backfill_thumbnail_sizes(&self) -> anyhow::Result<usize> {
        let ids = self
            .manager
            .run(|repos| {
                Box::pin(async move { repos.work().list_work_ids_missing_thumbnail_size().await })
            })
            .await?;
        if ids.is_empty() {
            return Ok(0);
        }

        let resolver = self.resolver.clone();
        let sizes = tokio::task::spawn_blocking(move || {
            let paths = ImagePaths::thumbnails(resolver.as_ref(), ids.len());
            collect_sizes(ids, &paths)
        })
        .await?;
        if sizes.is_empty() {
            return Ok(0);
        }
        self.manager
            .run(move |repos| {
                Box::pin(async move { repos.work().fill_missing_thumbnail_sizes(sizes).await })
            })
            .await
    }
}
