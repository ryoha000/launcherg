use super::TestDatabase;
use domain::native_host_log::{HostLogLevel, HostLogType};
use domain::repository::{native_host_log::NativeHostLogRepository, RepositoriesExt};

#[tokio::test]
async fn insert_logs_分割した画像処理ログを発生時刻と登録順で取得する() {
    let db = TestDatabase::new().await.unwrap();
    let mut logs = db.sqlite_repository().host_log();
    let started = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();
    logs.insert_logs(Vec::new()).await.unwrap();
    assert_eq!(logs.count_logs(None, None).await.unwrap(), 0);
    let rows = (0..501)
        .map(|i| domain::native_host_log::NewNativeHostLog {
            level: HostLogLevel::Info,
            r#type: HostLogType::ImageQueueItemStarted,
            message: format!("row-{i}"),
            created_at: started + chrono::Duration::milliseconds(i / 2),
        })
        .collect();
    logs.insert_logs(rows).await.unwrap();
    let page = logs
        .list_logs(
            501,
            0,
            Some(HostLogLevel::Info),
            Some(HostLogType::ImageQueueItemStarted),
            None,
        )
        .await
        .unwrap();
    assert_eq!(page.len(), 501);
    for (i, row) in (0..501).rev().zip(page) {
        assert_eq!(row.message, format!("row-{i}"));
        assert_eq!(
            row.created_at,
            started + chrono::Duration::milliseconds(i / 2)
        );
    }
}

#[tokio::test]
async fn find_message_絞り込みや新着ログに影響されず指定したidの全文を取得する(
) -> anyhow::Result<()> {
    let db = TestDatabase::new().await?;
    let mut logs = db.sqlite_repository().host_log();
    let body = format!("{}末尾", "日本語🌸\0".repeat(10_000));
    logs.insert_log(HostLogLevel::Info, HostLogType::ReceiveRequest, &body)
        .await?;
    let id = logs.list_logs(1, 0, None, None, None).await?[0].id.value;
    logs.insert_log(HostLogLevel::Error, HostLogType::Response, "新着")
        .await?;

    for (key, expected) in [(id, Some(body.as_str())), (-1, None)] {
        let result = logs.find_message(key).await?;
        assert_eq!(result.as_deref(), expected);
    }
    Ok(())
}

