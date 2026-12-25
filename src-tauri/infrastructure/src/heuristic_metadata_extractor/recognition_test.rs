use super::*;
use domain::{
    all_game_cache::AllGameCacheOne,
    game_matcher::Matcher,
    scan::{GameInstallation, LaunchMetadata, MockLaunchMetadataReader},
};

#[test]
fn diagnose_iniの作品名をフォルダ名と同じ基準で照合する() {
    let catalog = [(1, "モザイクの天使"), (2, "星空の物語 ～第一章～")];
    for (folder, configured, expected, reason) in [
        (
            "任意のフォルダ",
            "モザイクの天使",
            Some((1, 1.0)),
            "recognized",
        ),
        (
            "任意のフォルダ",
            "星空の物語",
            Some((2, 0.95)),
            "recognized",
        ),
        ("星空の物語", "", Some((2, 0.95)), "recognized"),
        (
            "モザイクの天使",
            "星空の物語 ～第一章～",
            None,
            "conflicting_evidence",
        ),
        (
            "任意のフォルダ",
            "モザイクの天使2",
            None,
            "no_full_title_evidence",
        ),
    ] {
        let root = std::path::Path::new(r"C:\games").join(folder);
        let target = root.join("Start.exe");
        let metadata = LaunchMetadata {
            target: target.clone(),
            product_name: "SiglusStart".into(),
            file_description: String::new(),
            has_arguments: false,
            arguments: String::new(),
            installed_product_name: None,
            installation: Some(GameInstallation {
                root,
                evidence: "Siglus".into(),
                launch_candidates: vec![target.clone()],
                config_titles: if configured.is_empty() {
                    vec![]
                } else {
                    vec![configured.into()]
                },
            }),
        };
        let mut reader = MockLaunchMetadataReader::new();
        reader
            .expect_read()
            .returning(move |_| Ok(Some(metadata.clone())));
        let matcher = Matcher::with_default_config(
            catalog
                .iter()
                .map(|(id, title)| AllGameCacheOne::new(*id, (*title).into()))
                .collect(),
        );
        let extractor =
            HeuristicMetadataExtractor::with_metadata_reader(Arc::new(matcher), Arc::new(reader));
        let (result, diagnostic) =
            extractor.diagnose(WorkCandidate::new(target, CandidateKind::Exe));
        let actual = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => {
                work.egs_id.map(|id| (id, work.distance))
            }
            _ => None,
        };
        assert_eq!(
            (actual, diagnostic.reason),
            (expected, reason),
            "{folder} / {configured}"
        );
    }
}

#[test]
fn diagnose_パッチ済みフォルダとスタートアップの説明から作品を特定する() {
    let target = std::path::PathBuf::from(
        r"C:\games\喫茶ステラと死神の蝶 DL版データ(修正パッチ1.31適用済み)\startup.exe",
    );
    let mut reader = MockLaunchMetadataReader::new();
    let metadata = LaunchMetadata {
        target: target.clone(),
        product_name: "喫茶ステラと死神の蝶".into(),
        file_description: "喫茶ステラと死神の蝶 スタートアップ".into(),
        arguments: String::new(),
        has_arguments: false,
        installed_product_name: None,
        installation: None,
    };
    reader
        .expect_read()
        .returning(move |_| Ok(Some(metadata.clone())));
    let extractor = HeuristicMetadataExtractor::with_metadata_reader(
        Arc::new(Matcher::with_default_config(vec![AllGameCacheOne::new(
            28526,
            "喫茶ステラと死神の蝶".into(),
        )])),
        Arc::new(reader),
    );
    let (result, _) = extractor.diagnose(WorkCandidate::new(target.clone(), CandidateKind::Exe));
    match result {
        WorkCandidateOrResolvedWork::Resolved(work) => {
            assert_eq!(work.egs_id, Some(28526));
            assert_eq!(work.candidate.path, target);
        }
        _ => panic!("作品名と起動先が特定されていません"),
    }
}

