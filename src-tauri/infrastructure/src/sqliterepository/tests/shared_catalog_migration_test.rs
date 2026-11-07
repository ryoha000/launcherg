use super::TestDatabase;
use domain::repository::{erogamescape::ErogamescapeRepository, RepositoriesExt};

#[tokio::test]
async fn migrate_既存の紐付けと日時を保持して同じ作品情報を別登録でも使える() {
    let db = TestDatabase::new_with_target(refinery::Target::Version(8))
        .await
        .unwrap();
    sqlx::query("INSERT INTO works (id,title) VALUES ('a','A'),('b','B')")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO work_erogamescape_map (id,work_id,erogamescape_id,created_at,updated_at) VALUES (17,'a',10,'2000-01-01','2001-01-01')").execute(&db.pool).await.unwrap();
    let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
        .set_db_path(db._temp_file.path().to_str().unwrap());
    super::embedded::migrations::runner()
        .run(&mut config)
        .unwrap();
    let row: (i64, String, i64, String, String) = sqlx::query_as(
        "SELECT id,work_id,erogamescape_id,created_at,updated_at FROM work_erogamescape_map",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        row,
        (17, "a".into(), 10, "2000-01-01".into(), "2001-01-01".into())
    );
    sqlx::query("INSERT INTO work_erogamescape_map (work_id,erogamescape_id) VALUES ('b',10)")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM works WHERE id='a'")
        .execute(&db.pool)
        .await
        .unwrap();
    let remaining: Vec<(String, i64)> =
        sqlx::query_as("SELECT work_id,erogamescape_id FROM work_erogamescape_map")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(remaining, vec![("b".into(), 10)]);
}

#[tokio::test]
async fn find_missing_information_ids_同じ作品情報の取得を重複させない() {
    let db = TestDatabase::new().await.unwrap();
    sqlx::query("INSERT INTO works (id,title) VALUES ('a','A'),('b','B')")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO work_erogamescape_map (work_id,erogamescape_id) VALUES ('a',10),('b',10)",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let ids = db
        .sqlite_repository()
        .erogamescape()
        .find_missing_information_ids()
        .await
        .unwrap();
    assert_eq!(ids, vec![10]);
}
