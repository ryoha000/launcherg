use crate::interface::models::work_list::WorkListVm;
use domain::repository::save_image_queue::ImageSaveQueueRepository;
use domain::repository::{
    all_game_cache::AllGameCacheRepository, works::WorkRepository, RepositoriesExt,
};
use domain::service::save_path_resolver::SavePathResolver;
use infrastructure::{
    save_path_resolver::{DbSavePathResolver, StoragePathSettings, StoragePathSettingsStore},
    sqliterepository::{
        driver::Db,
        sqliterepository::{SqliteRepositories, SqliteRepositoryManager},
    },
};
use std::{sync::Arc, time::Instant};
use usecase::work_thumbnail::WorkThumbnailUseCase;

#[tokio::test]
#[ignore = "task bench:tauri:library で明示的に実行する"]
async fn bench_library_四万件のカタログと一万件の一覧() -> anyhow::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().to_string_lossy().into_owned();
    let resolver = Arc::new(DbSavePathResolver::new(
        root,
        Arc::new(StoragePathSettingsStore::new(StoragePathSettings::default())),
    ));
    let db = Db::from_path(temp.path().join("library.db3").to_str().unwrap()).await;
    let pool = db.pool_arc();
    let repos = SqliteRepositories::new_from_pool(pool.clone());
    let thumbnails = WorkThumbnailUseCase::new(
        Arc::new(SqliteRepositoryManager::new(pool.clone())),
        resolver.clone(),
    );
    for sql in [
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<40000)
         INSERT INTO all_game_caches(id, gamename, thumbnail_url)
         SELECT i, 'ゲームタイトル' || i, '' FROM n",
        "INSERT INTO works(id, title) SELECT 'work-' || id, gamename FROM all_game_caches WHERE id<=10000",
        "INSERT INTO dmm_works(store_id, category, subcategory, work_id) SELECT 'dmm-' || id, 'digital', 'pcgame', id FROM works",
        "INSERT INTO work_erogamescape_map(work_id, erogamescape_id) SELECT id, substr(id, 6) FROM works",
        "INSERT INTO erogamescape_information(id, gamename_ruby, sellday, is_nukige, brandname, brandname_ruby)
         SELECT erogamescape_id, 'げーむ' || erogamescape_id, '2025-05-01', 0, 'ブランド', 'ぶらんど' FROM work_erogamescape_map",
        "INSERT INTO work_download_paths(work_id, download_path) SELECT id, 'games/' || id FROM works",
    ] {
        sqlx::query(sql).execute(&*pool).await?;
    }

    for _ in 0..5 {
        let start = Instant::now();
        let games = repos.all_game_cache().get_all().await?;
        let loaded = start.elapsed();
        assert_eq!(games.len(), 40_000);

        let start = Instant::now();
        let rows = repos.work().list_entries().await?;
        let listed = start.elapsed();
        let start = Instant::now();
        let list = WorkListVm::from_list(rows, resolver.as_ref());
        let converted = start.elapsed();
        assert_eq!(list.items.len(), 10_000);
        let start = Instant::now();
        let json = serde_json::to_vec(&list)?;
        let serialized = start.elapsed();

        let start = Instant::now();
        assert_eq!(thumbnails.enqueue_missing_catalog_thumbnails().await?, 0);
        let checked = start.elapsed();
        println!("catalog={loaded:?} list={listed:?} paths_and_vm={converted:?} json={serialized:?} bytes={} missing={checked:?}", json.len());
    }
    let info_use_case = usecase::erogamescape::ErogamescapeUseCase::new(Arc::new(
        SqliteRepositoryManager::new(pool.clone()),
    ));
    for run in 0..5 {
        let records: Vec<_> = (1..=1000)
            .map(|id| {
                domain::erogamescape::NewErogamescapeInformation::new(
                    id,
                    format!("さくひん{id}"),
                    format!("ブランド{run}"),
                    "ぶらんど".into(),
                    "2025-01-01".into(),
                    false,
                )
            })
            .collect();
        let start = Instant::now();
        info_use_case.upsert_information_batch(records).await?;
        println!("upsert_info_1000={:?}", start.elapsed());
        let count: i32 =
            sqlx::query_scalar("SELECT COUNT(*) FROM erogamescape_information WHERE brandname = ?")
                .bind(format!("ブランド{run}"))
                .fetch_one(&*pool)
                .await?;
        assert_eq!(count, 1000);
    }

    // 画像が一部ダウンロード済みで、残りのうち半数が処理待ちの起動を再現する。
    sqlx::query("UPDATE all_game_caches SET thumbnail_url = 'https://example.invalid/' || id || '.jpg' WHERE id <= 10000")
        .execute(&*pool).await?;
    let directory = std::path::PathBuf::from(resolver.thumbnails_dir());
    assert!(directory.starts_with(temp.path()));
    std::fs::create_dir_all(&directory)?;
    let mut cover = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(400, 560).write_to(&mut cover, image::ImageOutputFormat::WebP)?;
    for i in 1..=2000 {
        std::fs::write(directory.join(format!("work-{i}.webp")), cover.get_ref())?;
    }
    let rows = repos.work().list_entries().await?;
    let start = Instant::now();
    let list = WorkListVm::from_list(rows, resolver.as_ref());
    let partial = start.elapsed();
    assert_eq!(
        list.items
            .iter()
            .filter(|w| w.thumbnail_location.is_some())
            .count(),
        2000
    );
    println!("paths_and_vm_2000_files={partial:?}");
    for _ in 0..5 {
        let start = Instant::now();
        assert_eq!(thumbnails.backfill_thumbnail_sizes().await?, 2000);
        println!("dimensions_2000={:?}", start.elapsed());
        let count: i32 = sqlx::query_scalar("SELECT COUNT(*) FROM work_thumbnails WHERE thumbnail_width = 400 AND thumbnail_height = 560")
            .fetch_one(&*pool).await?;
        assert_eq!(count, 2000);
        assert_eq!(thumbnails.backfill_thumbnail_sizes().await?, 0);
        sqlx::query("DELETE FROM work_thumbnails")
            .execute(&*pool)
            .await?;
    }
    for _ in 0..5 {
        sqlx::query("DELETE FROM save_image_queue")
            .execute(&*pool)
            .await?;
        let mut queue = repos.image_queue();
        let pairs = (2001..=6000)
            .map(|id| {
                (
                    format!("https://example.invalid/{id}.jpg"),
                    directory
                        .join(format!("work-{id}.webp"))
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .collect();
        queue.ensure_catalog_thumbnails(pairs).await?;
        let start = Instant::now();
        assert_eq!(thumbnails.enqueue_missing_catalog_thumbnails().await?, 8000);
        let mixed = start.elapsed();
        assert_eq!(queue.count(true).await?, 8000);
        let start = Instant::now();
        for _ in 0..100 {
            let page = queue.list(true, 50).await?;
            assert_eq!(page.len(), 50);
        }
        println!("mixed_8000={mixed:?} next50_x100={:?}", start.elapsed());
    }

    // URL修復が続く間は索引の再構築を避け、改名が混じった回だけ検索結果も更新する。
    let matcher = Arc::new(domain::game_matcher::Matcher::with_default_config(
        repos.all_game_cache().get_all().await?,
    ));
    let catalog = usecase::all_game_cache::AllGameCacheUseCase::with_matcher(
        Arc::new(SqliteRepositoryManager::new(pool.clone())),
        matcher.clone(),
    );
    for run in 0..6 {
        let records = (1..=500)
            .map(|id| {
                domain::all_game_cache::NewAllGameCacheOne::new(
                    id,
                    if run == 5 && id == 11 {
                        "更新後の作品名".into()
                    } else {
                        format!("ゲームタイトル{id}")
                    },
                    format!("https://example.invalid/{run}/{id}.jpg"),
                )
            })
            .collect();
        let start = Instant::now();
        catalog.update_all_game_cache(records).await?;
        println!("refresh_500={:?} renamed={}", start.elapsed(), run == 5);
        let changed = catalog.get(11).await?.unwrap();
        assert_eq!(
            changed.thumbnail_url,
            format!("https://example.invalid/{run}/11.jpg")
        );
        use domain::game_matcher::GameMatcher;
        assert_eq!(matcher.find_scan_candidates(&changed.gamename)[0].0.id, 11);
    }
    // さらに UUID を持つ三万件を追加する。登録順と表示順が異なる場合の読み出しも確認する。
    for sql in [
        "INSERT INTO works(id,title) SELECT printf('%08x-0000-4000-8000-%012d', (id*7919)%40000, id), gamename FROM all_game_caches WHERE id>10000",
        "INSERT INTO work_erogamescape_map(work_id,erogamescape_id) SELECT id, CAST(substr(id,-12) AS INTEGER) FROM works WHERE length(id)=36",
        "INSERT INTO dlsite_works(store_id,category,work_id) SELECT 'dl-' || erogamescape_id, 'game', work_id FROM work_erogamescape_map WHERE erogamescape_id>10000",
        "INSERT INTO erogamescape_information(id,gamename_ruby,sellday,is_nukige,brandname,brandname_ruby)
         SELECT erogamescape_id, 'げーむ' || erogamescape_id, '2024-05-06', 1, 'ブランド', 'ぶらんど' FROM work_erogamescape_map WHERE erogamescape_id>10000",
    ] {
        sqlx::query(sql).execute(&*pool).await?;
    }
    for _ in 0..3 {
        let start = Instant::now();
        let rows = repos.work().list_entries().await?;
        let listed = start.elapsed();
        let start = Instant::now();
        let list = WorkListVm::from_list(rows, resolver.as_ref());
        let converted = start.elapsed();
        assert_eq!(list.items.len(), 40_000);
        let start = Instant::now();
        let payload = serde_json::to_vec(&list)?;
        println!(
            "list_40000={listed:?} paths_and_vm={converted:?} json={:?} bytes={}",
            start.elapsed(),
            payload.len()
        );
        let item = serde_json::to_value(&list.items[0])?;
        assert_eq!(item.as_array().unwrap().len(), 20);
        assert_eq!(item[0].as_str().unwrap().len(), 36);
        assert!(item[6]["storeId"].as_str().unwrap().starts_with("dl-"));
        assert_eq!(item[9], "ブランド");
        assert_eq!(item[12], true);
        assert_eq!(item[3], false);
    }
    pool.close().await;
    // 新しい接続と書き込み済みのDBでも同じ件数を復元できることを確認する。
    let db = Db::from_path(temp.path().join("library.db3").to_str().unwrap()).await;
    let pool = db.pool_arc();
    let repos = SqliteRepositories::new_from_pool(pool.clone());
    let start = Instant::now();
    let rows = repos.work().list_entries().await?;
    println!("reopened_list_40000={:?}", start.elapsed());
    assert_eq!(rows.len(), 40_000);
    assert_eq!(repos.image_queue().count(true).await?, 8000);
    pool.close().await;
    Ok(())
}
