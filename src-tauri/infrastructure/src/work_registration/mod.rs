use std::marker::PhantomData;
use std::path::Path;
use std::sync::Arc;

use domain::repository::{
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
    RegisterWorkPath, UniqueWorkKey, WorkRegistrationRequest, WorkRegistrationResult,
    WorkRegistrationService,
};
use domain::windows::shell_link::{CreateShortcutRequest, ShellLink as _};
use domain::windows::WindowsExt;

mod images;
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
                Box::pin(async move {
                    let (mut stores, inferred) =
                        matching::StoreOwners::load(&repos, &requests).await?;
                    let mut images = images::RegistrationImages::default();
                    let mut infos = Vec::new();
                    let mut results = Vec::with_capacity(requests.len());
                    let mut exe_reqs: Vec<CreateShortcutRequest> = Vec::new();
                    let mut to_insert_lnk: Vec<(domain::StrId<domain::works::Work>, String)> =
                        Vec::new();

                    let bulk = requests.len() > 1;
                    for (mut req, inferred_id) in requests.into_iter().zip(inferred) {
                        let owner = stores.owner(&req).cloned();
                        let linked = owner.as_ref().and_then(|id| stores.linked_id(id)).is_some();
                        if let Some(id) = inferred_id.filter(|_| !linked) {
                            req.keys.push(UniqueWorkKey::ErogamescapeId(id));
                        }
                        if let Some(info) = req.insert.egs_info.take() {
                            infos.push(info);
                        }
                        if bulk {
                            if let Some(work_id) = stores.stage_new(&req) {
                                images.add(&work_id.value, &req.keys, req.insert, true);
                                results.push(WorkRegistrationResult {
                                    resolved_keys: req.keys,
                                    work_id,
                                    is_new_work: true,
                                });
                                continue;
                            }
                            // 次の照合で、同じバッチの新規商品も既存候補として扱えるようにする。
                            stores.flush(&repos).await?;
                        }
                        let existing_work_id = match owner {
                            Some(id) => Some(id),
                            None if stores.has_no_candidates(&req) => None,
                            None => matching::find_catalog_match(&repos, &req).await?,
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
                        let mut resolved_keys = Vec::with_capacity(req.keys.len());
                        for key in req.keys {
                            if let Some((owner, stored_key)) = stores.get(&key) {
                                if *owner != work_id {
                                    continue;
                                }
                                if *stored_key == key {
                                    resolved_keys.push(key);
                                    continue;
                                }
                            }
                            match &key {
                                UniqueWorkKey::ErogamescapeId(id) => {
                                    if stores.linked_id(&work_id) != Some(*id) {
                                        repos
                                            .work()
                                            .upsert_erogamescape_map(work_id.clone(), *id)
                                            .await?;
                                    }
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
                                }
                            }
                            stores.record(&key, &work_id);
                            resolved_keys.push(key);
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

                        // 親パック関連付け
                        if let Some(parent_pack_key) = req.insert.parent_pack_dmm_key.take() {
                            repos
                                .work_parent_packs()
                                .add(work_id.clone(), parent_pack_key)
                                .await?;
                        }

                        images.add(&work_id.value, &resolved_keys, req.insert, is_new_work);
                        results.push(WorkRegistrationResult {
                            resolved_keys,
                            work_id,
                            is_new_work,
                        });
                    }

                    stores.flush(&repos).await?;

                    // 作品照合には不要な付随情報は登録順を保ったまま最後に保存する。
                    repos.erogamescape().upsert_information_batch(infos).await?;
                    images.enqueue(&repos, resolver).await?;

                    // EXE の .lnk を一括作成
                    if !exe_reqs.is_empty() {
                        tokio::task::spawn_blocking(move || {
                            windows.shell_link().create_bulk(exe_reqs)
                        })
                        .await??;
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

#[cfg(test)]
mod tests;