#[test]
fn diagnose_曖昧な候補と起動先が未確定の結果を保持する() {
    for (link, folder, product, names, expected, multiple) in [
        (
            "同名の作品",
            "同名の作品",
            "",
            [(2, "同名の作品"), (1, "同名の作品")],
            1,
            false,
        ),
        (
            "古い作品名",
            "新しい作品名",
            "新しい作品名",
            [(1, "古い作品名"), (2, "新しい作品名")],
            2,
            false,
        ),
        (
            "同名の作品",
            "同名の作品",
            "",
            [(2, "同名の作品"), (1, "同名の作品")],
            1,
            true,
        ),
    ] {
        for reverse in [false, true] {
            let root = std::path::PathBuf::from(r"C:\games").join(folder);
            let target = root.join("Main.exe");
            let metadata = LaunchMetadata {
                target: target.clone(),
                product_name: product.into(),
                file_description: String::new(),
                has_arguments: false,
                arguments: String::new(),
                installed_product_name: None,
                installation: Some(GameInstallation {
                    root,
                    evidence: "fixture".into(),
                    config_titles: Vec::new(),
                    launch_candidates: if multiple {
                        vec![target.clone(), target.with_file_name("Other.exe")]
                    } else {
                        vec![target]
                    },
                }),
            };
            let mut reader = MockLaunchMetadataReader::new();
            reader
                .expect_read()
                .returning(move |_| Ok(Some(metadata.clone())));
            let mut catalog: Vec<_> = names
                .iter()
                .map(|(id, name)| AllGameCacheOne::new(*id, (*name).into()))
                .collect();
            if reverse {
                catalog.reverse();
            }
            let extractor = HeuristicMetadataExtractor::with_metadata_reader(
                Arc::new(Matcher::with_default_config(catalog)),
                Arc::new(reader),
            );
            let candidate = if multiple {
                WorkCandidate::new(
                    std::path::PathBuf::from(r"C:\games")
                        .join(folder)
                        .join("Main.exe"),
                    CandidateKind::Exe,
                )
            } else {
                WorkCandidate::new(
                    std::path::PathBuf::from(r"C:\links").join(format!("{link}.lnk")),
                    CandidateKind::Shortcut,
                )
            };
            let (result, _) = extractor.diagnose(candidate.clone());
            assert_eq!(extractor.enrich(candidate).unwrap(), result);
            match result {
                WorkCandidateOrResolvedWork::Resolved(work) => {
                    assert_eq!(work.egs_id, Some(expected));
                    assert!(!multiple);
                }
                WorkCandidateOrResolvedWork::Recognized(work) => {
                    assert_eq!(
                        work.catalog_candidates.first().map(|(id, _)| *id),
                        Some(expected)
                    );
                    assert_eq!(work.launch_candidate.is_none(), multiple);
                }
                _ => panic!("本体を認識できていません"),
            }
        }
    }
}

#[test]
fn diagnose_汎用名と媒体注記で別作品を登録せずインストール記録を照合する() {
    for (link, exe, product, installed, data, expected) in [
        ("unknown", "Start.exe", "", None, true, None),
        ("unknown", "Steam.exe", "Steam", None, false, None),
        (
            "星空の物語",
            "hoshimono.exe",
            "",
            Some("星空の物語"),
            false,
            Some(1),
        ),
        (
            "星空の物語",
            "hoshimono.exe",
            "",
            Some("星空の物語2"),
            false,
            None,
        ),
    ] {
        let root = std::path::PathBuf::from(r"C:\games\unknown");
        let target = root.join(exe);
        let metadata = LaunchMetadata {
            target: target.clone(),
            product_name: product.into(),
            file_description: String::new(),
            has_arguments: false,
            arguments: String::new(),
            installed_product_name: installed.map(str::to_owned),
            installation: data.then(|| GameInstallation {
                root,
                evidence: "verified data".into(),
                config_titles: Vec::new(),
                launch_candidates: vec![target],
            }),
        };
        let mut reader = MockLaunchMetadataReader::new();
        reader
            .expect_read()
            .returning(move |_| Ok(Some(metadata.clone())));
        let catalog = [
            (1, "星空の物語"),
            (2, "星空の物語2"),
            (3, "START"),
            (4, "別のゲーム(Steam)"),
        ]
        .into_iter()
        .map(|(id, title)| AllGameCacheOne::new(id, title.into()))
        .collect();
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(catalog)),
            Arc::new(reader),
        );
        let (result, _) = extractor.diagnose(WorkCandidate::new(
            std::path::PathBuf::from(r"C:\StartMenu").join(format!("{link}.lnk")),
            CandidateKind::Shortcut,
        ));
        let actual = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => work.egs_id,
            _ => None,
        };
        assert_eq!(actual, expected, "{exe} {installed:?}");
    }
}

