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
