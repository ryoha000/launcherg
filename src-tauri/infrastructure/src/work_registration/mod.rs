use std::collections::HashMap;
use std::marker::PhantomData;
use std::path::Path;
use std::sync::Arc;

use domain::repository::{
    all_game_cache::AllGameCacheRepository,
    erogamescape::ErogamescapeRepository,
    manager::RepositoryManager,
    save_image_queue::ImageSaveQueueRepository,
    work_lnk::{NewWorkLnk, WorkLnkRepository},
    work_parent_packs::WorkParentPacksRepository,
    works::{DlsiteWorkRepository, DmmWorkRepository, WorkRepository},
    RepositoriesExt,
};
use domain::save_image_queue::{ImagePreprocess, ImageSrcType};
use domain::service::save_path_resolver::SavePathResolver;
use domain::service::work_registration::{
    ImageApply, ImageSource, ImageStrategy, RegisterWorkPath, UniqueWorkKey,
    WorkRegistrationRequest, WorkRegistrationResult, WorkRegistrationService,
};
use domain::windows::shell_link::{CreateShortcutRequest, ShellLink as _};
use domain::windows::WindowsExt;

mod local;
#[cfg(test)]
mod local_test;
pub(crate) mod matching;

pub struct WorkRegistrationServiceImpl<M, R, W>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt + Send + Sync + 'static,
{
    manager: Arc<M>,
    resolver: Arc<dyn SavePathResolver>,
    windows: Arc<W>,
    _marker: PhantomData<R>,
}

impl<M, R, W> WorkRegistrationServiceImpl<M, R, W>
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
            _marker: PhantomData,
        }
    }
}