#[test]
fn diagnose_本体自身の引数と正式な起動メニューを保全して任意の起動指定を保留する() {
    for (exe, args, product, expected) in [
        ("game.exe", "game.exe", "", true),
        ("game.exe", "--open other.exe", "", false),
        ("BootStrap.exe", "/FROM=startmenu", "星空の物語", true),
    ] {
        let root = std::path::PathBuf::from(r"C:\games\unknown");
        let target = root.join(exe);
        let metadata = LaunchMetadata {
            target: target.clone(),
            product_name: product.into(),
            file_description: String::new(),
            has_arguments: true,
            arguments: args.into(),
            installed_product_name: None,
            installation: Some(GameInstallation {
                root: root.clone(),
                evidence: "verified data".into(),
                config_titles: Vec::new(),
                launch_candidates: vec![if exe == "BootStrap.exe" {
                    root.join("Main.exe")
                } else {
                    target
                }],
            }),
        };
        let mut reader = MockLaunchMetadataReader::new();
        reader
            .expect_read()
            .times(2)
            .returning(move |_| Ok(Some(metadata.clone())));
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(vec![AllGameCacheOne::new(
                1,
                "星空の物語".into(),
            )])),
            Arc::new(reader),
        );
        let candidate = WorkCandidate::new(
            r"C:\StartMenu\星空の物語.lnk".into(),
            CandidateKind::Shortcut,
        );
        let (result, diagnostic) = extractor.diagnose(candidate.clone());
        assert_eq!(extractor.enrich(candidate.clone()).unwrap(), result);
        match result {
            WorkCandidateOrResolvedWork::Resolved(work) => {
                assert!(expected, "{args}");
                assert_eq!(work.candidate, candidate);
            }
            WorkCandidateOrResolvedWork::Recognized(_) => {
                assert!(!expected, "{args}");
                assert_eq!(diagnostic.reason, "unverified_launcher_arguments");
            }
            WorkCandidateOrResolvedWork::Candidate(_) => panic!("本体認識を失っている"),
        }
    }
}

#[test]
fn diagnose_本体とカタログと起動先を独立して判定する() {
    struct Case {
        title: &'static str,
        directory: &'static str,
        exe: &'static str,
        product: &'static str,
        catalog: &'static [(i32, &'static str)],
        multiple_exes: bool,
        expected: Option<i32>,
        reason: &'static str,
    }
    for case in [
        Case {
            title: "星空の物語",
            directory: "星空の物語(GB)",
            exe: "Game.exe",
            product: "星空の物語",
            catalog: &[(1, "星空の物語")],
            multiple_exes: false,
            expected: None,
            reason: "conflicting_title_variant",
        },
        Case {
            title: "星空の物語 ～第四章～",
            directory: "星空の物語 ～第四章～",
            exe: "星空の物語.exe",
            product: "",
            catalog: &[
                (1, "星空の物語 ～第一章～(Complete Edition)"),
                (4, "星空の物語 ～第四章～"),
            ],
            multiple_exes: false,
            expected: Some(4),
            reason: "recognized",
        },
        Case {
            title: "",
            directory: "星空の物語",
            exe: "hoshimono.exe",
            product: "",
            catalog: &[(1, "星空の物語")],
            multiple_exes: false,
            expected: Some(1),
            reason: "recognized",
        },
        Case {
            title: "星空の物語",
            directory: "beast",
            exe: "beast.exe",
            product: "beast for Windows",
            catalog: &[(1, "星空の物語"), (2, "BEAST ～別作品～")],
            multiple_exes: false,
            expected: Some(1),
            reason: "recognized",
        },
        Case {
            title: "星空の物語",
            directory: "星空の物語(PACKBOX)",
            exe: "Game.exe",
            product: "星空の物語",
            catalog: &[(1, "星空の物語")],
            multiple_exes: false,
            expected: Some(1),
            reason: "recognized",
        },
        Case {
            title: "星空の物語",
            directory: "星空の物語",
            exe: "Game.exe",
            product: "",
            catalog: &[(1, "星空の物語"), (2, "星空の物語 ～Perfect Edition～")],
            multiple_exes: false,
            expected: Some(1),
            reason: "recognized",
        },
        Case {
            title: "星空の物語",
            directory: "星空の物語",
            exe: "Game.exe",
            product: "",
            catalog: &[(1, "星空の物語"), (2, "星空の物語")],
            multiple_exes: false,
            expected: None,
            reason: "ambiguous_title",
        },
        Case {
            title: "星空の物語",
            directory: "星空の物語",
            exe: "Game.exe",
            product: "",
            catalog: &[(1, "星空の物語 ～第一章～")],
            multiple_exes: false,
            expected: Some(1),
            reason: "recognized",
        },
        Case {
            title: "",
            directory: "星空の物語",
            exe: "Game.exe",
            product: "",
            catalog: &[(1, "星空の物語")],
            multiple_exes: true,
            expected: None,
            reason: "ambiguous_launch_target",
        },
        Case {
            title: "星空の物語",
            directory: "星空の物語",
            exe: "星空の物語GB.exe",
            product: "星空の物語",
            catalog: &[(1, "星空の物語")],
            multiple_exes: false,
            expected: None,
            reason: "conflicting_title_variant",
        },
        Case {
            title: "星空の物語",
            directory: "星空の物語2",
            exe: "Game.exe",
            product: "",
            catalog: &[(1, "星空の物語"), (2, "星空の物語2")],
            multiple_exes: false,
            expected: None,
            reason: "conflicting_evidence",
        },
    ] {
        let root = std::path::PathBuf::from(r"C:\games").join(case.directory);
        let target = root.join(case.exe);
        let mut launches = vec![target.clone()];
        if case.multiple_exes {
            launches.push(root.join("Second.exe"));
        }
        let metadata = LaunchMetadata {
            arguments: String::new(),
            installed_product_name: None,
            target: target.clone(),
            product_name: case.product.into(),
            file_description: "".into(),
            has_arguments: false,
            installation: Some(GameInstallation {
                root,
                evidence: "verified fixture data".into(),
                config_titles: Vec::new(),
                launch_candidates: launches,
            }),
        };
        let mut reader = MockLaunchMetadataReader::new();
        reader
            .expect_read()
            .returning(move |_| Ok(Some(metadata.clone())));
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(
                case.catalog
                    .iter()
                    .map(|(id, name)| AllGameCacheOne::new(*id, (*name).into()))
                    .collect(),
            )),
            Arc::new(reader),
        );
        let candidate = if case.title.is_empty() {
            WorkCandidate::new(target, CandidateKind::Exe)
        } else {
            WorkCandidate::new(
                std::path::PathBuf::from(r"C:\StartMenu").join(format!("{}.lnk", case.title)),
                CandidateKind::Shortcut,
            )
        };
        let (result, diagnostic) = extractor.diagnose(candidate.clone());
        assert_eq!(
            extractor.enrich(candidate).unwrap(),
            result,
            "{}",
            case.directory
        );
        let actual = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => work.egs_id,
            WorkCandidateOrResolvedWork::Recognized(work) => {
                assert!(!work.title.is_empty());
                None
            }
            WorkCandidateOrResolvedWork::Candidate(_) => {
                panic!("ゲーム本体の認識を失っている: {}", case.directory)
            }
        };
        assert_eq!(actual, case.expected, "{} {}", case.directory, case.exe);
        assert_eq!(
            diagnostic.reason, case.reason,
            "{} {}",
            case.directory, case.exe
        );
    }
}

