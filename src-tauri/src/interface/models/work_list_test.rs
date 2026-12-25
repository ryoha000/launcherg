use super::*;

#[test]
fn display_time_小数秒や日付の境界でも従来のローカル時刻を返す() {
    for value in [
        "2024-01-01T00:00:00Z",
        "2024-02-29T23:59:59.123456789+09:00",
        "1970-01-01T00:00:00.999-08:00",
        "2016-12-31T23:59:60Z",
    ] {
        let date = chrono::DateTime::parse_from_rfc3339(value)
            .unwrap()
            .with_timezone(&chrono::Local);

        let actual = display_time(date);

        assert_eq!(
            actual,
            date.format("%Y-%m-%d %H:%M:%S").to_string(),
            "{value}"
        );
    }
}

#[test]
fn serialize_一覧の項目順と型が画面の共通データと一致する() -> anyhow::Result<()> {
    let item = WorkListItemVm {
        id: "work-1".into(),
        title: "日本語の作品".into(),
        is_hidden: true,
        has_path: false,
        registered_at: "2025-01-02 03:04:05".into(),
        dmm: Some(StoreItemVm {
            store_id: "DMM1".into(),
            parent_pack: Some(DmmPackKeysVm {
                store_id: "PACK".into(),
                category: "digital".into(),
                subcategory: "pcgame".into(),
            }),
        }),
        dlsite: Some(StoreItemVm {
            store_id: "RJ00001".into(),
            parent_pack: None,
        }),
        erogamescape_id: Some(103),
        gamename_ruby: Some("にほんごのさくひん".into()),
        brandname: Some("ブランド名".into()),
        brandname_ruby: Some("ぶらんどめい".into()),
        sellday: Some("2025-02-14".into()),
        is_nukige: Some(false),
        like_at: Some("2025-01-03 04:05:06".into()),
        install_at: Some("2025-01-04 05:06:07".into()),
        last_play_at: Some("2025-01-05 06:07:08".into()),
        icon_location: Some(0),
        thumbnail_location: Some(1),
        thumbnail_width: Some(400),
        thumbnail_height: Some(240),
    };

    let actual = serde_json::to_value(item)?;

    let expected: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/work-list-row.json"))?;
    assert_eq!(actual, expected);
    Ok(())
}
