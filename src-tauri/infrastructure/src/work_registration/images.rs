use std::{collections::HashMap, sync::Arc};

use domain::{
    repository::{
        all_game_cache::AllGameCacheRepository, save_image_queue::ImageSaveQueueRepository,
        RepositoriesExt,
    },
    save_image_queue::{ImagePreprocess, ImageSrcType, NewImageSave},
    service::{
        image_paths::ImagePaths,
        save_path_resolver::SavePathResolver,
        work_registration::{
            ImageApply, ImageSource, ImageStrategy, RegisterWorkPath, UniqueWorkKey, WorkInsert,
        },
    },
};

struct PendingImage {
    id: String,
    apply: ImageApply,
    preprocess: ImagePreprocess,
    catalog_ids: Vec<i32>,
}

/// 途中の登録で確定したカタログIDも含め、画像の取得元と保存先を一括で解決する。
#[derive(Default)]
pub(super) struct RegistrationImages {
    pending: Vec<PendingImage>,
}

impl RegistrationImages {
    pub(super) fn add(
        &mut self,
        id: &str,
        keys: &[UniqueWorkKey],
        insert: WorkInsert,
        is_new: bool,
    ) {
        for (apply, preprocess) in [
            (insert.icon, ImagePreprocess::ResizeAndCropSquare256),
            (insert.thumbnail, ImagePreprocess::ResizeForWidth400),
        ] {
            let Some(apply) = apply else { continue };
            if apply.strategy == ImageStrategy::Never
                || (apply.strategy == ImageStrategy::OnlyIfNew && !is_new)
            {
                continue;
            }
            let mut catalog_ids = Vec::new();
            if apply.source == ImageSource::FromEgs {
                catalog_ids.extend(keys.iter().filter_map(|key| match key {
                    UniqueWorkKey::ErogamescapeId(id) => Some(*id),
                    _ => None,
                }));
                if catalog_ids.is_empty() {
                    continue;
                }
            }
            self.pending.push(PendingImage {
                id: id.to_owned(),
                apply,
                preprocess,
                catalog_ids,
            });
        }
    }

    pub(super) async fn enqueue(
        self,
        repos: &impl RepositoriesExt,
        resolver: Arc<dyn SavePathResolver>,
    ) -> anyhow::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let mut ids: Vec<_> = self
            .pending
            .iter()
            .flat_map(|image| image.catalog_ids.iter().copied())
            .collect();
        let mut urls = HashMap::new();
        if !ids.is_empty() {
            ids.sort_unstable();
            ids.dedup();
            for game in repos.all_game_cache().get_by_ids(ids).await? {
                if !game.thumbnail_url.is_empty() {
                    urls.insert(game.id, game.thumbnail_url);
                }
            }
        }
        let jobs =
            tokio::task::spawn_blocking(move || self.resolve(resolver.as_ref(), &urls)).await?;
        repos.image_queue().enqueue_batch(jobs).await
    }

    fn resolve(
        self,
        resolver: &dyn SavePathResolver,
        urls: &HashMap<i32, String>,
    ) -> Vec<NewImageSave> {
        let mut icon_checks = 0;
        let mut thumbnail_checks = 0;
        for image in &self.pending {
            if image.apply.strategy == ImageStrategy::OnlyIfMissing {
                match image.preprocess {
                    ImagePreprocess::ResizeForWidth400 => thumbnail_checks += 1,
                    _ => icon_checks += 1,
                }
            }
        }
        let mut icons = None;
        let mut thumbnails = None;
        let mut jobs = Vec::with_capacity(self.pending.len());
        for image in self.pending {
            let (src, src_type) = match image.apply.source {
                ImageSource::FromUrl(url) => (url, ImageSrcType::Url),
                ImageSource::FromEgs => {
                    let Some(url) = image.catalog_ids.iter().find_map(|id| urls.get(id)) else {
                        continue;
                    };
                    (url.clone(), ImageSrcType::Url)
                }
                ImageSource::FromPath(RegisterWorkPath::Exe { exe_path }) => {
                    (exe_path, ImageSrcType::Exe)
                }
                ImageSource::FromPath(RegisterWorkPath::Lnk { lnk_path }) => {
                    (lnk_path, ImageSrcType::Shortcut)
                }
            };
            let paths = match image.preprocess {
                ImagePreprocess::ResizeForWidth400 => thumbnails
                    .get_or_insert_with(|| ImagePaths::thumbnails(resolver, thumbnail_checks)),
                _ => icons.get_or_insert_with(|| ImagePaths::icons(resolver, icon_checks)),
            };
            if image.apply.strategy == ImageStrategy::OnlyIfMissing
                && paths.existing(&image.id).is_some()
            {
                continue;
            }
            jobs.push(NewImageSave {
                src,
                src_type,
                dst_path: paths.destination(&image.id).to_string_lossy().into_owned(),
                preprocess: image.preprocess,
            });
        }
        jobs
    }
}
