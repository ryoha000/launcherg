use super::*;
use domain::service::work_registration::LocalWorkRegistrationRequest;
use matching::{best_match, local_match_score};

impl<M, R, W> WorkRegistrationServiceImpl<M, R, W>
where
    M: RepositoryManager<R> + Send + Sync + 'static,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt + Send + Sync + 'static,
{
    pub(super) async fn update_local_catalog(
        &self,
        work_id: domain::StrId<domain::works::Work>,
        egs_id: i32,
        title: String,
        thumbnail_url: String,
    ) -> anyhow::Result<()> {
        let thumbnail = self.resolver.thumbnail_webp_path(&work_id.value);
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    anyhow::ensure!(
                        egs_id > 0 && !title.trim().is_empty(),
                        "作品名とカタログIDが必要です"
                    );
                    anyhow::ensure!(
                        repos
                            .work()
                            .find_details_by_work_id(work_id.clone())
                            .await?
                            .is_some(),
                        "登録が見つかりません"
                    );
                    repos
                        .work()
                        .upsert_erogamescape_map(work_id.clone(), egs_id)
                        .await?;
                    repos.work().update_title(work_id, &title).await?;
                    if !thumbnail_url.is_empty() {
                        repos
                            .image_queue()
                            .enqueue(
                                &thumbnail_url,
                                ImageSrcType::Url,
                                &thumbnail,
                                ImagePreprocess::ResizeForWidth400,
                            )
                            .await?;
                    }
                    Ok(())
                })
            })
            .await
    }

    pub(super) async fn register_local_inner(
        &self,
        requests: Vec<LocalWorkRegistrationRequest>,
    ) -> anyhow::Result<Vec<WorkRegistrationResult>> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        let resolver = self.resolver.clone();
        let windows = self.windows.clone();
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    let mut results = Vec::new();
                    let mut links = Vec::new();
                    for req in requests {
                        let source = domain::scan::local_path_key(Path::new(&req.source_path));
                        anyhow::ensure!(
                            !source.is_empty() && !req.insert.title.trim().is_empty(),
                            "保存先と作品名が必要です"
                        );
                        // 同時スキャン・同一バッチ内の重複も、トランザクション中に確認する。
                        // 既存のローカル登録を見つけた場合は、推測・パス・画像を一切上書きしない。
                        if let Some(work_id) =
                            repos.work().find_work_id_by_local_source(&source).await?
                        {
                            results.push(WorkRegistrationResult {
                                resolved_keys: Vec::new(),
                                work_id,
                                is_new_work: false,
                            });
                            continue;
                        }
                        let mut existing = None;
                        let mut existing_has_local = false;
                        if let Some(egs_id) = req.egs_id {
                            let candidates =
                                repos.work().find_registration_candidates(egs_id).await?;
                            let launch_path = req.insert.path.as_ref().map(|path| match path {
                                RegisterWorkPath::Exe { exe_path } => exe_path.as_str(),
                                RegisterWorkPath::Lnk { lnk_path } => lnk_path.as_str(),
                            });
                            let req_paths = [Some(req.source_path.as_str()), launch_path];
                            let store_only = best_match(&candidates, |candidate| {
                                if candidate.has_store && !candidate.has_local {
                                    local_match_score(&candidate.title, &req_paths)
                                } else {
                                    0
                                }
                            });
                            let matched = store_only.or_else(|| {
                                best_match(&candidates, |candidate| {
                                    if candidate.has_local {
                                        let candidate_paths = [
                                            candidate.local_source.as_deref(),
                                            candidate.install_path.as_deref(),
                                        ];
                                        local_match_score(&candidate.title, &req_paths).max(
                                            local_match_score(&req.insert.title, &candidate_paths),
                                        )
                                    } else {
                                        0
                                    }
                                })
                            });
                            if let Some(candidate) = matched {
                                existing = Some(candidate.work_id.clone());
                                existing_has_local = candidate.has_local;
                            }
                        }
                        let is_new_work = existing.is_none();
                        let work_id = match existing {
                            Some(id) => id,
                            None => {
                                repos
                                    .work()
                                    .upsert(&domain::works::NewWork::new(req.insert.title.clone()))
                                    .await?
                            }
                        };
                        repos
                            .work()
                            .insert_local_source(work_id.clone(), &source)
                            .await?;
                        if existing_has_local {
                            // すでにローカル登録済みの同一作品へ別パスを紐づける場合は、既存の起動先・画像を保持する。
                            results.push(WorkRegistrationResult {
                                resolved_keys: req
                                    .egs_id
                                    .map(|id| vec![UniqueWorkKey::ErogamescapeId(id)])
                                    .unwrap_or_default(),
                                work_id,
                                is_new_work: false,
                            });
                            continue;
                        }
                        let mut resolved_keys = Vec::new();
                        let mut catalog = HashMap::new();
                        if let Some(id) = req.egs_id {
                            if is_new_work {
                                repos
                                    .work()
                                    .upsert_erogamescape_map(work_id.clone(), id)
                                    .await?;
                            }
                            resolved_keys.push(UniqueWorkKey::ErogamescapeId(id));
                            for game in repos.all_game_cache().get_by_ids(vec![id]).await? {
                                catalog.insert(game.id, game);
                            }
                        }
                        let mut original_path = source.clone();
                        if let Some(path) = &req.insert.path {
                            let link = match path {
                                RegisterWorkPath::Lnk { lnk_path } => {
                                    original_path = lnk_path.clone();
                                    lnk_path.clone()
                                }
                                RegisterWorkPath::Exe { exe_path } => {
                                    original_path = exe_path.clone();
                                    let dst = resolver.lnk_new_path(&work_id.value);
                                    if let Some(parent) = Path::new(&dst).parent() {
                                        std::fs::create_dir_all(parent)?;
                                    }
                                    links.push(CreateShortcutRequest {
                                        target_path: exe_path.clone(),
                                        dest_lnk_path: dst.clone(),
                                        working_dir: Path::new(exe_path)
                                            .parent()
                                            .map(|p| p.display().to_string()),
                                        arguments: None,
                                        icon_path: None,
                                    });
                                    dst
                                }
                            };
                            repos
                                .work_lnk()
                                .insert(&NewWorkLnk {
                                    work_id: work_id.clone(),
                                    lnk_path: link,
                                })
                                .await?;
                        }
                        // 起動先未選択でも、本体を置いているフォルダを記録してライブラリに残す。
                        if Path::new(&original_path).exists() {
                            repos
                                .work()
                                .update_install_by_work_id(
                                    work_id.clone(),
                                    chrono::Local::now(),
                                    original_path,
                                )
                                .await?;
                        }
                        let image_req = WorkRegistrationRequest {
                            keys: resolved_keys.clone(),
                            insert: req.insert,
                        };
                        for (apply, dst, preprocess) in [
                            (
                                image_req.insert.icon.as_ref(),
                                resolver.icon_png_path(&work_id.value),
                                ImagePreprocess::ResizeAndCropSquare256,
                            ),
                            (
                                image_req.insert.thumbnail.as_ref(),
                                resolver.thumbnail_webp_path(&work_id.value),
                                ImagePreprocess::ResizeForWidth400,
                            ),
                        ] {
                            if let Some(apply) = apply {
                                if should_apply_image(
                                    apply.strategy.clone(),
                                    is_new_work,
                                    match preprocess {
                                        ImagePreprocess::ResizeForWidth400 => {
                                            Path::new(&resolver.thumbnail_path(&work_id.value))
                                                .is_file()
                                        }
                                        _ => Path::new(&dst).exists(),
                                    },
                                ) {
                                    if let Some((src, kind)) =
                                        resolve_image_src(&image_req, apply, &catalog)
                                    {
                                        repos
                                            .image_queue()
                                            .enqueue(&src, kind, &dst, preprocess)
                                            .await?;
                                    }
                                }
                            }
                        }
                        results.push(WorkRegistrationResult {
                            resolved_keys,
                            work_id,
                            is_new_work,
                        });
                    }
                    if !links.is_empty() {
                        windows.shell_link().create_bulk(links)?;
                    }
                    Ok(results)
                })
            })
            .await
    }
}
