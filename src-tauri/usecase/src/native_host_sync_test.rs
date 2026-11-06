#[cfg(test)]
mod tests {
    #![allow(non_snake_case)]

    use std::sync::Arc;

    use domain::service::work_registration::{
        MockWorkRegistrationService, UniqueWorkKey, WorkRegistrationRequest, WorkRegistrationResult,
    };

    use crate::native_host_sync::{
        DlsiteSyncGameParam, DmmPackKey, DmmSyncGameParam, EgsInfo, NativeHostSyncUseCase,
    };
    use crate::repositorymock::{TestRepositories, TestRepositoryManager};

    fn create_usecase<
        R: domain::service::work_registration::WorkRegistrationService + Send + Sync + 'static,
    >(
        manager: Arc<TestRepositoryManager>,
        registrar: Arc<R>,
    ) -> NativeHostSyncUseCase<TestRepositoryManager, TestRepositories, R> {
        NativeHostSyncUseCase::new(manager, registrar)
    }

    #[tokio::test]
    async fn sync_dmm_games_旧拡張から親と子が届いても子作品だけ登録する() {
        struct Case {
            name: &'static str,
            parent_category: &'static str,
            expected_count: u32,
        }
        for case in [
            Case {
                name: "親キー一致",
                parent_category: "digital",
                expected_count: 1,
            },
            Case {
                name: "別カテゴリの作品は保持",
                parent_category: "mono",
                expected_count: 2,
            },
        ] {
            // Arrange
            let manager = Arc::new(TestRepositoryManager::new(TestRepositories::default()));
            let mut registrar = MockWorkRegistrationService::new();
            let expected_count = case.expected_count;
            registrar
                .expect_register()
                .times(1)
                .returning(move |requests| {
                    assert_eq!(requests.len(), expected_count as usize);
                    assert!(requests.iter().any(|r| r.insert.title == "収録作品"));
                    if expected_count == 1 {
                        assert!(requests[0].insert.parent_pack_dmm_key.is_some());
                    }
                    Box::pin(async move {
                        Ok(requests
                            .into_iter()
                            .map(|request| WorkRegistrationResult {
                                resolved_keys: request.keys,
                                work_id: domain::StrId::new(request.insert.title),
                                is_new_work: true,
                            })
                            .collect())
                    })
                });
            let parent = DmmSyncGameParam {
                store_id: "cveaa_0113pack".into(),
                category: "digital".into(),
                subcategory: "pcgame".into(),
                gamename: "セット本体".into(),
                egs: None,
                image_url: String::new(),
                parent_pack: None,
            };
            let child = DmmSyncGameParam {
                store_id: "cveaa_0041".into(),
                gamename: "収録作品".into(),
                parent_pack: Some(DmmPackKey {
                    store_id: parent.store_id.clone(),
                    category: case.parent_category.into(),
                    subcategory: parent.subcategory.clone(),
                }),
                ..parent.clone()
            };

            // Act
            let result = create_usecase(manager, Arc::new(registrar))
                .sync_dmm_games(vec![parent, child.clone(), child])
                .await
                .unwrap();

            // Assert
            assert_eq!(result.success_count, case.expected_count, "{}", case.name);
            assert_eq!(result.new_count, case.expected_count, "{}", case.name);
        }
    }

    #[tokio::test]
    async fn sync_dmm_games_親パックキーを保持したまま一回で登録できる() {
        let repos = TestRepositories::default();
        let manager = Arc::new(TestRepositoryManager::new(repos));

        let mut mock_registrar = MockWorkRegistrationService::new();
        mock_registrar.expect_register().times(1).returning(
            |requests: Vec<WorkRegistrationRequest>| {
                assert_eq!(requests.len(), 1);
                let resolved_keys = requests[0].keys.clone();
                let parent_pack = requests[0].insert.parent_pack_dmm_key.clone();
                assert!(matches!(resolved_keys[0], UniqueWorkKey::Dmm { .. }));
                assert_eq!(
                    parent_pack,
                    Some(domain::work_parent_pack::ParentPackKey {
                        store_id: "pack-store".into(),
                        category: "package".into(),
                        subcategory: "bundle".into(),
                    })
                );
                Box::pin(async move {
                    Ok(vec![WorkRegistrationResult {
                        resolved_keys,
                        work_id: domain::StrId::new("work-1".into()),
                        is_new_work: true,
                    }])
                })
            },
        );

        let usecase = create_usecase(manager, Arc::new(mock_registrar));
        let result = usecase
            .sync_dmm_games(vec![DmmSyncGameParam {
                store_id: "sid".into(),
                category: "game".into(),
                subcategory: "pc".into(),
                gamename: "Game".into(),
                egs: Some(EgsInfo {
                    erogamescape_id: 1,
                    gamename: "Game".into(),
                    gamename_ruby: "Game".into(),
                    brandname: "Brand".into(),
                    brandname_ruby: "Brand".into(),
                    sellday: "2024-01-01".into(),
                    is_nukige: false,
                }),
                image_url: String::new(),
                parent_pack: Some(DmmPackKey {
                    store_id: "pack-store".into(),
                    category: "package".into(),
                    subcategory: "bundle".into(),
                }),
            }])
            .await
            .unwrap();

        assert_eq!(result.success_count, 1);
        assert_eq!(result.new_count, 1);
    }

