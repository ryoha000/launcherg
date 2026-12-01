use super::TestDatabase;
use domain::all_game_cache::NewAllGameCacheOne;
use domain::repository::{all_game_cache::AllGameCacheRepository, RepositoriesExt};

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
