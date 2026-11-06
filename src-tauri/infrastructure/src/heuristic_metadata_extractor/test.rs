use super::*;
use domain::{
    all_game_cache::AllGameCacheOne,
    game_matcher::Matcher,
    scan::{LaunchMetadata, MockLaunchMetadataReader},
};

#[test]
fn manual_import_未知のゲームも選択した起動先で追加しシステムと補助ツールは拒否する() {
    for (target, allowed) in [
        (r"C:\games\未知のゲーム\Main.exe", true),
        (r"C:\games\未知のゲーム\UnityCrashHandler64.exe", false),
        (r"C:\Windows\System32\cmd.exe", false),
    ] {
        let target = std::path::PathBuf::from(target);
        let mut reader = MockLaunchMetadataReader::new();
        let metadata = LaunchMetadata {
            target: target.clone(),
            product_name: String::new(),
            file_description: String::new(),
            has_arguments: false,
            arguments: String::new(),
            installed_product_name: None,
            installation: None,
        };
        reader
            .expect_read()
            .returning(move |_| Ok(Some(metadata.clone())));
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(vec![])),
            Arc::new(reader),
        );
        let result =
            extractor.manual_import(WorkCandidate::new(target.clone(), CandidateKind::Exe));
        assert_eq!(result.is_ok(), allowed);
        if allowed {
            let work = result.unwrap();
            assert_eq!(work.egs_id, None);
            assert_eq!(work.title, "未知のゲーム");
            assert_eq!(work.candidate.path, target);
        }
    }
}

