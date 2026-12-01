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

#[tokio::test]
async fn migrate_v11_未連携dlsite補完と複数ローカル重複を統合する() {
    // Arrange
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("library_v11.db3");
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
        .set_target(Target::Version(10))
        .run(&mut config)
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS pending_work_registration_repairs")
        .execute(&pool)
        .await
        .unwrap();

    // カタログキャッシュに anemoi を登録
    sqlx::query(
        "INSERT INTO all_game_caches (id, gamename, thumbnail_url) VALUES (35435, 'anemoi', '')",
    )
    .execute(&pool)
    .await
    .unwrap();

    // 1. anemoi: ローカル(EGSあり) + DLsite(EGSなし)
    sqlx::query(
        "INSERT INTO works (id, title, created_at) VALUES
         ('anemoi_local', 'anemoi', '2026-10-24 05:25:10'),
         ('anemoi_dl', 'anemoi', '2026-10-24 06:11:47')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_erogamescape_map (work_id, erogamescape_id) VALUES ('anemoi_local', 35435)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_installs (work_id, install_at, original_path)
         VALUES ('anemoi_local', '2026-04-24', 'G:\\game\\key\\anemoi\\SiglusEngine.exe')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO dlsite_works (store_id, category, work_id)
         VALUES ('VJ01005513', 'soft', 'anemoi_dl')",
    )
    .execute(&pool)
    .await
    .unwrap();

    // 2. RIDDLE JOKER: 3件重複 (DMM+ローカル1件 + ローカル2件)
    sqlx::query(
        "INSERT INTO works (id, title, created_at) VALUES
         ('rj_main', 'RIDDLE JOKER', '2026-03-26 13:30:24'),
         ('rj_dup1', 'RIDDLE JOKER', '2026-11-08 03:26:32'),
         ('rj_dup2', 'RIDDLE JOKER', '2026-11-08 03:26:32')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_erogamescape_map (work_id, erogamescape_id) VALUES
         ('rj_main', 26189), ('rj_dup1', 26189), ('rj_dup2', 26189)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO dmm_works (store_id, category, subcategory, work_id)
         VALUES ('yuzu_0001', 'digital', 'pcgame', 'rj_main')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_installs (work_id, install_at, original_path) VALUES
         ('rj_main', '2021-02-16', 'G:\\game\\RIDDLE JOKER\\BootStrap.exe'),
         ('rj_dup1', '2026-11-08', 'G:\\game\\RIDDLE JOKER DL版データ(修正パッチ1.14a適用済み)\\RiddleJoker\\RiddleJoker.exe'),
         ('rj_dup2', '2026-11-08', 'G:\\game\\RIDDLE JOKER DL版データ(修正パッチ1.14a適用済み)\\startup.exe')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_local_sources (source_path, work_id) VALUES
         ('g:\\game\\riddle joker dl版データ(修正パッチ1.14a適用済み)\\riddlejoker', 'rj_dup1'),
         ('g:\\game\\riddle joker dl版データ(修正パッチ1.14a適用済み)\\startup.exe', 'rj_dup2')",
    )
    .execute(&pool)
    .await
    .unwrap();

    // 3. 極限痴●特異点NEO: 伏字付き DMM + ローカル
    sqlx::query(
        "INSERT INTO works (id, title) VALUES
         ('neo_dmm', '極限痴●特異点NEO'),
         ('neo_local', '極限痴漢特異点NEO')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_erogamescape_map (work_id, erogamescape_id) VALUES
         ('neo_dmm', 38143), ('neo_local', 38143)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO dmm_works (store_id, category, subcategory, work_id)
         VALUES ('astronauts_0025', 'digital', 'pcgame', 'neo_dmm')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO work_installs (work_id, install_at, original_path)
         VALUES ('neo_local', '2026-11-08', 'G:\\game\\Astronauts_Sirius\\極限痴漢特異点NEO\\ExtremeMolesterTerminusNEO.exe')",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    // Act
    let db = Db::from_path(path).await;
    let pool = db.pool_arc();

    // Assert
    let works: Vec<(String, String)> = sqlx::query_as("SELECT id, title FROM works ORDER BY id")
        .fetch_all(pool.as_ref())
        .await
        .unwrap();
    assert_eq!(
        works,
        vec![
            ("anemoi_local".into(), "anemoi".into()),
            ("neo_local".into(), "極限痴漢特異点NEO".into()),
            ("rj_main".into(), "RIDDLE JOKER".into()),
        ]
    );
    let dlsite_owner: String =
        sqlx::query_scalar("SELECT work_id FROM dlsite_works WHERE store_id = 'VJ01005513'")
            .fetch_one(pool.as_ref())
            .await
            .unwrap();
    assert_eq!(dlsite_owner, "anemoi_local");
    let rj_sources: i64 =
        sqlx::query_scalar("SELECT count(*) FROM work_local_sources WHERE work_id = 'rj_main'")
            .fetch_one(pool.as_ref())
            .await
            .unwrap();
    assert_eq!(rj_sources, 2);
    let violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(pool.as_ref())
        .await
        .unwrap();
    assert!(violations.is_empty());
    pool.close().await;
}
