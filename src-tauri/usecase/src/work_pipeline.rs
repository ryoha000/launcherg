use std::collections::{HashMap, HashSet};
use std::{marker::PhantomData, sync::Arc};

use crate::work_thumbnail::WorkThumbnailUseCase;
use domain::pubsub::{
    DedupResultPayload, EnrichResultPayload, PubSubEvent, PubSubService,
    ScanCandidateDiscoveredPayload, ScanExploreFinishedPayload, ScanProgressPayload,
};
use domain::repository::{
    explored_cache::ExploredCacheRepository as _,
    manager::RepositoryManager,
    works::{LocalWorkRegistration, WorkRepository as _},
    RepositoriesExt,
};
use domain::scan::{
    local_path_key, CandidateKind, DuplicateResolver, FileSystem, MetadataExtractor,
    RegistrationScope, ResolvedWork, WorkCandidate, WorkCandidateOrResolvedWork,
};
use domain::service::save_path_resolver::SavePathResolver;
use domain::service::work_registration::{
    ImageApply, ImageSource, ImageStrategy, RegisterWorkPath, UniqueWorkKey, WorkInsert,
    WorkRegistrationService,
};
use futures::StreamExt as _;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

pub struct WorkPipelineUseCase<M, R, P, FS, ME, DR, RS>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    P: PubSubService + Clone + 'static,
    FS: FileSystem,
    ME: MetadataExtractor,
    DR: DuplicateResolver,
    RS: WorkRegistrationService + Send + Sync + 'static,
{
    manager: Arc<M>,
    pubsub: P,
    fs: Arc<FS>,
    extractor: Arc<ME>,
    dedup: Arc<DR>,
    resolver: Arc<dyn SavePathResolver>,
    registrar: Arc<RS>,
    _marker: PhantomData<R>,
}

