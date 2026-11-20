use crate::sqliterepository::driver::Db;
use refinery::{
    config::{Config, ConfigDbType},
    Target,
};
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};

#[tokio::test]
async fn migrate_購入登録と起動できる登録を履歴ごと統合する() {
    // Arrange
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("library.db3");
    let path = database.to_str().unwrap();
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(&database)
            .create_if_missing(true),
    )
    .await
    .unwrap();
    let mut config = Config::new(ConfigDbType::Sqlite).set_db_path(path);
    super::embedded::migrations::runner()
        .set_target(Target::Version(9))
        .run(&mut config)
        .unwrap();
    for (local, store, egs_id, source) in [
        ("local", "store", 41030, r"G:\game\西園家のかくしゴト"),
        (
            "other_local",
            "other_store",
            41031,
            r"G:\game\西園家のかくしゴト2",
        ),
        (
            "memo_local",
            "memo_store",
            41032,
            r"H:\game\西園家のかくしゴト",
        ),
    ] {
        sqlx::query("INSERT INTO works (id, title) VALUES (?1, ?3), (?2, ?3)")
            .bind(local)
            .bind(store)
            .bind("西園家のかくしゴト - The Secret Revealed by the Lens -")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO work_erogamescape_map (work_id, erogamescape_id)
             VALUES (?1, ?3), (?2, ?3)",
        )
        .bind(local)
        .bind(store)
        .bind(egs_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO work_local_sources (work_id, source_path) VALUES (?1, ?2)")
            .bind(local)
            .bind(source)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO dmm_works (work_id, store_id, category, subcategory)
             VALUES (?1, ?1, 'digital', 'pcgame')",
        )
        .bind(store)
        .execute(&pool)
        .await
        .unwrap();
    }
    for sql in [
        "INSERT INTO work_lnks (work_id, lnk_path) VALUES ('local', 'game.lnk')",
        "INSERT INTO work_installs (work_id, install_at, original_path)
         VALUES ('local','2026-11-08','game.exe')",
        "INSERT INTO work_plays (work_id, last_play_at)
         VALUES ('local','2026-11-20'), ('store','2026-10-24')",
        "INSERT INTO work_likes (work_id, like_at) VALUES ('store','2026-10-24')",
        "INSERT INTO work_download_paths (work_id, download_path) VALUES ('store','download.zip')",
        "INSERT INTO work_parent_packs
         (work_id, parent_pack_store_id, parent_pack_category, parent_pack_subcategory)
         VALUES ('store','pack','digital','pcgame')",
        "INSERT INTO save_image_queue (src, src_type, dst_path, preprocess)
         VALUES ('https://example.invalid/image.jpg',1,?1,2)",
    ] {
        let mut query = sqlx::query(sql);
        if sql.contains("?1") {
            query = query.bind(
                root.path()
                    .join("thumbnails")
                    .join("store.png")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        query.execute(&pool).await.unwrap();
    }
    pool.close().await;
    let image_dir = root.path().join("game-icons");
    std::fs::create_dir(&image_dir).unwrap();
    std::fs::write(image_dir.join("store.png"), b"image fixture").unwrap();
    let memo_dir = root.path().join("game-memos").join("memo_store");
    std::fs::create_dir_all(&memo_dir).unwrap();
    std::fs::write(memo_dir.join("untitled.md"), "memo").unwrap();

    // Act: 初回起動と再起動を通す。
    for _ in 0..2 {
        let db = Db::from_path(path).await;
        let pool = db.pool_arc();

        // Assert
        let links: Vec<(String, String)> =
            sqlx::query_as("SELECT store_id, work_id FROM dmm_works ORDER BY store_id")
                .fetch_all(pool.as_ref())
                .await
                .unwrap();
        assert_eq!(
            links,
            [
                ("memo_store".into(), "memo_store".into()),
                ("other_store".into(), "other_store".into()),
                ("store".into(), "local".into()),
            ]
        );
        let surviving: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM works w
             JOIN work_lnks k ON k.work_id = w.id AND k.lnk_path = 'game.lnk'
             JOIN work_installs i ON i.work_id = w.id AND i.original_path = 'game.exe'
             JOIN work_plays p ON p.work_id = w.id AND p.last_play_at = '2026-11-20'
             JOIN work_likes l ON l.work_id = w.id AND l.like_at = '2026-10-24'
             JOIN work_download_paths d ON d.work_id = w.id AND d.download_path = 'download.zip'
             JOIN work_parent_packs a ON a.work_id = w.id AND a.parent_pack_store_id = 'pack'
             WHERE w.id = 'local' AND NOT EXISTS (SELECT 1 FROM works WHERE id = 'store')",
        )
        .fetch_one(pool.as_ref())
        .await
        .unwrap();
        assert_eq!(surviving, 1);
        let queued: Vec<String> = sqlx::query_scalar("SELECT dst_path FROM save_image_queue")
            .fetch_all(pool.as_ref())
            .await
            .unwrap();
        assert_eq!(queued.len(), 2);
        assert!(queued.iter().all(|path| path.ends_with("local.png")));
        let violations = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(pool.as_ref())
            .await
            .unwrap();
        assert!(violations.is_empty());
        pool.close().await;
    }
}
