use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::stream::{self, StreamExt};
use std::collections::{HashMap, HashSet};

use domain::repository::manager::RepositoryManager;
use domain::repository::save_image_queue::ImageSaveQueueRepository;
use domain::repository::RepositoriesExt;
use domain::save_image_queue::{ImagePreprocess, ImageSaveQueueRow, ImageSrcType};
use domain::service::image_queue_event::ImageQueueWorkerEventHandler;
use domain::service::save_path_resolver::SavePathResolver;
use domain::windows::shell_link::ShellLink as _;
use domain::windows::WindowsExt;

use crate::icon::IconServiceImpl;

use super::preprocess::{run_preprocess, RemoteImage};
use super::resolver::resolve_local;
use super::types::SourceDecision;

pub struct ImageQueueWorker<M, R, W>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt + Send + Sync + 'static,
{
    manager: Arc<M>,
    resolver: Arc<dyn SavePathResolver>,
    windows: Arc<W>,
    event_handler: Option<Arc<dyn ImageQueueWorkerEventHandler + Send + Sync>>,
    _marker: PhantomData<R>,
}

impl<M, R, W> ImageQueueWorker<M, R, W>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt + Send + Sync + 'static,
{
    pub fn new(manager: Arc<M>, resolver: Arc<dyn SavePathResolver>, windows: Arc<W>) -> Self {
        Self {
            manager,
            resolver,
            windows,
            event_handler: None,
            _marker: PhantomData,
        }
    }

    pub fn new_with_event_handler(
        manager: Arc<M>,
        resolver: Arc<dyn SavePathResolver>,
        windows: Arc<W>,
        event_handler: Arc<dyn ImageQueueWorkerEventHandler + Send + Sync>,
    ) -> Self {
        Self {
            manager,
            resolver,
            windows,
            event_handler: Some(event_handler),
            _marker: PhantomData,
        }
    }

    pub async fn drain_until_empty(&self) -> anyhow::Result<()> {
        // 別プロセスも同じ未処理行を読めるため、取得前から完了記録まで DB ごとに
        // 1 ワーカーに限定する。ネットワーク待ちの間も DB 自体の書き込みは妨げない。
        let lock_path = Path::new(&self.resolver.db_file_path()).with_extension("image-queue.lock");
        let _worker_lock = crate::file_lock::lock_exclusive(lock_path).await?;
        if let Some(handler) = &self.event_handler {
            let _ = handler.on_worker_started().await;
        }
        let result = self.drain().await;
        if let Some(handler) = &self.event_handler {
            // 読み込み・記録に失敗したときも、残っている進捗ログを保存する。
            let _ = handler.on_worker_finished().await;
        }
        result
    }

    async fn drain(&self) -> anyhow::Result<()> {
        loop {
            let mut items = self
                .manager
                .run(|repos| {
                    Box::pin(async move {
                        let mut iq = repos.image_queue();
                        iq.list(true, 50).await
                    })
                })
                .await?;
            if items.is_empty() {
                break;
            }
            // アップデート前に登録され、まだ処理していない PNG のジョブも WebP にする。
            for item in &mut items {
                if matches!(item.preprocess, ImagePreprocess::ResizeForWidth400) {
                    item.dst_path = Path::new(&item.dst_path)
                        .with_extension("webp")
                        .to_string_lossy()
                        .into_owned();
                }
            }
            // 1) バッチ内ショートカットのパスをユニーク収集
            let shortcut_srcs: Vec<String> = {
                let set: HashSet<String> = items
                    .iter()
                    .filter(|it| {
                        matches!(it.src_type, ImageSrcType::Shortcut)
                            && !Path::new(&it.dst_path).exists()
                    })
                    .map(|it| it.src.clone())
                    .collect();
                set.into_iter().collect()
            };

            // 2) get_lnk_metadatas を OS スレッドで一括実行（必要時のみ）
            let shortcut_metas: HashMap<String, domain::file::LnkMetadata> =
                if shortcut_srcs.is_empty() {
                    HashMap::new()
                } else {
                    let windows = Arc::clone(&self.windows);
                    tokio::task::spawn_blocking(move || {
                        windows.shell_link().get_lnk_metadatas(shortcut_srcs)
                    })
                    .await??
                };
            let shortcut_metas = Arc::new(shortcut_metas);
            // 同時処理中の画像と直後に再利用する画像だけを残し、バッチ全体の画素を保持しない。
            let mut downloads: HashMap<String, Arc<RemoteImage>> = HashMap::new();
            let mut writers = HashMap::with_capacity(items.len());
            let mut completed = stream::iter(items)
                .map(|item| {
                    downloads.retain(|url, image| *url == item.src || Arc::strong_count(image) > 1);
                    let remote = matches!(item.src_type, ImageSrcType::Url)
                        .then(|| downloads.entry(item.src.clone()).or_default().clone());
                    let shortcut_metas = &shortcut_metas;
                    // 登録順に同じ保存先の直前の処理とだけつなぐ。変換後のパスを使うので
                    // 旧 PNG のジョブと新しい WebP のジョブも同時に上書きしない。
                    let (finished, wait) = tokio::sync::oneshot::channel();
                    let previous = writers.insert(PathBuf::from(&item.dst_path), wait);
                    async move {
                        if let Some(previous) = previous {
                            let _ = previous.await;
                        }
                        let error = self
                            .process_item(&item, shortcut_metas, remote)
                            .await
                            .err()
                            .map(|e| format!("failed id={} err={e:#}", item.id.value));
                        let _ = finished.send(());
                        (item, error)
                    }
                })
                .buffer_unordered(8);

            // 通信・変換中はDBの書き込みロックを取らない。遅い1件を待たずに進捗を確定する。
            while let Some(first) = completed.next().await {
                let mut batch = vec![first];
                let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(40);
                while let Ok(Some(row)) = tokio::time::timeout_at(deadline, completed.next()).await
                {
                    batch.push(row);
                }
                self.save_results(&batch).await?;
            }
        }
        Ok(())
    }

