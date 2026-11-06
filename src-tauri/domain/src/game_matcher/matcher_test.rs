use super::*;

#[test]
fn find_candidates_除外作品は完全一致や別名でも返さない() {
    struct Case {
        query: &'static str,
        ignored_id: i32,
    }
    let cases = [
        Case {
            query: "run",
            ignored_id: 2644,
        },
        Case {
            query: "RUN",
            ignored_id: 2644,
        },
        Case {
            query: "run shortcut",
            ignored_id: 2644,
        },
        Case {
            query: "pieces",
            ignored_id: 27123,
        },
    ];
    for case in cases {
        let catalog = vec![
            AllGameCacheOne::new(2644, "RUN".into()),
            AllGameCacheOne::new(27123, "pieces/渡り鳥のソムニウム".into()),
        ];
        let mut config = MatcherConfig::default();
        config.ignore_game_ids.push(case.ignored_id);
        config.exact_mappings.insert("run shortcut".into(), 2644);
        let matcher = Matcher::new(catalog.clone(), config);
        for refreshed in [false, true] {
            if refreshed {
                matcher.update_all_game_cache(catalog.clone());
            }
            let actual = matcher.find_candidates(&[case.query.into()]);
            assert!(
                actual.iter().all(|(game, _)| game.id != case.ignored_id),
                "{}, refreshed={refreshed}: {actual:?}",
                case.query
            );
        }
    }
}

#[test]
fn find_candidates_続編の数字が違う作品を混同しない() {
    struct Case {
        query: &'static str,
        title: &'static str,
        expected: bool,
    }
    let cases = [
        Case {
            query: "極限痴漢特異点2",
            title: "極限痴漢特異点",
            expected: false,
        },
        Case {
            query: "テストゲーム2",
            title: "テストゲーム",
            expected: false,
        },
        Case {
            query: "テストゲーム12",
            title: "テストゲーム1",
            expected: false,
        },
        Case {
            query: "テストゲーム2!",
            title: "テストゲーム2",
            expected: true,
        },
        Case {
            query: "テストゲーム２",
            title: "テストゲーム2",
            expected: true,
        },
    ];
    for case in cases {
        let matcher =
            Matcher::with_default_config(vec![AllGameCacheOne::new(50000, case.title.into())]);
        let actual = matcher.find_candidates(&[case.query.into()]);
        assert_eq!(
            !actual.is_empty(),
            case.expected,
            "{} => {}",
            case.query,
            case.title
        );
    }
}

#[test]
fn find_candidates_英字識別子を落として本編に紐づけない() {
    struct Case {
        query: &'static str,
        title: &'static str,
        expected: bool,
    }
    let cases = [
        Case {
            query: "流星ワールドアクターGB",
            title: "流星ワールドアクター",
            expected: false,
        },
        Case {
            query: "流星ワールドアクター GB",
            title: "流星ワールドアクター",
            expected: false,
        },
        Case {
            query: "極限痴漢特異点NEO",
            title: "極限痴漢特異点",
            expected: false,
        },
        Case {
            query: "流星ワールドアクター!",
            title: "流星ワールドアクター",
            expected: true,
        },
        Case {
            query: "流星ワールドアクターGB",
            title: "流星ワールドアクターGB",
            expected: true,
        },
    ];
    for case in cases {
        let matcher =
            Matcher::with_default_config(vec![AllGameCacheOne::new(50000, case.title.into())]);
        let actual = matcher.find_candidates(&[case.query.into()]);
        assert_eq!(
            !actual.is_empty(),
            case.expected,
            "{} => {}",
            case.query,
            case.title
        );
    }
}

#[test]
fn find_scan_candidates_固定別名や類似度に頼らず同名候補を保持する() {
    struct Case {
        query: &'static str,
        expected: Vec<i32>,
    }
    let catalog = vec![
        AllGameCacheOne::new(1, "星空☆物語２".into()),
        AllGameCacheOne::new(2, "同名作品".into()),
        AllGameCacheOne::new(3, "同名 作品".into()),
        AllGameCacheOne::new(4, "月夜の物語 ～第一章～".into()),
        AllGameCacheOne::new(5, "月夜の物語 ～第二章～".into()),
        AllGameCacheOne::new(2644, "RUN".into()),
        AllGameCacheOne::new(27123, "pieces/渡り鳥のソムニウム".into()),
    ];
    let cases = [
        Case {
            query: "星空物語2",
            expected: vec![1],
        },
        Case {
            query: "星空物語",
            expected: vec![],
        },
        Case {
            query: "星空物語3",
            expected: vec![],
        },
        Case {
            query: "星空物語2GB",
            expected: vec![],
        },
        Case {
            query: "星空物語2+",
            expected: vec![],
        },
        Case {
            query: "同名作品",
            expected: vec![2, 3],
        },
        Case {
            query: "月夜の物語",
            expected: vec![4, 5],
        },
        Case {
            query: "月夜の物語 ～第一章～",
            expected: vec![4],
        },
        Case {
            query: "run",
            expected: vec![],
        },
        Case {
            query: "pieces",
            expected: vec![27123],
        },
    ];
    let mut config = MatcherConfig::default();
    config.exact_mappings.clear();
    let matcher = Matcher::new(catalog.clone(), config);
    for refreshed in [false, true] {
        if refreshed {
            matcher.update_all_game_cache(catalog.clone());
        }
        for case in &cases {
            let mut ids: Vec<_> = matcher
                .find_scan_candidates(case.query)
                .into_iter()
                .map(|(game, _)| game.id)
                .collect();
            ids.sort_unstable();
            assert_eq!(ids, case.expected, "{}, refreshed={refreshed}", case.query);
        }
    }
    matcher.update_all_game_cache(vec![]);
    assert!(matcher.find_scan_candidates("同名作品").is_empty());
}
