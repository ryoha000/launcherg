use super::TestDatabase;
use domain::repository::{save_image_queue::ImageSaveQueueRepository, RepositoriesExt};
use domain::save_image_queue::{ImagePreprocess, ImageSrcType};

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
