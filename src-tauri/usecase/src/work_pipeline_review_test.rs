use super::*;
use crate::repositorymock::{TestRepositories, TestRepositoryManager};
use domain::{
    repository::works::LocalWorkRegistration,
    scan::{MockDuplicateResolver, MockFileSystem, MockMetadataExtractor, RecognizedWork},
    service::{
        save_path_resolver::DirsSavePathResolver, work_linker::MockWorkLinker,
        work_registration::MockWorkRegistrationService,
    },
};
use std::{path::PathBuf, sync::Mutex};

#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<PubSubEvent>>>);
impl PubSubService for Events {
    fn notify(&self, event: PubSubEvent) -> anyhow::Result<()> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

#[tokio::test]
async fn protect_existing_registrations_同じ保存先の別作品と既存起動先の上書きを防ぐ() {
    struct Case {
        incoming_id: i32,
        root: &'static str,
        source: &'static str,
        accepted: usize,
        reason: Option<&'static str>,
    }
    for case in [
        Case {
            incoming_id: 1,
            root: r"C:\game\A",
            source: r"C:\scan\same.lnk",
            accepted: 0,
            reason: None,
        },
        Case {
            incoming_id: 2,
            root: r"C:\game\A",
            source: r"C:\scan\other.lnk",
            accepted: 0,
            reason: Some("existing_catalog_conflict"),
        },
        Case {
            incoming_id: 1,
            root: r"D:\game\A",
            source: r"D:\game\A\Main.exe",
            accepted: 1,
            reason: None,
        },
        Case {
            incoming_id: 2,
            root: r"D:\game\B",
            source: r"C:\links\stored.lnk",
            accepted: 0,
            reason: Some("existing_catalog_conflict"),
        },
        Case {
            incoming_id: 2,
            root: r"D:\game\B",
            source: r"D:\game\B\Main.exe",
            accepted: 1,
            reason: None,
        },
    ] {
        let repos = TestRepositories::default();
        repos
            .work
            .lock()
            .await
            .expect_list_local_registrations()
            .times(1)
            .returning(|| {
                Box::pin(async {
                    Ok(vec![LocalWorkRegistration {
                        work_id: StrId::new("existing".into()),
                        title: "保持するタイトル".into(),
                        egs_id: Some(1),
                        path: r"C:\links\stored.lnk".into(),
                    }])
                })
            });
        let mut extractor = MockMetadataExtractor::new();
        extractor
            .expect_launch_target()
            .times(1)
            .returning(|_| Some(r"C:\game\A\Main.exe".into()));
        let events = Events::default();
        let uc = WorkPipelineUseCase::new(
            Arc::new(TestRepositoryManager::new(repos)),
            events.clone(),
            Arc::new(MockFileSystem::new()),
            Arc::new(extractor),
            Arc::new(MockDuplicateResolver::new()),
            Arc::new(DirsSavePathResolver::default()),
            Arc::new(MockWorkLinker::new()),
            Arc::new(MockWorkRegistrationService::new()),
        );
        let root = PathBuf::from(case.root);
        let mut item = ResolvedWork::new(
            WorkCandidate::new(root.join("Main.exe"), CandidateKind::Exe),
            "新しい判定名".into(),
            case.incoming_id,
            1.0,
        );
        item.observed_path = Some(case.source.into());
        item.launch_target = Some(root.join("Main.exe"));
        item.installation_root = Some(root);
        let (accepted, retry) = uc.protect_existing_registrations(vec![item]).await.unwrap();
        assert_eq!(accepted.len(), case.accepted, "{}", case.root);
        let actual_reason = events.0.lock().unwrap().iter().find_map(|e| match e {
            PubSubEvent::ScanEnrichResult(payload) => payload.review_reason.clone(),
            _ => None,
        });
        assert_eq!(actual_reason.as_deref(), case.reason);
        assert_eq!(!retry.is_empty(), case.reason.is_some());
    }
}

#[tokio::test]
async fn enrich_本体認識済みの確認待ちを通知して探索済みキャッシュに入れない() {
    for candidates in [
        vec![],
        vec![(1, "同名のゲーム".into()), (2, "同名のゲーム".into())],
    ] {
        let repos = TestRepositories::default();
        let mut extractor = MockMetadataExtractor::new();
        let expected_count = candidates.len();
        extractor
            .expect_enrich()
            .times(1)
            .returning(move |candidate| {
                Ok(WorkCandidateOrResolvedWork::Recognized(RecognizedWork {
                    candidate,
                    title: "同名のゲーム".into(),
                    root: r"C:\game\Same".into(),
                    catalog_score: 1.0,
                    catalog_candidates: candidates.clone(),
                    launch_candidates: vec![r"C:\game\Same\Main.exe".into()],
                    launch_candidate: Some(WorkCandidate::new(
                        r"C:\game\Same\Main.exe".into(),
                        CandidateKind::Exe,
                    )),
                    reason: "ambiguous_title".into(),
                }))
            });
        let events = Events::default();
        let uc = WorkPipelineUseCase::new(
            Arc::new(TestRepositoryManager::new(repos)),
            events.clone(),
            Arc::new(MockFileSystem::new()),
            Arc::new(extractor),
            Arc::new(MockDuplicateResolver::new()),
            Arc::new(DirsSavePathResolver::default()),
            Arc::new(MockWorkLinker::new()),
            Arc::new(MockWorkRegistrationService::new()),
        );
        let (resolved, explored, count) = uc
            .enrich_candidates_parallel_stream(futures::stream::iter(vec![WorkCandidate::new(
                r"C:\game\Same\Main.exe".into(),
                CandidateKind::Exe,
            )]))
            .await;
        assert!(resolved.is_empty());
        assert!(explored.is_empty());
        assert_eq!(count, 1);
        assert!(events.0.lock().unwrap().iter().any(|e| matches!(e, PubSubEvent::ScanEnrichResult(p) if p.status == "recognized" && p.egs_id.is_none() && p.catalog_candidates.len() == expected_count && p.launch_candidates.len() == 1)));
    }
}

#[tokio::test]
async fn persist_作品情報がない候補は登録処理に渡さない() {
    let mut registrar = MockWorkRegistrationService::new();
    registrar.expect_register_local().times(0);
    let uc = WorkPipelineUseCase::new(
        Arc::new(TestRepositoryManager::new(TestRepositories::default())),
        Events::default(),
        Arc::new(MockFileSystem::new()),
        Arc::new(MockMetadataExtractor::new()),
        Arc::new(MockDuplicateResolver::new()),
        Arc::new(DirsSavePathResolver::default()),
        Arc::new(MockWorkLinker::new()),
        Arc::new(registrar),
    );
    let mut work = ResolvedWork::new(
        WorkCandidate::new(r"C:\game\unknown.exe".into(), CandidateKind::Exe),
        "未確定".into(),
        1,
        1.0,
    );
    work.egs_id = None;
    assert!(uc.persist(&[work]).await.is_err());
}