#[test]
fn enrich_複数の独立した根拠で一意に確定できる場合だけ登録する() {
    struct Case {
        label: &'static str,
        path: &'static str,
        target: &'static str,
        product: &'static str,
        description: &'static str,
        expected: Option<i32>,
    }
    let cases = [
        Case {
            label: "実体名と配置先",
            path: r"C:\games\星空の物語\星空の物語.exe",
            target: r"C:\games\星空の物語\星空の物語.exe",
            product: "",
            description: "",
            expected: Some(1),
        },
        Case {
            label: "リンク名と実際の配置先",
            path: r"C:\StartMenu\メーカー\星空の物語の起動.lnk",
            target: r"C:\games\星空の物語\BGI.exe",
            product: "",
            description: "",
            expected: Some(1),
        },
        Case {
            label: "汎用リンク名でも製品と配置先を使う",
            path: r"C:\StartMenu\起動.lnk",
            target: r"C:\games\星空の物語\Game.exe",
            product: "星空の物語",
            description: "Game engine",
            expected: Some(1),
        },
        Case {
            label: "実体名と製品情報",
            path: r"C:\games\unknown\星空の物語.exe",
            target: r"C:\games\unknown\星空の物語.exe",
            product: "星空の物語",
            description: "",
            expected: Some(1),
        },
        Case {
            label: "祖父母フォルダで補完",
            path: r"C:\StartMenu\星空の物語.lnk",
            target: r"C:\games\星空の物語\launch\Game.exe",
            product: "",
            description: "",
            expected: Some(1),
        },
        Case {
            label: "親フォルダだけでは採用しない",
            path: r"C:\games\image\工具.exe",
            target: r"C:\games\image\工具.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "名前だけでは採用しない",
            path: r"C:\StartMenu\星空の物語.lnk",
            target: r"C:\tools\unknown.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "メーカー名は根拠にしない",
            path: r"C:\StartMenu\image\unknown.lnk",
            target: r"C:\games\other\unknown.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "製品名と説明は一票",
            path: r"C:\games\unknown\Game.exe",
            target: r"C:\games\unknown\Game.exe",
            product: "星空の物語",
            description: "星空の物語",
            expected: None,
        },
        Case {
            label: "祖父母と親は一票",
            path: r"C:\星空の物語\星空の物語\Game.exe",
            target: r"C:\星空の物語\星空の物語\Game.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "名前と実体の矛盾は保留",
            path: r"C:\StartMenu\星空の物語.lnk",
            target: r"C:\games\星空の物語2\星空の物語2.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "製品情報の矛盾は保留",
            path: r"C:\games\星空の物語\星空の物語.exe",
            target: r"C:\games\星空の物語\星空の物語.exe",
            product: "星空の物語2",
            description: "",
            expected: None,
        },
        Case {
            label: "近いだけのタイトルは保留",
            path: r"C:\games\星空の物語改\星空の物語改.exe",
            target: r"C:\games\星空の物語改\星空の物語改.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "続編を本編にしない",
            path: r"C:\games\星空の物語3\星空の物語3.exe",
            target: r"C:\games\星空の物語3\星空の物語3.exe",
            product: "",
            description: "",
            expected: None,
        },
        Case {
            label: "補助ツールを採用しない",
            path: r"C:\StartMenu\星空の物語.lnk",
            target: r"C:\games\星空の物語\SupportTools.exe",
            product: "星空の物語",
            description: "",
            expected: None,
        },
        Case {
            label: "同名作品は保留",
            path: r"C:\games\同名作品\同名作品.exe",
            target: r"C:\games\同名作品\同名作品.exe",
            product: "同名作品",
            description: "",
            expected: None,
        },
        Case {
            label: "副題を別根拠で絞る",
            path: r"C:\StartMenu\月夜の物語.lnk",
            target: r"C:\games\月夜の物語 ～第一章～\Game.exe",
            product: "",
            description: "",
            expected: Some(5),
        },
        Case {
            label: "副題が未確定なら保留",
            path: r"C:\StartMenu\月夜の物語.lnk",
            target: r"C:\games\月夜の物語\Game.exe",
            product: "",
            description: "",
            expected: None,
        },
    ];
    for case in cases {
        // Arrange
        let catalog = [
            (1, "星空の物語"),
            (2, "星空の物語2"),
            (3, "image"),
            (4, "同名作品"),
            (7, "同名作品"),
            (5, "月夜の物語 ～第一章～"),
            (6, "月夜の物語 ～第二章～"),
        ]
        .into_iter()
        .map(|(id, name)| AllGameCacheOne::new(id, name.into()))
        .collect();
        let mut reader = MockLaunchMetadataReader::new();
        let metadata = LaunchMetadata {
            arguments: String::new(),
            installed_product_name: None,
            installation: None,
            target: case.target.into(),
            product_name: case.product.into(),
            file_description: case.description.into(),
            has_arguments: false,
        };
        reader
            .expect_read()
            .times(1)
            .returning(move |_| Ok(Some(metadata.clone())));
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(catalog)),
            Arc::new(reader),
        );
        let kind = if case.path.ends_with("lnk") {
            CandidateKind::Shortcut
        } else {
            CandidateKind::Exe
        };
        let candidate = WorkCandidate::new(case.path.into(), kind);
        // Act
        let result = extractor.enrich(candidate.clone()).unwrap();
        // Assert
        let actual = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => {
                assert_eq!(work.candidate, candidate);
                work.egs_id
            }
            WorkCandidateOrResolvedWork::Recognized(_) => panic!("unexpected installation"),
            WorkCandidateOrResolvedWork::Candidate(work) => {
                assert_eq!(work, candidate);
                None
            }
        };
        assert_eq!(actual, case.expected, "{}", case.label);
    }
}

#[test]
fn enrich_情報取得の失敗や未解決を自動登録しない() {
    for error in [false, true] {
        let mut reader = MockLaunchMetadataReader::new();
        reader.expect_read().times(1).returning(move |_| {
            if error {
                Err(anyhow::anyhow!("unreadable"))
            } else {
                Ok(None)
            }
        });
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(vec![])),
            Arc::new(reader),
        );
        let result = extractor
            .enrich(WorkCandidate::new(
                r"C:\missing.lnk".into(),
                CandidateKind::Shortcut,
            ))
            .unwrap();
        assert!(matches!(result, WorkCandidateOrResolvedWork::Candidate(_)));
    }
}

