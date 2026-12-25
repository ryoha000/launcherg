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
async fn mark_results_処理中は残したまま成功と失敗をidごとに確定する() {
    let db = TestDatabase::new().await.unwrap();
    let mut queue = db.sqlite_repository().image_queue();
    for n in 0..4 {
        queue
            .enqueue(
                &format!("url{n}"),
                ImageSrcType::Url,
                "out",
                ImagePreprocess::None,
            )
            .await
            .unwrap();
    }
    let mut pending = queue.list(true, 10).await.unwrap();
    let first = pending.remove(0);
    let failed = pending.remove(0);
    let third = pending.remove(0);
    let expected_id = failed.id.value;
    for (rows, expected) in [
        (vec![], 0),
        (vec![(third, None)], 1),
        (
            vec![
                (failed, Some("失敗\nURLの取得 \"403\"".into())),
                (first, None),
            ],
            3,
        ),
    ] {
        queue.mark_results(&rows).await.unwrap();
        let history = queue.list(false, 10).await.unwrap();
        assert_eq!(history.len(), expected);
        for item in history {
            let error = (item.id.value == expected_id).then_some("失敗\nURLの取得 \"403\"");
            assert_eq!(item.last_error.as_deref(), error);
        }
    }
    let unfinished = queue.list(true, 10).await.unwrap();
    assert_eq!(unfinished.len(), 1);
    assert_eq!(unfinished[0].id, pending[0].id);
}

