use super::*;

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
