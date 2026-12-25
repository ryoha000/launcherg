use super::*;

#[test]
fn contains_catalog_titles_追加と改名だけを索引更新の対象にする() {
    let matcher = Matcher::with_default_config(vec![
        AllGameCacheOne::new(10, "作品十".into()),
        AllGameCacheOne::new(3, "作品三".into()),
    ]);
    for (id, title, expected) in [
        (3, "作品三", true),
        (10, "作品十", true),
        (3, "新版", false),
        (4, "作品三", false),
    ] {
        let item = NewAllGameCacheOne::new(id, title.into(), "新しい画像".into());
        assert_eq!(matcher.contains_catalog_titles(&[item]), expected);
    }
    matcher.update_all_game_cache(vec![AllGameCacheOne::new(3, "新版".into())]);
    assert!(matcher.contains_catalog_titles(&[NewAllGameCacheOne::new(
        3,
        "新版".into(),
        String::new()
    )]));
    assert!(!matcher.contains_catalog_titles(&[NewAllGameCacheOne::new(
        10,
        "作品十".into(),
        String::new()
    )]));
}

#[test]
fn update_all_game_cache_検索結果と自動判定が同じ新しい作品を指す() {
    struct Case {
        id: i32,
        title: &'static str,
        query: &'static str,
    }
    let cases = [
        Case {
            id: 50001,
            title: "ＡＢＣ１２",
            query: "abc12",
        },
        Case {
            id: 50002,
            title: "別の作品",
            query: "別の作品",
        },
    ];
    let matcher = Matcher::with_default_config(vec![AllGameCacheOne::new(50000, "abc12".into())]);
    let queries = vec![
        "abc12".to_owned(),
        "別の作品".to_owned(),
        "ABC12".to_owned(),
    ];
    assert_eq!(matcher.find_candidates(&queries)[0].0.id, 50000);

    matcher.update_all_game_cache(
        cases
            .iter()
            .rev()
            .map(|case| AllGameCacheOne::new(case.id, case.title.into()))
            .collect(),
    );

    assert_eq!(matcher.cache_size(), 0);
    for case in cases {
        for result in [
            matcher.find_candidates(&[case.query.to_owned()]),
            matcher.find_scan_candidates(case.query),
        ] {
            assert_eq!(result.len(), 1);
            assert_eq!(result[0].0.id, case.id);
            assert_eq!(result[0].0.gamename, case.title);
            assert_eq!(result[0].1, 1.0);
        }
    }
    let ids: Vec<_> = matcher
        .find_candidates(&queries)
        .into_iter()
        .map(|(g, _)| g.id)
        .collect();
    assert_eq!(ids, [50001, 50002]);
}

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
