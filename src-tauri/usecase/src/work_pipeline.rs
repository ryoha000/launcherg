use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI32, Ordering};
use std::{marker::PhantomData, sync::Arc};

use crate::work_thumbnail::WorkThumbnailUseCase;
use domain::pubsub::{
    DedupResultPayload, EnrichResultPayload, PubSubEvent, PubSubService,
    ScanCandidateDiscoveredPayload, ScanExploreFinishedPayload,
};
use domain::repository::{
    explored_cache::ExploredCacheRepository as _, manager::RepositoryManager,
    works::WorkRepository as _, RepositoriesExt,
};
use domain::scan::{
    CandidateKind, DuplicateResolver, FileSystem, MetadataExtractor, ResolvedWork, WorkCandidate,
    WorkCandidateOrResolvedWork,
};
use domain::service::save_path_resolver::SavePathResolver;
use domain::service::work_linker::{WorkLinkTask, WorkLinker};
use domain::service::work_registration::{
    ImageApply, ImageSource, ImageStrategy, RegisterWorkPath, UniqueWorkKey, WorkInsert,
    WorkRegistrationService,
};
use domain::StrId;
use futures::StreamExt as _;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

pub struct WorkPipelineUseCase<M, R, P, FS, ME, DR, WL, RS>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    P: PubSubService + Clone + 'static,
    FS: FileSystem,
    ME: MetadataExtractor,
    DR: DuplicateResolver,
    WL: WorkLinker,
    RS: WorkRegistrationService + Send + Sync + 'static,
{
    manager: Arc<M>,
    pubsub: P,
    fs: Arc<FS>,
    extractor: Arc<ME>,
    dedup: Arc<DR>,
    resolver: Arc<dyn SavePathResolver>,
    linker: Arc<WL>,
    registrar: Arc<RS>,
    _marker: PhantomData<R>,
}