#[tokio::test]
async fn enqueue_batch_分割の前後で画像種別と登録順を維持する() {
    let db = TestDatabase::new().await.unwrap();
    let mut queue = db.sqlite_repository().image_queue();
    for size in [0, 1, 1001] {
        let batch = (0..size)
            .map(|index| domain::save_image_queue::NewImageSave {
                src: format!("src-{index}"),
                src_type: if index % 2 == 0 {
                    ImageSrcType::Url
                } else {
                    ImageSrcType::Shortcut
                },
                dst_path: format!("dst-{index}"),
                preprocess: if index % 2 == 0 {
                    ImagePreprocess::ResizeForWidth400
                } else {
                    ImagePreprocess::ResizeAndCropSquare256
                },
            })
            .collect();
        queue.enqueue_batch(batch).await.unwrap();
        let rows = queue.list(true, 2000).await.unwrap();
        assert_eq!(rows.len(), size);
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.src, format!("src-{index}"));
            assert_eq!(row.dst_path, format!("dst-{index}"));
            assert_eq!(matches!(row.src_type, ImageSrcType::Url), index % 2 == 0);
            assert_eq!(
                matches!(row.preprocess, ImagePreprocess::ResizeForWidth400),
                index % 2 == 0
            );
        }
        sqlx::query("DELETE FROM save_image_queue")
            .execute(&db.pool)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn ensure_catalog_thumbnails_同じ保存先とurlの未完了ジョブだけを重複排除する() {
    let db = TestDatabase::new().await.unwrap();
    let mut queue = db.sqlite_repository().image_queue();
    let cases = [
        (vec![], 0),
        (vec![("u", "a"), ("u", "a"), ("u", "b")], 2),
        (vec![("u", "a"), ("u", "b")], 2),
        (vec![("changed", "a")], 3),
    ];
    for (pairs, expected) in cases {
        let batch = pairs
            .into_iter()
            .map(|(src, dst)| (src.to_owned(), dst.to_owned()))
            .collect();
        queue.ensure_catalog_thumbnails(batch).await.unwrap();
        assert_eq!(queue.count(true).await.unwrap(), expected);
    }
    let rows = queue.list(true, 10).await.unwrap();
    for row in rows {
        assert!(matches!(row.src_type, ImageSrcType::Url));
        assert!(matches!(row.preprocess, ImagePreprocess::ResizeForWidth400));
        queue.mark_finished(row.id).await.unwrap();
    }
    queue
        .ensure_catalog_thumbnails(vec![("u".into(), "a".into())])
        .await
        .unwrap();
    assert_eq!(queue.count(true).await.unwrap(), 1);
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

#[tokio::test]
#[ignore = "task bench:tauri:image-worker で明示的に実行する"]
async fn bench_image_worker_八万件から保存先変更前の元画像urlを探す() -> anyhow::Result<()> {
    use crate::sqliterepository::{driver::Db, sqliterepository::SqliteRepositories};
    let temp = tempfile::tempdir()?;
    let db = Db::from_path(temp.path().join("history.db3").to_str().unwrap()).await;
    let pool = db.pool_arc();
    let mut queue = SqliteRepositories::new_from_pool(pool.clone()).image_queue();
    let start = std::time::Instant::now();
    sqlx::query(
        r"WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<80000)
         INSERT INTO save_image_queue(id,src,src_type,dst_path,preprocess,finished_at)
         SELECT i,'https://example.invalid/'||i,1,
            'F:\旧ライブラリ\画像\thumbnails\'||printf('%08x-0000-4000-8000-%012x',i,i*7919)
             ||CASE WHEN i%10=0 THEN '.png' ELSE '.webp' END,
            CASE WHEN i%2=0 THEN 2 ELSE 1 END, '2025-01-01' FROM n",
    )
    .execute(&*pool)
    .await?;
    println!("history_insert={:?}", start.elapsed());
    for _ in 0..7 {
        for (name, i) in [("recent", 80_000), ("old", 4), ("missing", 3)] {
            let key = format!("{i:08x}-0000-4000-8000-{:012x}", i * 7919);
            let start = std::time::Instant::now();
            let url = queue.latest_thumbnail_url(&key).await?;
            println!("history_{name}={:?}", start.elapsed());
            assert_eq!(
                url,
                (i % 2 == 0).then(|| format!("https://example.invalid/{i}"))
            );
        }
    }
    pool.close().await;
    Ok(())
}

#[tokio::test]
async fn migrate_v16_変更前の保存先から日本語名と区切りを区別して最新の表紙を選ぶ(
) -> anyhow::Result<()> {
    use crate::sqliterepository::save_image_queue::LATEST_THUMBNAIL_URL;
    use sqlx::Row;

    let db = TestDatabase::new_with_target(refinery::Target::Version(15)).await?;
    sqlx::query(
        r"INSERT INTO save_image_queue(src,src_type,dst_path,preprocess,finished_at,last_error) VALUES
        ('old',1,'D:\表紙\作品_1.png',2,'2025-01-01',NULL),
        ('recent',1,'F:/表紙\作品_1.webp',2,'2025-01-02',NULL),
        ('bare',1,'作品_1.png',2,'2025-01-03',NULL),
        ('other',1,'D:/別の作品_1.webp',2,'2025-01-04',NULL),
        ('failed',1,'D:\表紙\作品_1.webp',2,'2025-01-05','error'),
        ('file',2,'D:\表紙\作品_1.webp',2,'2025-01-06',NULL),
        ('short',1,'D:\旧保存先\1.png',2,'2025-01-01',NULL),
        ('match',1,'D:/表紙/works-1-12345678.webp',2,'2025-01-01',NULL),
        ('collision',1,'D:/表紙/works-2-12345678.webp',2,'2025-01-02',NULL),
        ('unicode',1,'D:/旧保存先/色々🌸%.png',2,'2025-01-01',NULL)"
    ).execute(&db.pool).await?;
    let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
        .set_db_path(db._temp_file.path().to_str().unwrap());

    super::embedded::migrations::runner().run(&mut config)?;

    let mut queue = db.sqlite_repository().image_queue();
    for (id, expected) in [
        ("作品_1", Some("recent")),
        ("別の作品_1", Some("other")),
        ("1", Some("short")),
        ("works-1-12345678", Some("match")),
        ("works-3-12345678", None),
        ("色々🌸%", Some("unicode")),
        ("色々🌸", None),
        ("品_1", None),
    ] {
        assert_eq!(
            queue.latest_thumbnail_url(id).await?.as_deref(),
            expected,
            "{id}"
        );
    }
    let plans = sqlx::query(&format!("EXPLAIN QUERY PLAN {LATEST_THUMBNAIL_URL}"))
        .bind(ImagePreprocess::ResizeForWidth400 as i32)
        .bind(ImageSrcType::Url as i32)
        .bind("/1.png")
        .bind("/1.webp")
        .fetch_all(&db.pool)
        .await?;
    let steps: Vec<&str> = plans.iter().map(|row| row.get(3)).collect();
    assert!(
        steps.iter().any(|step| step.contains("SEARCH")
            && step.contains("idx_save_image_queue_thumbnail_filename")),
        "{steps:?}"
    );
    Ok(())
}
