use super::TestDatabase;
use domain::all_game_cache::NewAllGameCacheOne;
use domain::repository::{all_game_cache::AllGameCacheRepository, RepositoriesExt};

#[tokio::test]
async fn search_by_name_完全一致と前方一致を優先し記号を文字として扱う() {
    let db = TestDatabase::new().await.unwrap();
    let mut cache = db.sqlite_repository().all_game_cache();
    let titles = ["新サクラノ", "サクラノ詩 完全版", "サクラノ", "100%!!", "A_B"];
    cache
        .update(
            titles
                .iter()
                .enumerate()
                .map(|(i, title)| {
                    NewAllGameCacheOne::new(i as i32 + 1, title.to_string(), format!("{i}.jpg"))
                })
                .collect(),
        )
        .await
        .unwrap();

    for (query, expected) in [
        ("サクラノ", vec![3, 2, 1]),
        ("%!", vec![4]),
        ("_", vec![5]),
        ("a_b", vec![5]),
        ("該当なし", vec![]),
    ] {
        let rows = cache.search_by_name(query).await.unwrap();
        assert_eq!(rows.iter().map(|row| row.id).collect::<Vec<_>>(), expected);
    }
}

#[tokio::test]
async fn get_all_空の辞書と特殊文字を含む作品名をそのまま読み取る() {
    let db = TestDatabase::new().await.unwrap();
    let mut cache = db.sqlite_repository().all_game_cache();
    assert!(cache.get_all().await.unwrap().is_empty());
    let cases = [
        (-3, ""),
        (0, "空白 \t 改行 \r\n \0 末尾"),
        (5, "「あ」🌸\\\\quoted\"name"),
        (i32::MAX, "[1, \"別の作品\"]"),
    ];
    cache
        .update(
            cases
                .iter()
                .map(|(id, name)| {
                    NewAllGameCacheOne::new(
                        *id,
                        name.to_string(),
                        "https://example.invalid/".into(),
                    )
                })
                .collect(),
        )
        .await
        .unwrap();
    let mut rows = cache.get_all().await.unwrap();
    rows.sort_by_key(|row| row.id);
    assert_eq!(rows.len(), cases.len());
    for (row, (id, name)) in rows.iter().zip(cases) {
        assert_eq!((row.id, row.gamename.as_str()), (id, name));
    }
}

#[tokio::test]
async fn get_by_idsとdelete_by_ids_sqliteのバインド上限を超えても重複なく処理できる() {
    let db = TestDatabase::new().await.unwrap();
    let mut cache = db.sqlite_repository().all_game_cache();
    cache
        .update(
            (1..=2001)
                .map(|id| NewAllGameCacheOne::new(id, id.to_string(), String::new()))
                .collect(),
        )
        .await
        .unwrap();
    let mut ids = (2..=40_000).collect::<Vec<_>>();
    ids.push(2);

    let found = cache.get_by_ids(ids.clone()).await.unwrap();
    cache.delete_by_ids(ids).await.unwrap();
    let remaining = cache.get_all().await.unwrap();

    assert_eq!(found.len(), 2000);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, 1);
}

#[tokio::test]
async fn all_game_cache_normal_flows() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // insert batch
    {
        let mut r = repo.all_game_cache();
        r.update(vec![
            NewAllGameCacheOne::new(1, "game1".into(), "http://example.com/1.png".into()),
            NewAllGameCacheOne::new(2, "game2".into(), "http://example.com/2.png".into()),
        ])
        .await
        .unwrap();
    }

    // get_all
    {
        let mut r = repo.all_game_cache();
        let all = r.get_all().await.unwrap();
        assert_eq!(all.len(), 2);
    }

    // get_by_ids
    {
        let mut r = repo.all_game_cache();
        let rows = r.get_by_ids(vec![1, 2]).await.unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows
            .iter()
            .any(|v| v.id == 1 && v.thumbnail_url.ends_with("1.png")));
        assert!(rows
            .iter()
            .any(|v| v.id == 2 && v.thumbnail_url.ends_with("2.png")));
    }

    // get_last_updated
    {
        let mut r = repo.all_game_cache();
        let (id, _ts) = r.get_last_updated().await.unwrap();
        assert!(id >= 2);
    }

    // search_by_name
    {
        let mut r = repo.all_game_cache();
        let rows = r.search_by_name("game").await.unwrap();
        assert_eq!(rows.len(), 2);
    }

    // delete_by_ids
    {
        let mut r = repo.all_game_cache();
        r.delete_by_ids(vec![1]).await.unwrap();
        let rest = r.get_all().await.unwrap();
        assert_eq!(rest.len(), 1);
    }
}

#[tokio::test]
async fn list_invalid_thumbnail_ids_不正なurlのみ登録作品を優先する() {
    let db = TestDatabase::new().await.unwrap();
    let repo = db.sqlite_repository();
    let invalid = "https://www.suruga-ya.jp/database/pics/game/0.jpg";
    repo.all_game_cache()
        .update(vec![
            NewAllGameCacheOne::new(1, "未登録".into(), invalid.into()),
            NewAllGameCacheOne::new(2, "登録済".into(), invalid.into()),
            NewAllGameCacheOne::new(3, "正常".into(), "https://example.com/0.jpg".into()),
            NewAllGameCacheOne::new(4, "空".into(), "".into()),
        ])
        .await
        .unwrap();
    sqlx::query("INSERT INTO works (id, title) VALUES ('w', '登録済')")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO work_erogamescape_map (work_id, erogamescape_id) VALUES ('w', 2)")
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(
        repo.all_game_cache()
            .list_invalid_thumbnail_ids()
            .await
            .unwrap(),
        vec![2, 1]
    );
}