impl<M, R, P, FS, ME, DR, WL, RS> WorkPipelineUseCase<M, R, P, FS, ME, DR, WL, RS>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    P: PubSubService + Clone + 'static,
    FS: FileSystem,
    ME: MetadataExtractor + Send + Sync + 'static,
    DR: DuplicateResolver,
    WL: WorkLinker + Send + Sync + 'static,
    RS: WorkRegistrationService + Send + Sync + 'static,
{
    pub fn new(
        manager: Arc<M>,
        pubsub: P,
        fs: Arc<FS>,
        extractor: Arc<ME>,
        dedup: Arc<DR>,
        resolver: Arc<dyn SavePathResolver>,
        linker: Arc<WL>,
        registrar: Arc<RS>,
    ) -> Self {
        Self {
            manager,
            pubsub,
            fs,
            extractor,
            dedup,
            resolver,
            linker,
            registrar,
            _marker: PhantomData,
        }
    }

    pub async fn start(
        &self,
        roots: Vec<std::path::PathBuf>,
        use_cache: bool,
    ) -> anyhow::Result<Vec<String>> {
        let rx = self.open_candidate_stream(&roots, use_cache).await?;
        // フェーズ: メタ付与（並列・ストリーミング）
        let (resolved, explored, _processed_count) = self
            .enrich_candidates_parallel_stream(ReceiverStream::new(rx))
            .await;

        // フェーズ: 重複排除
        let recognized_len = resolved.len();
        let (deduped, _duplicates) = self.deduplicate_and_notify(resolved, recognized_len);
        let (deduped, review_paths) = self.protect_existing_registrations(deduped).await?;

        // フェーズ: 永続化
        let _ = self.persist(&deduped).await?;
        // フェーズ: .lnk 保全
        let link_tasks = self.prepare_link_tasks(&deduped).await?;
        self.linker.ensure_links(link_tasks).await?;
        self.update_explored_cache(
            explored
                .into_iter()
                .filter(|p| !review_paths.contains(p))
                .collect(),
        )
        .await?;
        Ok(deduped.into_iter().map(|r| r.title).collect())
    }

    pub async fn import_without_catalog(&self, candidate: WorkCandidate) -> anyhow::Result<()> {
        let extractor = self.extractor.clone();
        let item =
            tokio::task::spawn_blocking(move || extractor.manual_import(candidate)).await??;
        let (items, _) = self.protect_existing_registrations(vec![item]).await?;
        self.persist(&items).await?;
        Ok(())
    }

    pub(crate) async fn open_candidate_stream(
        &self,
        roots: &[std::path::PathBuf],
        use_cache: bool,
    ) -> anyhow::Result<mpsc::Receiver<WorkCandidate>> {
        let pubsub = self.pubsub.clone();
        let exclude = if use_cache {
            let cache = self
                .manager
                .run(|repos| {
                    Box::pin(async move {
                        Ok::<_, anyhow::Error>(repos.explored_cache().get_all().await?)
                    })
                })
                .await?;
            Some(std::sync::Arc::new(cache))
        } else {
            None
        };

        let iter = self.fs.walk_dir(roots, exclude)?;

        let (tx, rx) = mpsc::channel::<WorkCandidate>(2048);
        tokio::spawn(async move {
            let mut discovered_count: i32 = 0;
            for c in iter {
                let path = c.path.to_string_lossy().to_string();
                match tx.try_send(c) {
                    Ok(_) => {
                        discovered_count += 1;
                        let _ = pubsub.notify(PubSubEvent::ScanCandidateDiscovered(
                            ScanCandidateDiscoveredPayload::new(
                                discovered_count,
                                path.clone(),
                            ),
                        ));
                    }
                    Err(tokio::sync::mpsc::error::TrySendError::Full(c)) => {
                        if tx.send(c).await.is_err() {
                            break;
                        }
                        discovered_count += 1;
                        let _ = pubsub.notify(PubSubEvent::ScanCandidateDiscovered(
                            ScanCandidateDiscoveredPayload::new(
                                discovered_count,
                                path.clone(),
                            ),
                        ));
                    }
                    Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => break,
                }
            }
            let _ = pubsub.notify(PubSubEvent::ScanExploreFinished(
                ScanExploreFinishedPayload::new(discovered_count),
            ));
        });
        Ok(rx)
    }

    pub(crate) async fn enrich_candidates_parallel_stream<S>(
        &self,
        candidates: S,
    ) -> (Vec<ResolvedWork>, Vec<String>, usize)
    where
        S: futures::Stream<Item = WorkCandidate> + Unpin,
    {
        let extractor = self.extractor.clone();
        let processed = std::sync::Arc::new(AtomicI32::new(0));
        let pubsub_en = &self.pubsub;
        let processed_counter = processed.clone();
        // 並列度は CPUスレッド×4（最大512）で固定
        let default_parallel = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let parallel_count = (default_parallel * 4).max(1).min(512);
        let enriched = candidates
            .map(|c| {
                let extractor = extractor.clone();
                // CPUバウンド処理はblockingプールへ
                tokio::task::spawn_blocking(move || extractor.enrich(c))
            })
            .buffer_unordered(parallel_count)
            .filter_map(move |res| {
                let pubsub = pubsub_en;
                let processed = processed_counter.clone();
                async move {
                    let _ = processed.fetch_add(1, Ordering::Relaxed) + 1;
                    match res {
                        Ok(Ok(v)) => {
                            match &v {
                                WorkCandidateOrResolvedWork::Candidate(c) => {
                                    let path = c.path.to_string_lossy().to_string();
                                    let _ = pubsub.notify(PubSubEvent::ScanEnrichResult(
                                        EnrichResultPayload::new(
                                            "candidate".into(),
                                            path,
                                            None,
                                            None,
                                        ),
                                    ));
                                }
                                WorkCandidateOrResolvedWork::Resolved(r) => {
                                    let path = r.candidate.path.to_string_lossy().to_string();
                                    let title = r.title.clone();
                                    let egs_id = r.egs_id;
                                    let mut payload = EnrichResultPayload::new(
                                        "resolved".into(),
                                        path,
                                        Some(title),
                                        egs_id,
                                    );
                                    payload.installation_root = r
                                        .installation_root
                                        .as_ref()
                                        .map(|p| p.to_string_lossy().into_owned());
                                    let _ = pubsub.notify(PubSubEvent::ScanEnrichResult(payload));
                                }
                                WorkCandidateOrResolvedWork::Recognized(r) => {
                                    let mut payload = EnrichResultPayload::new(
                                        "recognized".into(),
                                        r.candidate.path.to_string_lossy().into_owned(),
                                        Some(r.title.clone()),
                                        None,
                                    );
                                    payload.review_reason = Some(r.reason.clone());
                                    payload.installation_root =
                                        Some(r.root.to_string_lossy().into_owned());
                                    payload.catalog_candidates = r
                                        .catalog_candidates
                                        .iter()
                                        .map(|(id, title)| format!("{title} (EGS {id})"))
                                        .collect();
                                    payload.launch_candidates = r
                                        .launch_candidates
                                        .iter()
                                        .map(|p| p.to_string_lossy().into_owned())
                                        .collect();
                                    let _ = pubsub.notify(PubSubEvent::ScanEnrichResult(payload));
                                }
                            }
                            Some(v)
                        }
                        Ok(Err(_e)) => None,
                        Err(_join_err) => None,
                    }
                }
            })
            .collect::<Vec<_>>()
            .await;
        let explored = enriched
            .iter()
            .filter_map(|v| match v {
                // 確認待ちは次回も判定する。探索済みとして永久に隠さない。
                WorkCandidateOrResolvedWork::Recognized(_) => None,
                WorkCandidateOrResolvedWork::Candidate(c) => {
                    Some(c.path.to_string_lossy().to_string())
                }
                WorkCandidateOrResolvedWork::Resolved(r) => {
                    Some(r.candidate.path.to_string_lossy().to_string())
                }
            })
            .collect();
        let results = enriched
            .into_iter()
            .filter_map(|v| match v {
                WorkCandidateOrResolvedWork::Candidate(_) => None,
                WorkCandidateOrResolvedWork::Recognized(work) => Some(work.into_importable()),
                WorkCandidateOrResolvedWork::Resolved(r) => Some(r),
            })
            .collect();
        let count = processed.load(Ordering::Relaxed) as usize;
        (results, explored, count)
    }

    pub(crate) fn deduplicate_and_notify(
        &self,
        resolved: Vec<ResolvedWork>,
        recognized_len: usize,
    ) -> (Vec<ResolvedWork>, usize) {
        let deduped: Vec<ResolvedWork> = self.dedup.resolve(resolved);
        let duplicates = recognized_len.saturating_sub(deduped.len());
        let _ = self
            .pubsub
            .notify(PubSubEvent::ScanDedup(DedupResultPayload::new(
                duplicates as i32,
            )));
        (deduped, duplicates)
    }

    pub(crate) async fn persist(&self, deduped: &[ResolvedWork]) -> anyhow::Result<usize> {
        if deduped.is_empty() {
            return Ok(0);
        }
        // ResolvedWork を WorkRegistrationRequest に変換
        let requests: Vec<domain::service::work_registration::LocalWorkRegistrationRequest> =
            deduped
                .iter()
                .map(|item| {
                    let item_file_path = item.candidate.path.to_string_lossy().to_string();
                    let path = match item.candidate.kind {
                        CandidateKind::Exe => Some(RegisterWorkPath::Exe {
                            exe_path: item_file_path.clone(),
                        }),
                        CandidateKind::Shortcut => Some(RegisterWorkPath::Lnk {
                            lnk_path: item_file_path.clone(),
                        }),
                        CandidateKind::Folder | CandidateKind::Other => None,
                    };

                    // icon: FromPath/OnlyIfMissing
                    let icon = path.as_ref().map(|p| ImageApply {
                        strategy: ImageStrategy::Always,
                        source: ImageSource::FromPath(p.clone()),
                    });

                    // thumbnail: FromEgs/OnlyIfMissing
                    let thumbnail = Some(ImageApply {
                        strategy: ImageStrategy::OnlyIfMissing,
                        source: ImageSource::FromEgs,
                    });

                    domain::service::work_registration::LocalWorkRegistrationRequest {
                        source_path: item.local_key(),
                        egs_id: item.egs_id,
                        insert: WorkInsert {
                            title: item.title.clone(),
                            path,
                            egs_info: None,
                            icon,
                            thumbnail,
                            parent_pack_dmm_key: None,
                        },
                    }
                })
                .collect();

        let results = self.registrar.register_local(requests).await?;
        anyhow::ensure!(
            results.len() == deduped.len(),
            "登録処理から結果が返りませんでした"
        );
        for (item, result) in deduped.iter().zip(&results) {
            let assigned = result.resolved_keys.iter().find_map(|key| match key {
                UniqueWorkKey::ErogamescapeId(id) => Some(*id),
                _ => None,
            });
            let mut payload = EnrichResultPayload::new(
                if result.is_new_work {
                    "imported"
                } else {
                    "existing"
                }
                .into(),
                item.observed_path
                    .as_ref()
                    .unwrap_or(&item.candidate.path)
                    .to_string_lossy()
                    .into_owned(),
                Some(item.title.clone()),
                assigned,
            );
            payload.work_id = Some(result.work_id.value.clone());
            payload.installation_root = Some(item.local_key());
            payload.review_reason = if result.is_new_work {
                item.review_reason.clone().or_else(|| {
                    (assigned.is_none() && item.egs_id.is_some())
                        .then(|| "catalog_already_used".into())
                })
            } else {
                None
            };
            payload.catalog_candidates = item
                .catalog_candidates
                .iter()
                .map(|(id, title)| format!("{title} (EGS {id})"))
                .collect();
            payload.launch_candidates = item
                .launch_candidates
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            let _ = self.pubsub.notify(PubSubEvent::ScanEnrichResult(payload));
        }
        Ok(results.iter().filter(|r| r.is_new_work).count())
    }

    /// 自動スキャンは既存の起動先・ユーザーの紐付けを置換しない。
    /// タイトルを正解として再利用せず、実際のリンク先/保存先で衝突を検出する。
    pub(crate) async fn protect_existing_registrations(
        &self,
        items: Vec<ResolvedWork>,
    ) -> anyhow::Result<(Vec<ResolvedWork>, HashSet<String>)> {
        if items.is_empty() {
            return Ok((items, HashSet::new()));
        }
        let registrations = self
            .manager
            .run(|repos| Box::pin(async move { repos.work().list_local_registrations().await }))
            .await?;
        let extractor = self.extractor.clone();
        let existing = tokio::task::spawn_blocking(move || {
            registrations
                .into_iter()
                .map(|registration| {
                    let path = std::path::PathBuf::from(&registration.path);
                    let kind = if path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                    {
                        CandidateKind::Shortcut
                    } else {
                        CandidateKind::Exe
                    };
                    let target = extractor.launch_target(&WorkCandidate::new(path, kind));
                    (registration, target)
                })
                .collect::<Vec<_>>()
        })
        .await?;
        let mut accepted = Vec::new();
        let mut review_paths = HashSet::new();
        for item in items {
            let source = item.observed_path.as_ref().unwrap_or(&item.candidate.path);
            let source_key = scan_path_key(source);
            let root_key = item
                .installation_root
                .as_deref()
                .or_else(|| item.candidate.path.parent())
                .map(scan_path_key);
            let collision = existing.iter().find(|(r, target)| {
                let same_path = source_key == scan_path_key(std::path::Path::new(&r.path));
                let same_root = target
                    .as_deref()
                    .and_then(std::path::Path::parent)
                    .map(scan_path_key)
                    .zip(root_key.as_ref())
                    .is_some_and(|(a, b)| &a == b);
                let same_recorded_root = root_key
                    .as_ref()
                    .is_some_and(|root| *root == scan_path_key(std::path::Path::new(&r.path)));
                let same_target = target
                    .as_ref()
                    .zip(item.launch_target.as_ref())
                    .is_some_and(|(a, b)| scan_path_key(a) == scan_path_key(b));
                same_path || same_root || same_recorded_root || same_target
            });
            if let Some((registration, existing_target)) = collision {
                let reason = if item.egs_id.is_some() && registration.egs_id != item.egs_id {
                    Some("existing_catalog_conflict")
                } else if item
                    .launch_target
                    .as_ref()
                    .zip(existing_target.as_ref())
                    .is_some_and(|(a, b)| scan_path_key(a) != scan_path_key(b))
                {
                    Some("existing_launch_preserved")
                } else {
                    None
                };
                let mut payload = EnrichResultPayload::new(
                    "existing".into(),
                    source.to_string_lossy().into_owned(),
                    Some(registration.title.clone()),
                    registration.egs_id,
                );
                payload.work_id = Some(registration.work_id.value.clone());
                payload.review_reason = reason.map(str::to_owned);
                payload.installation_root = Some(item.local_key());
                if reason.is_some() {
                    payload.catalog_candidates = vec![format!("今回の判定: {}", item.title)];
                    payload.launch_candidates =
                        vec![item.candidate.path.to_string_lossy().into_owned()];
                }
                let _ = self.pubsub.notify(PubSubEvent::ScanEnrichResult(payload));
                if reason.is_none() {
                    continue;
                }
                review_paths.insert(source.to_string_lossy().into_owned());
                review_paths.insert(item.candidate.path.to_string_lossy().into_owned());
            } else {
                accepted.push(item);
            }
        }
        Ok((accepted, review_paths))
    }

    pub(crate) async fn update_explored_cache(
        &self,
        explored_to_add: Vec<String>,
    ) -> anyhow::Result<()> {
        if explored_to_add.is_empty() {
            return Ok(());
        }
        let _ = self
            .manager
            .run(|repos| {
                Box::pin(async move {
                    use std::collections::HashSet;
                    let before = repos.explored_cache().get_all().await?;
                    let adding: HashSet<String> = explored_to_add
                        .into_iter()
                        .filter(|v| !before.contains(v))
                        .collect();
                    if !adding.is_empty() {
                        let _ = repos.explored_cache().add(adding).await?;
                    }
                    Ok::<(), anyhow::Error>(())
                })
            })
            .await;
        Ok(())
    }

    pub async fn backfill_thumbnail_sizes(&self) -> anyhow::Result<usize> {
        let work_thumbnail_use_case =
            WorkThumbnailUseCase::new(self.manager.clone(), self.resolver.clone());
        work_thumbnail_use_case.backfill_thumbnail_sizes().await
    }

    pub(crate) async fn prepare_link_tasks(
        &self,
        deduped: &[ResolvedWork],
    ) -> anyhow::Result<Vec<WorkLinkTask>> {
        if deduped.is_empty() {
            return Ok(Vec::new());
        }

        let mut uniq_egs: Vec<i32> = Vec::new();
        let mut seen_egs: HashSet<i32> = HashSet::new();
        for it in deduped.iter() {
            if let Some(id) = it.egs_id {
                if seen_egs.insert(id) {
                    uniq_egs.push(id);
                }
            }
        }

        let egs_to_work: HashMap<i32, StrId<domain::works::Work>> = self
            .manager
            .run(|_repos| {
                let _uniq_egs = uniq_egs.clone();
                Box::pin(async move {
                    // 旧 CE マップは廃止。EGS→Work は存在しない可能性があるため空
                    Ok::<HashMap<i32, StrId<domain::works::Work>>, anyhow::Error>(HashMap::new())
                })
            })
            .await?;

        if egs_to_work.is_empty() {
            return Ok(Vec::new());
        }

        let mut tasks: Vec<WorkLinkTask> = Vec::new();
        let mut seen_work: HashSet<String> = HashSet::new();
        for item in deduped.iter() {
            if let Some(wid) = item.egs_id.and_then(|id| egs_to_work.get(&id)) {
                if !seen_work.insert(wid.value.clone()) {
                    continue;
                }
                tasks.push(WorkLinkTask {
                    work_id: wid.clone(),
                    kind: item.candidate.kind.clone(),
                    src: item.candidate.path.clone(),
                });
            }
        }

        Ok(tasks)
    }
}

fn scan_path_key(path: &std::path::Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

#[cfg(test)]
#[path = "work_pipeline_review_test.rs"]
mod review_tests;
