use std::sync::Arc;

use domain::all_game_cache::AllGameCacheOne;
use domain::game_matcher::MockGameMatcher;
use domain::scan::{CandidateKind, MetadataExtractor, WorkCandidate, WorkCandidateOrResolvedWork};

use super::HeuristicMetadataExtractor;

#[test]
fn enrich_汎用フォルダ名を作品名として登録しない() {
    struct Case {
        path: &'static str,
        kind: CandidateKind,
        expected_id: Option<i32>,
    }
    let cases = [
        Case {
            path: "G:/game/riruka/riruka_dl/image/riruka.exe",
            kind: CandidateKind::Exe,
            expected_id: None,
        },
        Case {
            path: "C:/games/data/unknown.exe",
            kind: CandidateKind::Exe,
            expected_id: None,
        },
        Case {
            path: "C:/games/image/実際の作品.exe",
            kind: CandidateKind::Exe,
            expected_id: Some(50000),
        },
        Case {
            path: "C:/games/image/image.exe",
            kind: CandidateKind::Exe,
            expected_id: Some(29685),
        },
        Case {
            path: "C:/Start Menu/Programs/image.lnk",
            kind: CandidateKind::Shortcut,
            expected_id: Some(29685),
        },
        Case {
            path: "C:/Start Menu/Programs/System Tools/Run.lnk",
            kind: CandidateKind::Shortcut,
            expected_id: None,
        },
        Case {
            path: "C:/Start Menu/Programs/スマガ/トラブルシューティング.lnk",
            kind: CandidateKind::Shortcut,
            expected_id: None,
        },
    ];
    let matcher = domain::game_matcher::Matcher::with_default_config(vec![
        AllGameCacheOne::new(29685, "image".into()),
        AllGameCacheOne::new(50000, "実際の作品".into()),
        AllGameCacheOne::new(50001, "data".into()),
        AllGameCacheOne::new(2644, "RUN".into()),
        AllGameCacheOne::new(7285, "ねこシューティング".into()),
    ]);
    let extractor = HeuristicMetadataExtractor::new(Arc::new(matcher));
    for case in cases {
        let result = extractor
            .enrich(WorkCandidate::new(case.path.into(), case.kind))
            .unwrap();
        let actual = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => Some(work.egs_id),
            WorkCandidateOrResolvedWork::Candidate(_) => None,
        };
        assert_eq!(actual, case.expected_id, "{}", case.path);
    }
}

#[test]
fn enrich_メーカーのフォルダを別作品として登録しない() {
    struct Case {
        path: &'static str,
        kind: CandidateKind,
        expected_id: Option<i32>,
    }
    let cases = [
        Case { path: "C:/Start Menu/Programs/みるくふぁくとりー/おっぱいバニー学園.lnk", kind: CandidateKind::Shortcut, expected_id: None },
        Case { path: "C:/Start Menu/Programs/みるくふぁくとりー/おっぱいスパイ学園.lnk", kind: CandidateKind::Shortcut, expected_id: None },
        Case { path: "C:/games/みるくふぁくとりー/おっぱいスパイ学園.exe", kind: CandidateKind::Exe, expected_id: None },
        Case { path: "C:/Start Menu/Programs/みるくりーむ/未知のゲーム.lnk", kind: CandidateKind::Shortcut, expected_id: None },
        Case { path: "C:/Start Menu/Programs/メーカー/みるくりーむ.lnk", kind: CandidateKind::Shortcut, expected_id: Some(8581) },
        Case { path: "C:/games/みるくりーむ/BootStrap.exe", kind: CandidateKind::Exe, expected_id: Some(8581) },
        Case { path: "C:/Start Menu/Programs/みるくりーむ/もっと!孕ませ!炎のおっぱい異世界 おっぱいスパイ学園.lnk", kind: CandidateKind::Shortcut, expected_id: Some(40723) },
    ];
    let matcher = domain::game_matcher::Matcher::with_default_config(vec![
        AllGameCacheOne::new(8581, "みるくりーむ".into()),
        AllGameCacheOne::new(
            37607,
            "もっと!孕ませ!炎のおっぱい異世界おっぱいバニー学園!".into(),
        ),
        AllGameCacheOne::new(
            40723,
            "もっと!孕ませ!炎のおっぱい異世界 おっぱいスパイ学園".into(),
        ),
    ]);
    let extractor = HeuristicMetadataExtractor::new(Arc::new(matcher));

    for case in cases {
        let candidate = WorkCandidate::new(case.path.into(), case.kind);
        let result = extractor.enrich(candidate.clone()).unwrap();
        let actual_id = match result {
            WorkCandidateOrResolvedWork::Resolved(work) => Some(work.egs_id),
            WorkCandidateOrResolvedWork::Candidate(actual) => {
                assert_eq!(actual, candidate);
                None
            }
        };
        assert_eq!(actual_id, case.expected_id, "{}", case.path);
    }
}