impl<M, R, W> WorkRegistrationService for WorkRegistrationServiceImpl<M, R, W>
where
    M: RepositoryManager<R> + Send + Sync + 'static,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt + Send + Sync + 'static,
{
    async fn update_catalog(
        &self,
        work_id: domain::StrId<domain::works::Work>,
        egs_id: i32,
        title: String,
        thumbnail_url: String,
    ) -> anyhow::Result<()> {
        self.update_local_catalog(work_id, egs_id, title, thumbnail_url)
            .await
    }

    async fn register_local(
        &self,
        requests: Vec<domain::service::work_registration::LocalWorkRegistrationRequest>,
    ) -> anyhow::Result<Vec<WorkRegistrationResult>> {
        self.register_local_inner(requests).await
    }

    async fn register(
        &self,
        requests: Vec<WorkRegistrationRequest>,
    ) -> anyhow::Result<Vec<WorkRegistrationResult>> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }

        let resolver = self.resolver.clone();
        let windows = self.windows.clone();

        // 単一トランザクションで処理
        let results = self
            .manager
            .run_in_transaction(move |repos| {
                let resolver = resolver.clone();
                let windows = windows.clone();
                let mut requests = requests;
                Box::pin(async move {
                    let mut egs_ids = requests
                        .iter()
                        .flat_map(|req| &req.keys)
                        .filter_map(|key| match key {
                            UniqueWorkKey::ErogamescapeId(id) => Some(*id),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    egs_ids.sort_unstable();
                    egs_ids.dedup();
                    let mut egs_to_agc = HashMap::new();
                    if !egs_ids.is_empty() {
                        for game in repos.all_game_cache().get_by_ids(egs_ids).await? {
                            egs_to_agc.insert(game.id, game);
                        }
                    }
                    let mut results = Vec::new();
                    let mut exe_reqs: Vec<CreateShortcutRequest> = Vec::new();
                    let mut to_insert_lnk: Vec<(domain::StrId<domain::works::Work>, String)> =
                        Vec::new();

                    let mut title_index = None;
                    for req in &mut requests {
                        // 識別子の照合は書き込みと同じトランザクションで行う。
                        let mut store_owners = Vec::with_capacity(req.keys.len());
                        for key in &req.keys {
                            let owner = match key {
                                UniqueWorkKey::Dmm { store_id, .. } => repos
                                    .dmm_work()
                                    .find_by_store_id(store_id)
                                    .await?
                                    .map(|work| work.work_id),
                                UniqueWorkKey::Dlsite { store_id, .. } => repos
                                    .dlsite_work()
                                    .find_by_store_id(store_id)
                                    .await?
                                    .map(|work| work.work_id),
                                UniqueWorkKey::ErogamescapeId(_) => None,
                            };
                            store_owners.push(owner);
                        }
                        if let Some(id) = matching::infer_store_catalog_id(
                            &repos,
                            req,
                            store_owners.iter().flatten().next(),
                            &mut title_index,
                        )
                        .await?
                        {
                            req.keys.push(UniqueWorkKey::ErogamescapeId(id));
                            store_owners.push(None);
                            if let std::collections::hash_map::Entry::Vacant(entry) =
                                egs_to_agc.entry(id)
                            {
                                if let Some(game) =
                                    repos.all_game_cache().get_by_ids(vec![id]).await?.pop()
                                {
                                    entry.insert(game);
                                }
                            }
                        }
                        let existing_work_id = match store_owners.iter().flatten().next() {
                            Some(owner) => Some(owner.clone()),
                            None => matching::find_catalog_match(&repos, req).await?,
                        };

                        // 新規 Work かどうかを判定（work_id 計算前に）
                        let is_new_work = existing_work_id.is_none();

                        // Work が無ければ作成
                        let work_id = match existing_work_id {
                            Some(id) => id,
                            None => {
                                repos
                                    .work()
                                    .upsert(&domain::works::NewWork::new(req.insert.title.clone()))
                                    .await?
                            }
                        };

                        // 全 keys を順に処理してマッピングを挿入（非破壊）
                        let mut resolved_keys = Vec::new();
                        for (key, owner) in req.keys.iter().zip(store_owners) {
                            if owner.is_some_and(|id| id != work_id) {
                                continue;
                            }
                            match key {
                                UniqueWorkKey::ErogamescapeId(id) => {
                                    // EGS は常時追加（他Workに影響なし）
                                    repos
                                        .work()
                                        .upsert_erogamescape_map(work_id.clone(), *id)
                                        .await?;
                                    resolved_keys.push(key.clone());
                                }
                                UniqueWorkKey::Dmm {
                                    store_id,
                                    category,
                                    subcategory,
                                } => {
                                    let _ = repos
                                        .dmm_work()
                                        .upsert(&domain::works::NewDmmWork::new(
                                            store_id.clone(),
                                            category.clone(),
                                            subcategory.clone(),
                                            work_id.clone(),
                                        ))
                                        .await?;
                                    resolved_keys.push(key.clone());
                                }
                                UniqueWorkKey::Dlsite { store_id, category } => {
                                    let _ = repos
                                        .dlsite_work()
                                        .upsert(&domain::works::NewDlsiteWork::new(
                                            store_id.clone(),
                                            category.clone(),
                                            work_id.clone(),
                                        ))
                                        .await?;
                                    resolved_keys.push(key.clone());
                                }
                            }
                        }

                        // EGS 情報の upsert
                        if let Some(ref egs_info) = req.insert.egs_info {
                            repos.erogamescape().upsert_information(egs_info).await?;
                        }

                        // パス登録（LNK/EXE）
                        if let Some(ref path) = req.insert.path {
                            let src_path = match path {
                                RegisterWorkPath::Lnk { lnk_path } => {
                                    to_insert_lnk.push((work_id.clone(), lnk_path.clone()));
                                    lnk_path.clone()
                                }
                                RegisterWorkPath::Exe { exe_path } => {
                                    let dst = resolver.lnk_new_path(&work_id.value);
                                    if let Some(parent) = Path::new(&dst).parent() {
                                        let _ = std::fs::create_dir_all(parent);
                                    }
                                    let working_dir = Path::new(exe_path)
                                        .parent()
                                        .map(|p| p.display().to_string());
                                    exe_reqs.push(CreateShortcutRequest {
                                        target_path: exe_path.clone(),
                                        dest_lnk_path: dst.clone(),
                                        working_dir,
                                        arguments: None,
                                        icon_path: None,
                                    });
                                    to_insert_lnk.push((work_id.clone(), dst));
                                    exe_path.clone()
                                }
                            };

                            // install_at と original_path を記録
                            if let Ok(meta) = std::fs::metadata(&src_path) {
                                let created = meta.created().ok();
                                let modified = meta.modified().ok();
                                if let Some(best_st) = match (created, modified) {
                                    (Some(c), Some(m)) => Some(if m > c { m } else { c }),
                                    (Some(c), None) => Some(c),
                                    (None, Some(m)) => Some(m),
                                    _ => None,
                                } {
                                    // SystemTime を chrono::DateTime<Local> に変換
                                    let best_dt_local =
                                        chrono::DateTime::<chrono::Utc>::from(best_st)
                                            .with_timezone(&chrono::Local);
                                    if let Err(e) = repos
                                        .work()
                                        .update_install_by_work_id(
                                            work_id.clone(),
                                            best_dt_local,
                                            src_path.clone(),
                                        )
                                        .await
                                    {
                                        log::warn!(
                                            "Failed to update install_at for work_id={}: {}",
                                            work_id.value,
                                            e
                                        );
                                    }
                                }
                            } else {
                                log::warn!("Failed to get metadata for path: {}", src_path);
                            }
                        }

                        // アイコン処理
                        if let Some(ref icon_apply) = req.insert.icon {
                            let icon_dst = resolver.icon_png_path(&work_id.value);
                            let icon_exists = Path::new(&icon_dst).exists();

                            if should_apply_image(
                                icon_apply.strategy.clone(),
                                is_new_work,
                                icon_exists,
                            ) {
                                if let Some((src_path, src_type)) =
                                    resolve_image_src(req, icon_apply, &egs_to_agc)
                                {
                                    repos
                                        .image_queue()
                                        .enqueue(
                                            &src_path,
                                            src_type,
                                            &icon_dst,
                                            ImagePreprocess::ResizeAndCropSquare256,
                                        )
                                        .await?;
                                }
                            }
                        }

                        // サムネイル処理
                        if let Some(ref thumb_apply) = req.insert.thumbnail {
                            let thumb_dst = resolver.thumbnail_webp_path(&work_id.value);
                            let thumb_exists =
                                Path::new(&resolver.thumbnail_path(&work_id.value)).is_file();

                            if should_apply_image(
                                thumb_apply.strategy.clone(),
                                is_new_work,
                                thumb_exists,
                            ) {
                                if let Some((src_path, src_type)) =
                                    resolve_image_src(req, thumb_apply, &egs_to_agc)
                                {
                                    repos
                                        .image_queue()
                                        .enqueue(
                                            &src_path,
                                            src_type,
                                            &thumb_dst,
                                            ImagePreprocess::ResizeForWidth400,
                                        )
                                        .await?;
                                }
                            }
                        }

                        // 親パック関連付け
                        if let Some(parent_pack_key) = req.insert.parent_pack_dmm_key.clone() {
                            repos
                                .work_parent_packs()
                                .add(work_id.clone(), parent_pack_key)
                                .await?;
                        }

                        results.push(WorkRegistrationResult {
                            resolved_keys,
                            work_id: work_id.clone(),
                            is_new_work,
                        });
                    }

                    // EXE の .lnk を一括作成
                    if !exe_reqs.is_empty() {
                        windows.shell_link().create_bulk(exe_reqs)?;
                    }

                    // work_lnk に登録
                    for (work_id, lnk_path) in to_insert_lnk.into_iter() {
                        repos
                            .work_lnk()
                            .insert(&NewWorkLnk { work_id, lnk_path })
                            .await?;
                    }

                    Ok::<Vec<WorkRegistrationResult>, anyhow::Error>(results)
                })
            })
            .await?;

        Ok(results)
    }
}