#[test]
fn enrich_引数付きリンクは実体側の根拠が揃うときだけ登録する() {
    struct Case {
        product: &'static str,
        expected: bool,
    }
    for case in [
        Case {
            product: "",
            expected: false,
        },
        Case {
            product: "星空の物語 Launcher",
            expected: true,
        },
    ] {
        let mut reader = MockLaunchMetadataReader::new();
        reader.expect_read().returning(move |_| {
            Ok(Some(LaunchMetadata {
                arguments: String::new(),
                installed_product_name: None,
                installation: None,
                target: r"C:\games\星空の物語\BootStrap.exe".into(),
                product_name: case.product.into(),
                file_description: "".into(),
                has_arguments: true,
            }))
        });
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(vec![AllGameCacheOne::new(
                1,
                "星空の物語".into(),
            )])),
            Arc::new(reader),
        );
        let result = extractor
            .enrich(WorkCandidate::new(
                r"C:\StartMenu\星空の物語.lnk".into(),
                CandidateKind::Shortcut,
            ))
            .unwrap();
        assert_eq!(
            matches!(result, WorkCandidateOrResolvedWork::Resolved(_)),
            case.expected
        );
    }
}

#[test]
fn enrich_省略名だけの一致やメーカー階層で誤認しない() {
    struct Case {
        path: &'static str,
        target: &'static str,
        product: &'static str,
        expected: Option<i32>,
    }
    let cases = [
        Case {
            path: r"C:\games\beast\beast.exe",
            target: r"C:\games\beast\beast.exe",
            product: "beast for Windows",
            expected: None,
        },
        Case {
            path: r"C:\games\Liar\星空の物語\星空の物語.exe",
            target: r"C:\games\Liar\星空の物語\星空の物語.exe",
            product: "",
            expected: Some(1),
        },
        Case {
            path: r"C:\games\星空の物語\エンジン設定.lnk",
            target: r"C:\games\星空の物語\Game.exe",
            product: "星空の物語",
            expected: None,
        },
    ];
    for case in cases {
        let mut reader = MockLaunchMetadataReader::new();
        let data = LaunchMetadata {
            arguments: String::new(),
            installed_product_name: None,
            installation: None,
            target: case.target.into(),
            product_name: case.product.into(),
            file_description: "".into(),
            has_arguments: false,
        };
        reader
            .expect_read()
            .returning(move |_| Ok(Some(data.clone())));
        let catalog = [
            (1, "星空の物語"),
            (2, "BEAST ～異世界の物語～"),
            (3, "LiAR -Another Story-"),
        ]
        .into_iter()
        .map(|(id, name)| AllGameCacheOne::new(id, name.into()))
        .collect();
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(catalog)),
            Arc::new(reader),
        );
        let kind = if case.path.ends_with(".lnk") {
            CandidateKind::Shortcut
        } else {
            CandidateKind::Exe
        };
        let (result, _) = extractor.diagnose(WorkCandidate::new(case.path.into(), kind));
        let actual = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => work.egs_id,
            _ => None,
        };
        assert_eq!(actual, case.expected, "{}", case.path);
    }
}

#[test]
fn enrich_未収録の続編や追加版らしい名前を古い製品情報で上書きしない() {
    for suffix in ["2", "GB", "+", "完全版"] {
        let mut reader = MockLaunchMetadataReader::new();
        let target = format!(r"C:\games\星空の物語\星空の物語{suffix}.exe");
        reader.expect_read().returning(move |_| {
            Ok(Some(LaunchMetadata {
                arguments: String::new(),
                installed_product_name: None,
                installation: None,
                target: target.clone().into(),
                product_name: "星空の物語".into(),
                file_description: "".into(),
                has_arguments: false,
            }))
        });
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(vec![AllGameCacheOne::new(
                1,
                "星空の物語".into(),
            )])),
            Arc::new(reader),
        );
        let result = extractor
            .enrich(WorkCandidate::new(
                r"C:\StartMenu\星空の物語.lnk".into(),
                CandidateKind::Shortcut,
            ))
            .unwrap();
        assert!(
            matches!(result, WorkCandidateOrResolvedWork::Candidate(_)),
            "{suffix}"
        );
    }
}