fn wc<P: Into<std::path::PathBuf>>(p: P) -> WorkCandidate {
    WorkCandidate::new(p.into(), CandidateKind::Exe)
}

#[test]
fn 正常系_候補ヒット_最初の候補を採用する() {
    let mut mock = MockGameMatcher::new();
    mock.expect_find_candidates()
        .withf(|qs| qs == &vec!["pieces".to_string(), "pieces".to_string()])
        .times(1)
        .returning_st(|_| {
            vec![(
                AllGameCacheOne::new(27123, "pieces/渡り鳥のソムニウム".to_string()),
                0.95,
            )]
        });

    let extractor = HeuristicMetadataExtractor::new(Arc::new(mock));
    let c = wc("W:\\others\\software\\Whirlpool\\pieces\\pieces.exe");

    let res = extractor.enrich(c.clone()).unwrap();
    match res {
        WorkCandidateOrResolvedWork::Resolved(r) => {
            assert_eq!(r.title, "pieces/渡り鳥のソムニウム");
            assert_eq!(r.egs_id, 27123);
            assert_eq!(r.candidate, c);
            assert!((r.distance - 0.95).abs() < 1e-6);
        }
        _ => panic!("expected Resolved"),
    }
}

#[test]
fn 正常系_候補なし_そのままcandidateを返す() {
    let mut mock = MockGameMatcher::new();
    mock.expect_find_candidates()
        .withf(|qs| qs == &vec!["pieces".to_string(), "pieces".to_string()])
        .times(1)
        .returning_st(|_| vec![]);

    let extractor = HeuristicMetadataExtractor::new(Arc::new(mock));
    let c = wc("W:\\others\\software\\Whirlpool\\pieces\\pieces.exe");

    let res = extractor.enrich(c.clone()).unwrap();
    match res {
        WorkCandidateOrResolvedWork::Candidate(cc) => {
            assert_eq!(cc, c);
        }
        _ => panic!("expected Candidate"),
    }
}

#[test]
fn 抽出エラー時_マッチャは呼ばれずcandidateを返す() {
    let mut mock = MockGameMatcher::new();
    mock.expect_find_candidates().never();

    let extractor = HeuristicMetadataExtractor::new(Arc::new(mock));
    let c = wc("C:\\test\\install.exe");

    let res = extractor.enrich(c.clone()).unwrap();
    match res {
        WorkCandidateOrResolvedWork::Candidate(cc) => assert_eq!(cc, c),
        _ => panic!("expected Candidate"),
    }
}

#[test]
fn スキップ対象ファイル名時_マッチャは呼ばれずcandidateを返す() {
    let mut mock = MockGameMatcher::new();
    mock.expect_find_candidates().never();

    let extractor = HeuristicMetadataExtractor::new(Arc::new(mock));
    let c = wc("C:\\Program Files\\Game\\start.exe");

    let res = extractor.enrich(c.clone()).unwrap();
    match res {
        WorkCandidateOrResolvedWork::Candidate(cc) => assert_eq!(cc, c),
        _ => panic!("expected Candidate"),
    }
}

#[test]
fn 複数候補時_先頭候補を採用する() {
    let mut mock = MockGameMatcher::new();
    mock.expect_find_candidates()
        .withf(|qs| qs == &vec!["pieces".to_string(), "pieces".to_string()])
        .times(1)
        .returning_st(|_| {
            vec![
                (AllGameCacheOne::new(1, "A".to_string()), 0.8),
                (AllGameCacheOne::new(2, "B".to_string()), 0.7),
            ]
        });

    let extractor = HeuristicMetadataExtractor::new(Arc::new(mock));
    let c = wc("W:\\others\\software\\Whirlpool\\pieces\\pieces.exe");

    let res = extractor.enrich(c.clone()).unwrap();
    match res {
        WorkCandidateOrResolvedWork::Resolved(r) => {
            assert_eq!(r.title, "A");
            assert_eq!(r.egs_id, 1);
            assert_eq!(r.candidate, c);
            assert!((r.distance - 0.8).abs() < 1e-6);
        }
        _ => panic!("expected Resolved"),
    }
}