/// 画像適用の戦略に基づいて、適用すべきかどうかを判定する
fn should_apply_image(strategy: ImageStrategy, is_new_work: bool, dst_exists: bool) -> bool {
    match strategy {
        ImageStrategy::Always => true,
        ImageStrategy::OnlyIfNew => is_new_work,
        ImageStrategy::OnlyIfMissing => !dst_exists,
        ImageStrategy::Never => false,
    }
}

/// 画像ソースを解決し、ソースパスとImageSrcTypeを返す
fn resolve_image_src(
    req: &WorkRegistrationRequest,
    apply: &ImageApply,
    egs_to_agc: &HashMap<i32, domain::all_game_cache::AllGameCacheOneWithThumbnailUrl>,
) -> Option<(String, ImageSrcType)> {
    match &apply.source {
        ImageSource::FromUrl(url) => Some((url.clone(), ImageSrcType::Url)),
        ImageSource::FromEgs => {
            // EGS から取得（keys 内の EGS キーを探索）
            let mut found_url = None;
            for key in req.keys.iter() {
                if let UniqueWorkKey::ErogamescapeId(id) = key {
                    if let Some(gc) = egs_to_agc.get(id) {
                        if !gc.thumbnail_url.is_empty() {
                            found_url = Some(gc.thumbnail_url.clone());
                            break;
                        }
                    }
                }
            }
            found_url.map(|url| (url, ImageSrcType::Url))
        }
        ImageSource::FromPath(path) => {
            let (src_path, src_type) = match path {
                RegisterWorkPath::Lnk { lnk_path } => (lnk_path.clone(), ImageSrcType::Shortcut),
                RegisterWorkPath::Exe { exe_path } => (exe_path.clone(), ImageSrcType::Exe),
            };
            Some((src_path, src_type))
        }
    }
}

#[cfg(test)]
mod tests;
