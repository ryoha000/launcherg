use super::*;
use domain::repository::works::{
    LocalRegistrationSnapshot, NewLocalRegistration, WorkRegistrationCandidate,
};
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
        let mut keys = Vec::with_capacity(requests.len());
        for req in &requests {
            let source = domain::scan::local_path_key(Path::new(&req.source_path));
            anyhow::ensure!(
                !source.is_empty() && !req.insert.title.trim().is_empty(),
                "保存先と作品名が必要です"
            );
            keys.push((source, req.egs_id));
        }
        let resolver = self.resolver.clone();
        let windows = self.windows.clone();
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    // 同時スキャンの重複を避けるため、照合用の読み取りも登録と同じトランザクションで行う。
                    let snapshot = repos.work().local_registration_snapshot(&keys).await?;
                    let paths = resolver.clone();
                    let batch = tokio::task::spawn_blocking(move || {
                        prepare_local(requests, keys, snapshot, paths.as_ref())
                    })
                    .await?;
                    repos.work().insert_local_registrations(batch.rows).await?;
                    batch.images.enqueue(&repos, resolver).await?;
                    if !batch.links.is_empty() {
                        tokio::task::spawn_blocking(move || {
                            let mut directories = std::collections::HashSet::new();
                            for link in &batch.links {
                                if let Some(parent) = Path::new(&link.dest_lnk_path).parent() {
                                    if directories.insert(parent) {
                                        std::fs::create_dir_all(parent)?;
                                    }
                                }
                            }
                            windows.shell_link().create_bulk(batch.links)
                        })
                        .await??;
                    }
                    Ok(batch.results)
                })
            })
            .await
    }
}

#[derive(Default)]
struct LocalBatch {
    rows: Vec<NewLocalRegistration>,
    images: images::RegistrationImages,
    links: Vec<CreateShortcutRequest>,
    results: Vec<WorkRegistrationResult>,
}

fn match_local<'a>(
    candidates: &'a [WorkRegistrationCandidate],
    req: &LocalWorkRegistrationRequest,
    launch_path: Option<&str>,
) -> Option<&'a WorkRegistrationCandidate> {
    let paths = [Some(req.source_path.as_str()), launch_path];
    best_match(candidates, |candidate| {
        if candidate.has_store && !candidate.has_local {
            local_match_score(&candidate.title, &paths)
        } else {
            0
        }
    })
    .or_else(|| {
        best_match(candidates, |candidate| {
            if candidate.has_local {
                let existing = [
                    candidate.local_source.as_deref(),
                    candidate.install_path.as_deref(),
                ];
                local_match_score(&candidate.title, &paths)
                    .max(local_match_score(&req.insert.title, &existing))
            } else {
                0
            }
        })
    })
}

fn prepare_local(
    requests: Vec<LocalWorkRegistrationRequest>,
    keys: Vec<(String, Option<i32>)>,
    mut snapshot: LocalRegistrationSnapshot,
    resolver: &dyn SavePathResolver,
) -> LocalBatch {
    let mut batch = LocalBatch::default();
    batch.results.reserve(requests.len());
    for (req, (source, egs_id)) in requests.into_iter().zip(keys) {
        // すでに登録された保存先なら、推測・起動先・画像を一切上書きしない。
        if let Some(work_id) = snapshot.sources.get(&source) {
            batch.results.push(WorkRegistrationResult {
                resolved_keys: Vec::new(),
                work_id: work_id.clone(),
                is_new_work: false,
            });
            continue;
        }
        let launch_path = req.insert.path.as_ref().map(|path| match path {
            RegisterWorkPath::Exe { exe_path } => exe_path.as_str(),
            RegisterWorkPath::Lnk { lnk_path } => lnk_path.as_str(),
        });
        let matched = egs_id
            .and_then(|id| snapshot.candidates.get(&id))
            .and_then(|candidates| match_local(candidates, &req, launch_path));
        let is_new_work = matched.is_none();
        let has_local = matched.is_some_and(|row| row.has_local);
        let work_id = matched
            .map(|row| row.work_id.clone())
            .unwrap_or_else(|| domain::StrId::new(uuid::Uuid::new_v4().to_string()));
        let mut row = NewLocalRegistration {
            work_id: work_id.clone(),
            new_work: is_new_work.then(|| {
                (
                    domain::works::NewWork::new(req.insert.title.clone()),
                    egs_id,
                )
            }),
            source,
            lnk_path: None,
            install: None,
        };
        if !has_local {
            let original = launch_path.unwrap_or(&row.source);
            if Path::new(original).exists() {
                row.install = Some((chrono::Local::now(), original.to_owned()));
            }
            row.lnk_path = match &req.insert.path {
                Some(RegisterWorkPath::Lnk { lnk_path }) => Some(lnk_path.clone()),
                Some(RegisterWorkPath::Exe { exe_path }) => {
                    let dst = resolver.lnk_new_path(&work_id.value);
                    batch.links.push(CreateShortcutRequest {
                        target_path: exe_path.clone(),
                        dest_lnk_path: dst.clone(),
                        working_dir: Path::new(exe_path)
                            .parent()
                            .map(|p| p.display().to_string()),
                        arguments: None,
                        icon_path: None,
                    });
                    Some(dst)
                }
                None => None,
            };
        }

        // 後続の照合には work_registration_candidates ビューと同じ最小の保存先を見せる。
        snapshot.sources.insert(row.source.clone(), work_id.clone());
        if let Some(id) = egs_id {
            let candidates = snapshot.candidates.entry(id).or_default();
            if let Some(candidate) = candidates.iter_mut().find(|c| c.work_id == work_id) {
                candidate.has_local = true;
                if candidate
                    .local_source
                    .as_ref()
                    .is_none_or(|old| old > &row.source)
                {
                    candidate.local_source = Some(row.source.clone());
                }
                if let Some((_, path)) = &row.install {
                    candidate.install_path = Some(path.clone());
                }
            } else {
                candidates.push(WorkRegistrationCandidate {
                    work_id: work_id.clone(),
                    title: req.insert.title.clone(),
                    has_store: false,
                    has_local: true,
                    local_source: Some(row.source.clone()),
                    install_path: row.install.as_ref().map(|(_, path)| path.clone()),
                });
            }
        }
        let resolved_keys: Vec<_> = egs_id
            .into_iter()
            .map(UniqueWorkKey::ErogamescapeId)
            .collect();
        if !has_local {
            batch
                .images
                .add(&work_id.value, &resolved_keys, req.insert, is_new_work);
        }
        batch.rows.push(row);
        batch.results.push(WorkRegistrationResult {
            resolved_keys,
            work_id,
            is_new_work,
        });
    }
    batch
}
