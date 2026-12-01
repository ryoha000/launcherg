use super::*;

#[test]
fn resolve_purchase_title_ローカルと同じ候補から正式名と副題を照合する() {
    let catalog = vec![
        AllGameCacheOne::new(41047, "ワンナイトアフター".into()),
        AllGameCacheOne::new(10, "同じタイトル".into()),
        AllGameCacheOne::new(11, "同じタイトル".into()),
        AllGameCacheOne::new(12, "同じタイトル -正式な副題-".into()),
        AllGameCacheOne::new(13, "長いシリーズタイトル - II".into()),
    ];
    let index = ScanTitleIndex::new(&catalog, &[]);
    for (title, expected) in [
        ("ワンナイトアフター -ONE NIGHT AFTER-", Some(41047)),
        ("ワンナイトアフター DL版", Some(41047)),
        ("ワンナイトアフター２", None),
        ("ワンナイトアフター - II", None),
        ("長いシリーズタイトル", None),
        ("ワンナイトアフター - Complete Edition", None),
        ("ワンナイトアフター -体験版-", None),
        ("同じタイトル", None),
        ("同じタイトル -正式な副題-", Some(12)),
        ("未収録", None),
    ] {
        assert_eq!(
            resolve_purchase_title(index.find(title)),
            expected,
            "{title}"
        );
    }
}

#[test]
fn registration_title_score_副題の省略と続編や版の違いを区別する() {
    for (local, store, score) in [
        (
            "西園家のかくしゴト",
            "西園家のかくしゴト - The Secret Revealed by the Lens -",
            1,
        ),
        ("Ｇａｍｅ １", "Game 1", 2),
        ("西園家のかくしゴト DL版", "西園家のかくしゴト", 2),
        ("西園家のかくしゴト2", "西園家のかくしゴト", 0),
        ("西園家のかくしゴト", "西園家のかくしゴト - 2", 0),
        (
            "西園家のかくしゴト",
            "西園家のかくしゴト - Complete Edition",
            0,
        ),
        (
            "はじめるセカイの理想論",
            "はじめるセカイの理想論 −goodbye world index−",
            1,
        ),
        (
            "セリカマギア ～王都アダルトショップ編～ Ver.1.06",
            "セリカマギア ～幼馴染のツンデレ隠れマゾ魔法使いが専用オナホNTRされる王都アダルトショップ編～",
            1,
        ),
        ("極限痴漢特異点NEO", "極限痴●特異点NEO", 2),
        (
            "何度目かのはじめまして",
            "何度目かのはじめまして『ゲーム本編データ・サントラデータ』",
            2,
        ),
    ] {
        assert_eq!(
            registration_title_score(local, store),
            score,
            "{local} / {store}"
        );
    }
}

#[test]
fn find_正式名と英語別名とインストール付記を区別する() {
    let catalog = vec![
        AllGameCacheOne::new(1, "星空の物語".into()),
        AllGameCacheOne::new(2, "星空の物語 ～Perfect Edition～".into()),
        AllGameCacheOne::new(3, "星空の物語2".into()),
        AllGameCacheOne::new(4, "リップリップルズ(Lip lipples)".into()),
        AllGameCacheOne::new(5, "星の物語(Steam)".into()),
    ];
    let index = ScanTitleIndex::new(&catalog, &[]);
    for (query, expected) in [
        ("星空の物語 Ver2.0.2", vec![1, 2]),
        ("星空の物語 DL版", vec![1, 2]),
        ("星空の物語 DL版データ(修正パッチ1.31適用済み)", vec![1, 2]),
        ("星空の物語２", vec![3]),
        ("Lip lipples", vec![4]),
        ("Steam", vec![]),
        ("星空の物語GB", vec![]),
        ("星空の物語 完全版", vec![]),
    ] {
        let actual: Vec<_> = index.find(query).into_iter().map(|(g, _)| g.id).collect();
        assert_eq!(actual, expected, "{query}");
    }
}

#[test]
fn split_installation_annotations_既知の付記以外は残す() {
    for (input, title, attributes) in [
        ("作品 Ver2.0.2", "作品", vec!["Ver2.0.2"]),
        ("作品 アペンド適用済み", "作品", vec!["アペンド適用済み"]),
        ("作品 PC版", "作品", vec!["PC版"]),
        (
            "作品 DL版データ(修正パッチ1.31適用済み)",
            "作品",
            vec!["修正パッチ1.31適用済み", "DL版データ"],
        ),
        (
            "作品 DL版データ（修正パッチ2適用済み）",
            "作品",
            vec!["修正パッチ2適用済み", "DL版データ"],
        ),
        (
            "作品 DL版データ(修正パッチ1.31未適用)",
            "作品 DL版データ(修正パッチ1.31未適用)",
            vec![],
        ),
        ("作品 完全版", "作品 完全版", vec![]),
        ("作品 Ver2beta", "作品 Ver2beta", vec![]),
        ("作品2", "作品2", vec![]),
        ("作品GB", "作品GB", vec![]),
    ] {
        let result = split_installation_annotations(input);
        assert_eq!(
            result,
            (
                title.to_owned(),
                attributes.into_iter().map(str::to_owned).collect()
            ),
            "{input}"
        );
    }
}