#[test]
fn diagnose_補助ツールから本体を選び直し消えた本体は登録しない() {
    for helper_name in ["UnityCrashHandler64.exe", "FileCheck.exe", "DXSETUP.exe"] {
        for disappears in [false, true] {
            let root = std::path::PathBuf::from(r"C:\games\星空の物語");
            let main = root.join("Main.exe");
            let helper = root.join(helper_name);
            let installation = GameInstallation {
                root,
                evidence: "Unity".into(),
                config_titles: Vec::new(),
                launch_candidates: vec![main.clone()],
            };
            let mut reader = MockLaunchMetadataReader::new();
            reader.expect_read().returning(move |candidate| {
                if disappears && candidate.path.file_name().unwrap() == "Main.exe" {
                    return Ok(None);
                }
                Ok(Some(LaunchMetadata {
                    arguments: String::new(),
                    installed_product_name: None,
                    target: candidate.path.clone(),
                    product_name: "".into(),
                    file_description: "".into(),
                    has_arguments: false,
                    installation: Some(installation.clone()),
                }))
            });
            let extractor = HeuristicMetadataExtractor::with_metadata_reader(
                Arc::new(Matcher::with_default_config(vec![AllGameCacheOne::new(
                    1,
                    "星空の物語".into(),
                )])),
                Arc::new(reader),
            );
            let (result, diagnostic) =
                extractor.diagnose(WorkCandidate::new(helper, CandidateKind::Exe));
            if disappears {
                assert!(matches!(result, WorkCandidateOrResolvedWork::Recognized(_)));
                assert_eq!(diagnostic.reason, "unavailable_launch_target");
            } else {
                match result {
                    WorkCandidateOrResolvedWork::Resolved(work) => {
                        assert_eq!(work.candidate.path, main)
                    }
                    _ => panic!("本体が選ばれていない"),
                }
            }
        }
    }
}