impl<M, R, P, FS, ME, DR, RS> WorkPipelineUseCase<M, R, P, FS, ME, DR, RS>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    P: PubSubService + Clone + 'static,
    FS: FileSystem,
    ME: MetadataExtractor + Send + Sync + 'static,
    DR: DuplicateResolver,
    RS: WorkRegistrationService + Send + Sync + 'static,
{
    pub fn new(
        manager: Arc<M>,
        pubsub: P,
        fs: Arc<FS>,
        extractor: Arc<ME>,
        dedup: Arc<DR>,
        resolver: Arc<dyn SavePathResolver>,
        registrar: Arc<RS>,
    ) -> Self {
        Self {
            manager,
            pubsub,
            fs,
            extractor,
            dedup,
            resolver,
            registrar,
            _marker: PhantomData,
        }
    }

    pub async fn start(
        &self,
        roots: Vec<std::path::PathBuf>,
        use_cache: bool,
    ) -> anyhow::Result<Vec<String>> {
        let rx = self.open_candidate_stream(roots, use_cache).await?;
        // フェーズ: メタ付与（並列・ストリーミング）
        let (resolved, explored, _processed_count) = self
            .enrich_candidates_parallel_stream(ReceiverStream::new(rx))
            .await;

        // フェーズ: 重複排除
        let recognized_len = resolved.len();
        let (deduped, _duplicates) = self.deduplicate_and_notify(resolved, recognized_len);
        let (deduped, review_paths) = self.protect_existing_registrations(deduped).await?;

        // フェーズ: 永続化
        self.report_registration("saving", 0, deduped.len());
        let added = self.persist(&deduped).await?;
        // .lnk は register_local が作品登録と同時に保存する。
        self.update_explored_cache(
            explored
                .into_iter()
                .filter(|p| !review_paths.contains(p))
                .collect(),
        )
        .await?;
        self.report_registration("registered", added.len(), deduped.len());
        Ok(added)
    }

    fn report_registration(&self, phase: &str, processed: usize, total: usize) {
        let _ = self
            .pubsub
            .notify(PubSubEvent::ScanProgress(ScanProgressPayload::new(
                phase.into(),
                processed as i32,
                total as i32,
                0,
                None,
            )));
    }

    pub(crate) async fn open_candidate_stream(
        &self,
        roots: Vec<std::path::PathBuf>,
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

        // 新しい候補がしばらく見つからなくても、フォルダーの探索状況を表示する。
        let reporter = pubsub.clone();
        let visited = std::sync::Mutex::new((0, None::<std::time::Instant>));
        let progress = Arc::new(move |path: &std::path::Path| {
            let mut state = visited.lock().unwrap();
            state.0 += 1;
            if state.1.is_some_and(|last| last.elapsed().as_millis() < 100) {
                return;
            }
            state.1 = Some(std::time::Instant::now());
            let _ = reporter.notify(PubSubEvent::ScanProgress(ScanProgressPayload::new(
                "explore".into(),
                state.0,
                0,
                0,
                Some(path.to_string_lossy().into_owned()),
            )));
        });
        let iter = self.fs.walk_dir(roots, exclude, Some(progress))?;

        let (tx, rx) = mpsc::channel::<WorkCandidate>(2048);
        // 探索結果の受信と送信の待機をランタイムのワーカーから切り離す。
        tokio::task::spawn_blocking(move || {
            let mut discovered_count: i32 = 0;
            for candidate in iter {
                let path = candidate.path.to_string_lossy().into_owned();
                if let Err(error) = tx.try_send(candidate) {
                    if tx.blocking_send(error.into_inner()).is_err() {
                        break;
                    }
                }
                discovered_count += 1;
                let _ = pubsub.notify(PubSubEvent::ScanCandidateDiscovered(
                    ScanCandidateDiscoveredPayload::new(discovered_count, path),
                ));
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
        let mut processed = 0;
        let mut results = Vec::new();
        let mut explored = Vec::new();
        // 並列度は CPUスレッド×4（最大512）で固定
        let default_parallel = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let parallel_count = (default_parallel * 4).max(1).min(512);
        let mut enriched = candidates
            .map(|c| {
                let extractor = extractor.clone();
                // CPUバウンド処理はblockingプールへ
                tokio::task::spawn_blocking(move || extractor.enrich(c))
            })
            .buffer_unordered(parallel_count);
        // 完了順に通知して必要な結果だけを保持する。未確定の候補は探索済みにしない。
        while let Some(result) = enriched.next().await {
            processed += 1;
            let Ok(Ok(item)) = result else { continue };
            let payload = match item {
                WorkCandidateOrResolvedWork::Candidate(c) => {
                    let path = c.path.to_string_lossy().into_owned();
                    explored.push(path.clone());
                    EnrichResultPayload::new("candidate".into(), path, None, None)
                }
                WorkCandidateOrResolvedWork::Resolved(r) => {
                    let path = r.candidate.path.to_string_lossy().into_owned();
                    let mut payload = EnrichResultPayload::new(
                        "resolved".into(),
                        path,
                        Some(r.title.clone()),
                        r.egs_id,
                    );
                    payload.installation_root = r
                        .installation_root
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned());
                    if r.egs_id.is_some() {
                        explored.push(payload.path.clone());
                        results.push(r);
                    }
                    payload
                }
                WorkCandidateOrResolvedWork::Recognized(r) => {
                    let mut payload = EnrichResultPayload::new(
                        "recognized".into(),
                        r.candidate.path.to_string_lossy().into_owned(),
                        Some(r.title),
                        None,
                    );
                    payload.review_reason = Some(r.reason);
                    payload.installation_root = Some(r.root.to_string_lossy().into_owned());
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
                    payload
                }
            };
            let _ = self.pubsub.notify(PubSubEvent::ScanEnrichResult(payload));
        }
        (results, explored, processed)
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

    pub(crate) async fn persist(&self, deduped: &[ResolvedWork]) -> anyhow::Result<Vec<String>> {
        anyhow::ensure!(
            deduped.iter().all(|item| item.egs_id.is_some()),
            "作品情報を特定できないゲームは追加できません"
        );
        if deduped.is_empty() {
            return Ok(Vec::new());
        }
        // ResolvedWork を WorkRegistrationRequest に変換
        let requests: Vec<domain::service::work_registration::LocalWorkRegistrationRequest> =
            deduped
                .iter()
                .map(|item| {
                    let item_file_path = item.candidate.path.to_string_lossy().to_string();
                    let path = match item.candidate.kind {
                        CandidateKind::Exe => Some(RegisterWorkPath::Exe {
                            exe_path: item_file_path,
                        }),
                        CandidateKind::Shortcut => Some(RegisterWorkPath::Lnk {
                            lnk_path: item_file_path,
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
        let mut added = Vec::new();
        for (item, result) in deduped.iter().zip(&results) {
            let assigned = result.resolved_keys.iter().find_map(|key| match key {
                UniqueWorkKey::ErogamescapeId(id) => Some(*id),
                _ => None,
            });
            let mut payload = EnrichResultPayload::new(
                if result.is_new_work {
                    added.push(item.title.clone());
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
                item.review_reason.clone()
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
        Ok(added)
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
        self.report_registration("checking", 0, 0);
        let registrations = self
            .manager
            .run(|repos| Box::pin(async move { repos.work().list_local_registrations().await }))
            .await?;
        let extractor = self.extractor.clone();
        let filter = RegistrationScope::from_works(&items);
        let reporter = self.pubsub.clone();
        let existing = tokio::task::spawn_blocking(move || {
            RegistrationIndex::build(
                registrations,
                extractor.as_ref(),
                &filter,
                |processed, total| {
                    let _ = reporter.notify(PubSubEvent::ScanProgress(ScanProgressPayload::new(
                        "checking".into(),
                        processed as i32,
                        total as i32,
                        0,
                        None,
                    )));
                },
            )
        })
        .await?;
        let mut accepted = Vec::with_capacity(items.len());
        let mut review_paths = HashSet::new();
        for item in items {
            let source = item.observed_path.as_ref().unwrap_or(&item.candidate.path);
            let root = item
                .installation_root
                .as_deref()
                .or_else(|| item.candidate.path.parent())
                .map(local_path_key);
            let target = item.launch_target.as_deref().map(local_path_key);
            if let Some((registration, existing_target)) =
                existing.first_match(&local_path_key(source), root.as_deref(), target.as_deref())
            {
                let reason = if item.egs_id.is_some() && registration.egs_id != item.egs_id {
                    Some("existing_catalog_conflict")
                } else if target
                    .as_deref()
                    .zip(existing_target)
                    .is_some_and(|(a, b)| a != b)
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
                    repos
                        .explored_cache()
                        .add(explored_to_add.into_iter().collect())
                        .await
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
}

/// 保存先・起動先を一度だけ正規化する。照合順は登録一覧の順序を維持する。
struct RegistrationIndex {
    entries: Vec<(LocalWorkRegistration, Option<Arc<str>>)>,
    paths: HashMap<String, usize>,
    roots: HashMap<String, usize>,
    targets: HashMap<Arc<str>, usize>,
}

impl RegistrationIndex {
    fn build(
        registrations: Vec<LocalWorkRegistration>,
        extractor: &impl MetadataExtractor,
        filter: &RegistrationScope,
        mut report: impl FnMut(usize, usize),
    ) -> Self {
        let mut index = Self {
            entries: Vec::with_capacity(registrations.len()),
            paths: HashMap::with_capacity(registrations.len()),
            roots: HashMap::new(),
            targets: HashMap::new(),
        };
        let mut candidates = Vec::with_capacity(registrations.len());
        for (position, registration) in registrations.iter().enumerate() {
            let path = std::path::PathBuf::from(&registration.path);
            index.paths.entry(local_path_key(&path)).or_insert(position);
            let kind = if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            {
                CandidateKind::Shortcut
            } else {
                CandidateKind::Exe
            };
            candidates.push(WorkCandidate::new(path, kind));
        }
        let mut targets = Vec::with_capacity(candidates.len());
        report(0, candidates.len());
        for chunk in candidates.chunks(128) {
            targets.extend(extractor.launch_targets(chunk, filter));
            report(targets.len(), candidates.len());
        }
        let mut targets = targets.into_iter();
        for (position, registration) in registrations.into_iter().enumerate() {
            let target = targets.next().flatten().map(|target| {
                if let Some(root) = target.parent() {
                    index.roots.entry(local_path_key(root)).or_insert(position);
                }
                let key: Arc<str> = local_path_key(&target).into();
                index.targets.entry(key.clone()).or_insert(position);
                key
            });
            index.entries.push((registration, target));
        }
        index
    }

    fn first_match(
        &self,
        source: &str,
        root: Option<&str>,
        target: Option<&str>,
    ) -> Option<(&LocalWorkRegistration, Option<&str>)> {
        let &position = [
            self.paths.get(source),
            root.and_then(|key| self.paths.get(key)),
            root.and_then(|key| self.roots.get(key)),
            target.and_then(|key| self.targets.get(key)),
        ]
        .into_iter()
        .flatten()
        .min()?;
        let (registration, existing_target) = &self.entries[position];
        Some((registration, existing_target.as_deref()))
    }
}

#[cfg(test)]
#[path = "work_pipeline_review_test.rs"]
mod review_tests;