    async fn save_results(
        &self,
        batch: &[(ImageSaveQueueRow, Option<String>)],
    ) -> anyhow::Result<()> {
        self.manager
            .run(|repos| Box::pin(async move { repos.image_queue().mark_results(batch).await }))
            .await?;
        if let Some(handler) = &self.event_handler {
            for (item, error) in batch {
                let _ = match error {
                    Some(message) => handler.on_item_failed(item, message).await,
                    None => handler.on_item_succeeded(item).await,
                };
            }
            if let Err(error) = handler.flush().await {
                log::warn!("画像処理ログを保存できませんでした: {error:#}");
            }
        }
        Ok(())
    }

    async fn process_item(
        &self,
        item: &ImageSaveQueueRow,
        shortcut_metas: &Arc<HashMap<String, domain::file::LnkMetadata>>,
        remote: Option<Arc<RemoteImage>>,
    ) -> anyhow::Result<()> {
        if let Some(h) = &self.event_handler {
            let _ = h.on_item_started(item).await;
        }
        // サムネイルの再登録はカタログ変更を含むため、保存済みでも更新する。
        if !matches!(item.preprocess, ImagePreprocess::ResizeForWidth400)
            && Path::new(&item.dst_path).exists()
        {
            return Ok(());
        }

        if let Some(remote) = remote {
            return remote.save(item).await;
        }

        // シェルや外部プログラムの応答待ち、変換、作業ファイルの後始末を同じスレッドで完結させる。
        let resolver = self.resolver.clone();
        let metas = shortcut_metas.clone();
        let src = item.src.clone();
        let dst = item.dst_path.clone();
        let src_type = item.src_type;
        let preprocess = item.preprocess;
        tokio::task::spawn_blocking(move || {
            #[cfg(windows)]
            if matches!(preprocess, ImagePreprocess::ResizeAndCropSquare256) {
                if let Some(icon) = super::resolver::read_icon(&src, src_type, &metas) {
                    let pixels = crate::image_resize::ResizeSource::new(icon.into())?;
                    return crate::icon::save_square_icon(&pixels, &dst, 256);
                }
            }
            match resolve_local(resolver.as_ref(), &src, src_type, &metas)? {
                SourceDecision::Use(local) => run_preprocess(local.path(), &dst, preprocess),
                SourceDecision::FallbackDefaultAndSkip { reason } => {
                    if matches!(preprocess, ImagePreprocess::ResizeForWidth400) {
                        anyhow::bail!("thumbnail source unavailable: {reason}");
                    }
                    IconServiceImpl::write_default_icon(&dst)?;
                    anyhow::bail!(
                        "fallback: {reason}; wrote default icon. src={src} src_type={src_type:?}"
                    );
                }
            }
        })
        .await?
    }
}
