use super::progress::{ImageProgress, ScanProgress};
use domain::pubsub::EnrichResultPayload;
use std::time::{Duration, Instant};

#[test]
fn judge_複数の起動候補は保存先でまとめ判定後の再通知は数えない() {
    let now = Instant::now();
    let mut progress = ScanProgress::default();
    struct Case {
        status: &'static str,
        path: &'static str,
        root: Option<&'static str>,
        ms: u64,
        expected: Option<(i32, i32)>,
    }
    for case in [
        Case {
            status: "resolved",
            path: "x",
            root: Some("D:/Games/A"),
            ms: 0,
            expected: Some((1, 1)),
        },
        Case {
            status: "resolved",
            path: "y",
            root: Some(r"d:\games\a"),
            ms: 2,
            expected: None,
        },
        Case {
            status: "recognized",
            path: "z",
            root: None,
            ms: 39,
            expected: None,
        },
        Case {
            status: "candidate",
            path: "t",
            root: None,
            ms: 40,
            expected: Some((4, 1)),
        },
        Case {
            status: "imported",
            path: "u",
            root: None,
            ms: 80,
            expected: None,
        },
        Case {
            status: "existing",
            path: "u",
            root: None,
            ms: 80,
            expected: None,
        },
        Case {
            status: "resolved",
            path: "v",
            root: None,
            ms: 80,
            expected: Some((5, 2)),
        },
    ] {
        let mut item = EnrichResultPayload::new(case.status.into(), case.path.into(), None, None);
        item.installation_root = case.root.map(String::from);
        let result = progress.judge(item, now + Duration::from_millis(case.ms));
        assert_eq!(
            result.map(|r| (r.judged_count, r.recognized_count)),
            case.expected
        );
    }
}

#[test]
fn finish_読取エラーも処理済みに含め次のスキャンで状態を初期化する() {
    let mut progress = ScanProgress::default();
    let now = Instant::now();
    for (found, resolved) in [(5000, 4999), (0, 0), (1, 1)] {
        assert!(progress.discovery_due(now));
        assert!(!progress.discovery_due(now));
        progress.finish_discovery(found);
        for i in 0..resolved {
            let item = EnrichResultPayload::new("resolved".into(), format!("path{i}"), None, None);
            assert_eq!(progress.judge(item, now).is_some(), i == 0);
        }
        let result = progress.finish();
        assert_eq!(result.judged_count, found);
        assert_eq!(result.recognized_count, resolved);
    }
}

#[test]
fn complete_item_中間通知を間引いても最後に全件数を通知する() {
    let mut progress = ImageProgress::default();
    let now = Instant::now();
    for total in [0, 5000, 1, 2] {
        let sent: Vec<_> = (0..total)
            .filter_map(|i| progress.complete_item(now + Duration::from_millis(i)))
            .collect();
        let expected: Vec<_> = (1..=total as i32).step_by(40).collect();
        assert_eq!(sent, expected);
        assert_eq!(progress.finish(), total as i32);
    }
}
