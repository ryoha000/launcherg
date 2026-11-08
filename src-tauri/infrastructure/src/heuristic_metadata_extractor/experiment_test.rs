use super::*;
use domain::{
    all_game_cache::AllGameCacheOne,
    game_matcher::Matcher,
    scan::{LaunchMetadata, MockLaunchMetadataReader},
};

#[test]
fn diagnose_experiment_各条件を切り替えても標準設定を変更しない() {
    struct Case {
        name: &'static str,
        path: &'static str,
        product: &'static str,
        catalog: Vec<(i32, &'static str)>,
        existing: Vec<i32>,
        options: ScanExperimentOptions,
        baseline: Option<i32>,
        experimental: Option<i32>,
    }
    let cases = [
        Case {
            name: "単一情報源",
            path: r"C:\unknown\Game.exe",
            product: "星空の物語",
            catalog: vec![(1, "星空の物語")],
            existing: vec![],
            options: ScanExperimentOptions {
                single_source: true,
                ..Default::default()
            },
            baseline: None,
            experimental: Some(1),
        },
        Case {
            name: "版名の違い",
            path: r"C:\星空の物語\星空の物語.exe",
            product: "星空の物語2",
            catalog: vec![(1, "星空の物語")],
            existing: vec![],
            options: ScanExperimentOptions {
                allow_variant: true,
                ..Default::default()
            },
            baseline: None,
            experimental: Some(1),
        },
        Case {
            name: "同名候補",
            path: r"C:\星空の物語\星空の物語.exe",
            product: "星空の物語",
            catalog: vec![(1, "星空の物語"), (2, "星空の物語")],
            existing: vec![],
            options: ScanExperimentOptions {
                choose_best: true,
                ..Default::default()
            },
            baseline: None,
            experimental: Some(1),
        },
        Case {
            name: "既存作品を優先",
            path: r"C:\星空の物語\星空の物語.exe",
            product: "星空の物語",
            catalog: vec![(1, "星空の物語"), (2, "星空の物語")],
            existing: vec![2],
            options: ScanExperimentOptions {
                choose_best: true,
                prefer_existing: true,
                ..Default::default()
            },
            baseline: None,
            experimental: Some(2),
        },
        Case {
            name: "補助ツール",
            path: r"C:\星空の物語\FileCheck.exe",
            product: "星空の物語",
            catalog: vec![(1, "星空の物語")],
            existing: vec![],
            options: ScanExperimentOptions {
                filter_helpers: true,
                ..Default::default()
            },
            baseline: None,
            experimental: None,
        },
        Case {
            name: "類似検索",
            path: r"C:\星空の物語り\星空の物語り.exe",
            product: "",
            catalog: vec![(1, "星空の物語")],
            existing: vec![],
            options: ScanExperimentOptions {
                fuzzy: true,
                allow_variant: true,
                ..Default::default()
            },
            baseline: None,
            experimental: Some(1),
        },
    ];
    for case in cases {
        let path = std::path::PathBuf::from(case.path);
        let metadata = LaunchMetadata {
            target: path.clone(),
            product_name: case.product.into(),
            file_description: String::new(),
            has_arguments: false,
            arguments: String::new(),
            installed_product_name: None,
            installation: None,
        };
        let mut reader = MockLaunchMetadataReader::new();
        reader
            .expect_read()
            .returning(move |_| Ok(Some(metadata.clone())));
        let catalog = case
            .catalog
            .into_iter()
            .map(|(id, name)| AllGameCacheOne::new(id, name.into()))
            .collect();
        let extractor = HeuristicMetadataExtractor::with_metadata_reader(
            Arc::new(Matcher::with_default_config(catalog)),
            Arc::new(reader),
        )
        .with_experiment_existing_ids(case.existing);
        let candidate = WorkCandidate::new(path, CandidateKind::Exe);
        let selected = |result| match result {
            WorkCandidateOrResolvedWork::Resolved(work) => work.egs_id,
            _ => None,
        };
        assert_eq!(
            selected(extractor.diagnose(candidate.clone()).0),
            case.baseline,
            "{} baseline",
            case.name
        );
        assert_eq!(
            selected(extractor.diagnose_experiment(candidate, case.options).0),
            case.experimental,
            "{} experiment",
            case.name
        );
    }
}