#[tokio::test]
async fn list_logs_文字数を指定した時だけ日本語や絵文字を文字境界で省略する() -> anyhow::Result<()>
{
    let db = TestDatabase::new().await?;
    let mut logs = db.sqlite_repository().host_log();
    let level = HostLogLevel::Info;
    let typ = HostLogType::ReceiveRequest;
    for prefix in [
        "作品🌸a".repeat(128),
        "作品🌸\0".repeat(128),
        "🌸".repeat(512),
    ] {
        let body = format!("{prefix}末尾");
        logs.insert_log(level, typ, &body).await?;

        for (chars, expected, truncated) in [
            (Some(512), prefix.as_str(), true),
            (Some(514), body.as_str(), false),
            (Some(0), "", true),
            (None, body.as_str(), false),
        ] {
            let page = logs.list_logs(1, 0, Some(level), Some(typ), chars).await?;
            assert_eq!(page.len(), 1, "preview_chars={chars:?}");
            assert_eq!(page[0].message, expected);
            assert_eq!(page[0].truncated, truncated);
            assert_eq!(
                logs.find_message(page[0].id.value).await?.as_deref(),
                Some(body.as_str())
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn native_host_log_normal_flows() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // insert
    {
        let mut r = repo.host_log();
        r.insert_log(HostLogLevel::Debug, HostLogType::Unknown, "hello")
            .await
            .unwrap();
    }

    // list
    {
        let mut r = repo.host_log();
        let rows = r.list_logs(10, 0, None, None, None).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].message, "hello");
    }

    // count
    {
        let mut r = repo.host_log();
        let cnt = r.count_logs(None, None).await.unwrap();
        assert_eq!(cnt, 1);
    }
}

#[tokio::test]
#[ignore = "task bench:tauri:logs で明示的に実行する"]
async fn bench_logs_十二万行の連携ログを絞り込んで総件数と直近のページを取得する(
) -> anyhow::Result<()> {
    use crate::sqliterepository::{driver::Db, sqliterepository::SqliteRepositories};
    use std::time::Instant;

    let dir = tempfile::tempdir()?;
    let db = Db::from_path(dir.path().join("logs.db3").to_str().unwrap()).await;
    let pool = db.pool_arc();
    let mut logs = SqliteRepositories::new_from_pool(pool.clone()).host_log();
    // 画像の開始・完了に、失敗と大きな購入同期メッセージを混在させる。
    let start = Instant::now();
    sqlx::query(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<120000)
         INSERT INTO native_messaging_host_logs(id,level,type,message,created_at)
         SELECT i, CASE WHEN i%199=0 THEN 3 ELSE 1 END,
            CASE WHEN i%199=0 THEN 22 WHEN i%10000=0 THEN 1 WHEN i%2=0 THEN 20 ELSE 21 END,
            CASE WHEN i%10000=0 THEN hex(zeroblob(262144)) ELSE printf('%0192d',i) END,
            datetime(1680000000+i/5,'unixepoch') FROM n",
    )
    .execute(&*pool)
    .await?;
    println!("insert_logs_120000={:?}", start.elapsed());
    struct Case {
        name: &'static str,
        level: Option<HostLogLevel>,
        typ: Option<HostLogType>,
        count: i64,
    }
    let cases = [
        Case {
            name: "recent",
            level: None,
            typ: None,
            count: 120_000,
        },
        Case {
            name: "error",
            level: Some(HostLogLevel::Error),
            typ: None,
            count: 120_000 / 199,
        },
        Case {
            name: "purchases",
            level: None,
            typ: Some(HostLogType::ReceiveDmmSyncGamesRequest),
            count: 12,
        },
        Case {
            name: "no_hits",
            level: Some(HostLogLevel::Error),
            typ: Some(HostLogType::ImageQueueItemSucceeded),
            count: 0,
        },
    ];
    for _ in 0..7 {
        for case in &cases {
            let start = Instant::now();
            let page = logs.list_logs(50, 0, case.level, case.typ, None).await?;
            let total = logs.count_logs(case.level, case.typ).await?;
            let elapsed = start.elapsed();
            assert_eq!(total, case.count, "{}", case.name);
            assert_eq!(page.len() as i64, case.count.min(50));
            assert!(page
                .windows(2)
                .all(|pair| pair[0].id.value > pair[1].id.value));
            println!("logs_{}={elapsed:?}", case.name);
            if case.name == "purchases" {
                let start = Instant::now();
                let previews = logs
                    .list_logs(50, 0, case.level, case.typ, Some(512))
                    .await?;
                let total = logs.count_logs(case.level, case.typ).await?;
                println!("logs_purchase_previews={:?}", start.elapsed());
                assert_eq!(total, 12);
                assert_eq!(previews.len(), 12);
                for (preview, row) in previews.iter().zip(&page) {
                    assert!(preview.truncated);
                    assert_eq!(preview.message, &row.message[..512]);
                    assert_eq!(preview.id.value, row.id.value);
                }
            }
        }
    }
    pool.close().await;
    Ok(())
}

#[tokio::test]
async fn migrate_v15_既存ログの件数と同時刻の順序を保ち条件を索引で集計する() -> anyhow::Result<()>
{
    use sqlx::Row;
    let db = TestDatabase::new_with_target(refinery::Target::Version(14)).await?;
    sqlx::query(
        "INSERT INTO native_messaging_host_logs(id,level,type,message,created_at) VALUES
        (1,3,22,'失敗1','2025-01-01 00:00:00'),
        (2,1,21,'完了','2025-01-02 00:00:00'),
        (3,3,22,'失敗2','2025-01-01 00:00:00'),
        (4,3,33,'通知エラー','2025-01-02 00:00:00')",
    )
    .execute(&db.pool)
    .await?;
    let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
        .set_db_path(db._temp_file.path().to_str().unwrap());

    super::embedded::migrations::runner().run(&mut config)?;

    let mut logs = db.sqlite_repository().host_log();
    let level = Some(HostLogLevel::Error);
    let typ = Some(HostLogType::ImageQueueItemFailed);
    for (level, typ, expected) in [
        (None, None, vec![4, 2, 3, 1]),
        (level, None, vec![4, 3, 1]),
        (None, typ, vec![3, 1]),
        (level, typ, vec![3, 1]),
    ] {
        let total = logs.count_logs(level, typ).await?;
        assert_eq!(total as usize, expected.len());
        for (offset, id) in expected.into_iter().enumerate() {
            let page = logs.list_logs(1, offset as i64, level, typ, None).await?;
            assert_eq!(page[0].id.value, id);
        }
    }
    let plan = sqlx::query(
        "EXPLAIN QUERY PLAN SELECT COUNT(*) FROM native_messaging_host_logs WHERE level=3 AND type=22"
    ).fetch_one(&db.pool).await?;
    let plan: &str = plan.get(3);
    assert!(
        plan.contains("COVERING INDEX idx_native_host_logs_time_filter"),
        "{plan}"
    );
    Ok(())
}