    #[tokio::test]
    async fn sync_dlsite_games_一回で登録できる() {
        let repos = TestRepositories::default();
        let manager = Arc::new(TestRepositoryManager::new(repos));

        let mut mock_registrar = MockWorkRegistrationService::new();
        mock_registrar.expect_register().times(1).returning(
            |requests: Vec<WorkRegistrationRequest>| {
                assert_eq!(requests.len(), 1);
                let resolved_keys = requests[0].keys.clone();
                assert!(matches!(resolved_keys[0], UniqueWorkKey::Dlsite { .. }));
                assert_eq!(requests[0].insert.parent_pack_dmm_key, None);
                Box::pin(async move {
                    Ok(vec![WorkRegistrationResult {
                        resolved_keys,
                        work_id: domain::StrId::new("work-1".into()),
                        is_new_work: true,
                    }])
                })
            },
        );

        let usecase = create_usecase(manager, Arc::new(mock_registrar));
        let result = usecase
            .sync_dlsite_games(vec![DlsiteSyncGameParam {
                store_id: "rj".into(),
                category: "game".into(),
                gamename: "Dlsite Game".into(),
                egs: None,
                image_url: String::new(),
            }])
            .await
            .unwrap();

        assert_eq!(result.success_count, 1);
        assert_eq!(result.new_count, 1);
    }

    #[tokio::test]
    async fn sync_dmm_games_既存作品の再同期はnew_countが0になる() {
        let repos = TestRepositories::default();
        let manager = Arc::new(TestRepositoryManager::new(repos));

        let mut mock_registrar = MockWorkRegistrationService::new();
        mock_registrar.expect_register().times(1).returning(
            |requests: Vec<WorkRegistrationRequest>| {
                assert_eq!(requests.len(), 1);
                let resolved_keys = requests[0].keys.clone();
                Box::pin(async move {
                    Ok(vec![WorkRegistrationResult {
                        resolved_keys,
                        work_id: domain::StrId::new("work-existing".into()),
                        is_new_work: false,
                    }])
                })
            },
        );

        let usecase = create_usecase(manager, Arc::new(mock_registrar));
        let result = usecase
            .sync_dmm_games(vec![DmmSyncGameParam {
                store_id: "sid".into(),
                category: "game".into(),
                subcategory: "pc".into(),
                gamename: "Game".into(),
                egs: None,
                image_url: String::new(),
                parent_pack: None,
            }])
            .await
            .unwrap();

        assert_eq!(result.success_count, 1);
        assert_eq!(result.new_count, 0);
    }

    #[tokio::test]
    async fn sync_dlsite_games_重複入力を含んでもnew_countは過大計上しない() {
        let repos = TestRepositories::default();
        let manager = Arc::new(TestRepositoryManager::new(repos));

        let mut mock_registrar = MockWorkRegistrationService::new();
        mock_registrar.expect_register().times(1).returning(
            |requests: Vec<WorkRegistrationRequest>| {
                assert_eq!(requests.len(), 1);
                let resolved_keys = requests[0].keys.clone();
                Box::pin(async move {
                    Ok(vec![WorkRegistrationResult {
                        resolved_keys,
                        work_id: domain::StrId::new("work-1".into()),
                        is_new_work: true,
                    }])
                })
            },
        );

        let usecase = create_usecase(manager, Arc::new(mock_registrar));
        let result = usecase
            .sync_dlsite_games(vec![
                DlsiteSyncGameParam {
                    store_id: "rj".into(),
                    category: "game".into(),
                    gamename: "Dlsite Game".into(),
                    egs: None,
                    image_url: String::new(),
                },
                DlsiteSyncGameParam {
                    store_id: "rj".into(),
                    category: "game".into(),
                    gamename: "Dlsite Game".into(),
                    egs: None,
                    image_url: String::new(),
                },
            ])
            .await
            .unwrap();

        assert_eq!(result.success_count, 1);
        assert_eq!(result.new_count, 1);
    }
}
