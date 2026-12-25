use super::TestDatabase;
use domain::repository::{save_image_queue::ImageSaveQueueRepository, RepositoriesExt};
use domain::save_image_queue::{ImagePreprocess, ImageSrcType};

#[tokio::test]
async fn migrate_v13_処理待ちと成功失敗の履歴を保ち作成時刻とidの順で取り出せる() {
    let db = TestDatabase::new_with_target(refinery::Target::Version(12))
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO save_image_queue(id,src,src_type,dst_path,preprocess,created_at,finished_at,last_error) VALUES
        (1,'a',1,'file',2,'2025-01-02',NULL,NULL),
        (2,'b',1,'file',2,'2025-01-01',NULL,NULL),
        (3,'c',1,'file',2,'2025-01-01',NULL,NULL),
        (4,'d',1,'file',2,'2025-01-01','2025-01-03',NULL),
        (5,'e',1,'file',2,'2025-01-01','2025-01-04','failed')"
    ).execute(&db.pool).await.unwrap();
    let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
        .set_db_path(db._temp_file.path().to_str().unwrap());
    super::embedded::migrations::runner()
        .run(&mut config)
        .unwrap();

    let mut queue = db.sqlite_repository().image_queue();
    let pending = queue.list(true, 50).await.unwrap();
    assert_eq!(
        pending.iter().map(|row| row.id.value).collect::<Vec<_>>(),
        [2, 3, 1]
    );
    let history = queue.list(false, 50).await.unwrap();
    assert_eq!(
        history.iter().map(|row| row.id.value).collect::<Vec<_>>(),
        [5, 4]
    );
    assert_eq!(history[0].last_error.as_deref(), Some("failed"));
    assert!(history[1].last_error.is_none());
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE tbl_name='save_image_queue' AND type='index'",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    for name in [
        "idx_save_image_queue_status_order",
        "idx_save_image_queue_pending_dst",
    ] {
        assert!(indexes.iter().any(|index| index == name));
    }
}

#[tokio::test]
async fn save_image_queue_normal_flows() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // enqueue
    let id = {
        let mut r = repo.image_queue();
        r.enqueue(
            "http://img",
            ImageSrcType::Url,
            "dst",
            ImagePreprocess::None,
        )
        .await
        .unwrap()
    };

    // list (unfinished)
    {
        let mut r = repo.image_queue();
        let rows = r.list(true, 10).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id.value, id.value);
        assert_eq!(r.count(true).await.unwrap(), 1);
    }

    // mark_failed
    {
        let mut r = repo.image_queue();
        r.mark_failed(id.clone(), "err").await.unwrap();
    }

    // mark_finished
    {
        let mut r = repo.image_queue();
        r.mark_finished(id).await.unwrap();
        let rows = r.list(true, 10).await.unwrap();
        assert_eq!(rows.len(), 0);
        assert_eq!(r.count(true).await.unwrap(), 0);
        // finished 側に出る
        let rows_finished = {
            let mut r = repo.image_queue();
            r.list(false, 10).await.unwrap()
        };
        assert_eq!(rows_finished.len(), 1);
        let mut r = repo.image_queue();
        assert_eq!(r.count(false).await.unwrap(), 1);
    }
}

#[tokio::test]
async fn latest_thumbnail_url_作品ごとに成功した最新の画像だけを返す() {
    let db = TestDatabase::new().await.unwrap();
    let repo = db.sqlite_repository();
    let mut queue = repo.image_queue();
    let thumb = ImagePreprocess::ResizeForWidth400;
    let icon = ImagePreprocess::ResizeAndCropSquare256;
    for (file, src, process) in [
        (r"old\one.png", "old", thumb),
        ("new/one.webp", "new", thumb),
        (r"old\two.png", "legacy", thumb),
        (r"old\one.png", "icon", icon),
        ("new/one.webp", "failed", thumb),
        ("new/one.webp", "pending", thumb),
    ] {
        let id = queue
            .enqueue(src, ImageSrcType::Url, file, process)
            .await
            .unwrap();
        match src {
            "failed" => queue.mark_failed(id, "error").await.unwrap(),
            "pending" => (),
            _ => queue.mark_finished(id).await.unwrap(),
        }
    }

    for (id, expected) in [("one", Some("new")), ("two", Some("legacy")), ("ne", None)] {
        let actual = queue.latest_thumbnail_url(id).await.unwrap();
        assert_eq!(actual.as_deref(), expected);
    }
}
