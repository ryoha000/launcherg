use std::{path::Path, sync::Arc};

use domain::{
    repository::{works::WorkRepository, RepositoriesExt},
    service::{save_path_resolver::SavePathResolver, work_registration::*},
    works::NewWork,
};

use super::WorkRegistrationServiceImpl;
use crate::{
    sqliterepository::{sqliterepository::SqliteRepositoryManager, tests::TestDatabase},
    windowsimpl::windows::Windows,
};

struct TestPaths(String);
impl SavePathResolver for TestPaths {
    fn root_dir(&self) -> String {
        self.0.clone()
    }
}

fn request(
    source: &str,
    title: &str,
    egs_id: Option<i32>,
    path: Option<RegisterWorkPath>,
) -> LocalWorkRegistrationRequest {
    LocalWorkRegistrationRequest {
        source_path: source.into(),
        egs_id,
        insert: WorkInsert {
            title: title.into(),
            path,
            egs_info: None,
            icon: None,
            thumbnail: None,
            parent_pack_dmm_key: None,
        },
    }
}

#[tokio::test]
async fn register_local_カタログなしで保存し再取り込みと別本体の推測衝突で既存を保持する() {
    for launch in ["none", "exe", "lnk"] {
        // Arrange: DB、ショートカット、画像の保存先をすべて隔離。
        let db = TestDatabase::new().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("game");
        std::fs::create_dir(&root).unwrap();
        let file = root.join(if launch == "lnk" {
            "game.lnk"
        } else {
            "game.exe"
        });
        std::fs::write(&file, b"fixture").unwrap();
        let file = file.display().to_string();
        let path = match launch {
            "exe" => Some(RegisterWorkPath::Exe { exe_path: file }),
            "lnk" => Some(RegisterWorkPath::Lnk { lnk_path: file }),
            _ => None,
        };
        let service = WorkRegistrationServiceImpl::new(
            Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone()))),
            Arc::new(TestPaths(dir.path().join("output").display().to_string())),
            Arc::new(Windows::new()),
        );
        let source = root.display().to_string();
        let req = request(&source, "未紐付けゲーム", None, path);

        // Act: 同一バッチと後日の再取り込みを通す。
        let results = service
            .register_local(vec![req.clone(), req])
            .await
            .unwrap();
        let id = results[0].work_id.clone();
        service
            .update_catalog(
                id.clone(),
                1,
                "ユーザーが修正した作品".into(),
                String::new(),
            )
            .await
            .unwrap();
        let before: Vec<(String, String, String)> =
            sqlx::query_as("SELECT id, title, updated_at FROM works")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        let repeated = service
            .register_local(vec![request(
                &source.to_uppercase(),
                "誤った推測",
                Some(2),
                None,
            )])
            .await
            .unwrap();
        let other = service
            .register_local(vec![request(
                &dir.path().join("other").display().to_string(),
                "別の本体",
                Some(1),
                None,
            )])
            .await
            .unwrap();

        // Assert: 再登録は同一ID、編集済みの名前・カタログ・起動先を保持。
        assert!(results[0].is_new_work);
        assert!(!results[1].is_new_work);
        assert_eq!(results[1].work_id, id);
        assert_eq!(repeated[0].work_id, id);
        assert!(!repeated[0].is_new_work);
        let after: Vec<(String, String, String)> =
            sqlx::query_as("SELECT id, title, updated_at FROM works WHERE id = ?")
                .bind(&id.value)
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(before, after);
        let maps: Vec<(String, i32)> = sqlx::query_as(
            "SELECT work_id, erogamescape_id FROM work_erogamescape_map WHERE work_id = ?",
        )
        .bind(&id.value)
        .fetch_all(&db.pool)
        .await
        .unwrap();
        assert_eq!(maps, vec![(id.value.clone(), 1)]);
        assert_ne!(other[0].work_id, id);
        assert_eq!(
            other[0].resolved_keys,
            vec![UniqueWorkKey::ErogamescapeId(1)]
        );
        let (links,): (i64,) = sqlx::query_as("SELECT count(*) FROM work_lnks WHERE work_id = ?")
            .bind(&id.value)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(links, if launch == "none" { 0 } else { 1 });
        let (installs,): (i64,) =
            sqlx::query_as("SELECT count(*) FROM work_installs WHERE work_id = ?")
                .bind(&id.value)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(installs, 1);
    }
}

#[tokio::test]
async fn update_catalog_作品idと起動先を保持し他作品のカタログは奪わない() {
    let db = TestDatabase::new().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let service = WorkRegistrationServiceImpl::new(
        Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone()))),
        Arc::new(TestPaths(dir.path().display().to_string())),
        Arc::new(Windows::new()),
    );
    let mut repo = db.sqlite_repository().work();
    let owner = repo.upsert(&NewWork::new("既存作品".into())).await.unwrap();
    repo.upsert_erogamescape_map(owner.clone(), 10)
        .await
        .unwrap();
    let result = service
        .register_local(vec![request(
            r"C:\games\local",
            "ローカル作品",
            None,
            Some(RegisterWorkPath::Lnk {
                lnk_path: "game.lnk".into(),
            }),
        )])
        .await
        .unwrap();
    let id = result[0].work_id.clone();
    let before: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT id, work_id, lnk_path FROM work_lnks")
            .fetch_all(&db.pool)
            .await
            .unwrap();

    service
        .update_catalog(id.clone(), 10, "同じ作品情報".into(), String::new())
        .await
        .unwrap();
    assert_eq!(
        repo.find_work_ids_by_erogamescape_ids(&[10])
            .await
            .unwrap()
            .len(),
        2
    );
    service
        .update_catalog(id.clone(), 11, "正しい作品".into(), String::new())
        .await
        .unwrap();
    service
        .update_catalog(id.clone(), 12, "再修正した作品".into(), String::new())
        .await
        .unwrap();

    let after: Vec<(i64, String, String)> =
        sqlx::query_as("SELECT id, work_id, lnk_path FROM work_lnks")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(before, after);
    assert_eq!(
        repo.find_by_title("再修正した作品")
            .await
            .unwrap()
            .unwrap()
            .id,
        id
    );
    assert_eq!(
        repo.find_work_ids_by_erogamescape_ids(&[10, 12])
            .await
            .unwrap()
            .len(),
        2
    );
    assert!(repo
        .find_work_ids_by_erogamescape_ids(&[11])
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn register_同じ作品情報を使う複数本体があってもストア同期は別登録で冪等に保存する() {
    for key in [
        UniqueWorkKey::Dmm {
            store_id: "store-game".into(),
            category: "pcgame".into(),
            subcategory: "game".into(),
        },
        UniqueWorkKey::Dlsite {
            store_id: "RJ000001".into(),
            category: "maniax".into(),
        },
    ] {
        // Arrange: 同じ作品情報に仮紐付けした2本のローカルゲーム。
        let db = TestDatabase::new().await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let service = WorkRegistrationServiceImpl::new(
            Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone()))),
            Arc::new(TestPaths(dir.path().display().to_string())),
            Arc::new(Windows::new()),
        );
        let local = service
            .register_local(vec![
                request(r"C:\games\one", "本体1", Some(1), None),
                request(r"C:\games\two", "本体2", Some(1), None),
            ])
            .await
            .unwrap();
        let store = WorkRegistrationRequest {
            keys: vec![key, UniqueWorkKey::ErogamescapeId(1)],
            insert: request("unused", "ストア作品", Some(1), None).insert,
        };

        // Act: 同じストア作品を2回同期。
        let first = service.register(vec![store.clone()]).await.unwrap();
        let second = service.register(vec![store]).await.unwrap();

        // Assert: 既存の本体を上書きせず、再同期でも作品は増えない。
        assert!(first[0].is_new_work);
        assert!(!second[0].is_new_work);
        assert_eq!(first[0].work_id, second[0].work_id);
        assert!(local.iter().all(|work| work.work_id != first[0].work_id));
        let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM works ORDER BY title")
            .fetch_all(&db.pool)
            .await
            .unwrap();
        assert_eq!(titles, vec!["ストア作品", "本体1", "本体2"]);
    }
}

#[tokio::test]
async fn register_登録順と同時実行によらず購入情報と起動先が一件にまとまる() {
    let title = "西園家のかくしゴト - The Secret Revealed by the Lens -";
    let store_keys = [
        UniqueWorkKey::Dmm {
            store_id: "clear_0050".into(),
            category: "digital".into(),
            subcategory: "pcgame".into(),
        },
        UniqueWorkKey::Dlsite {
            store_id: "VJ000001".into(),
            category: "pro".into(),
        },
    ];
    for key in store_keys {
        for order in ["store_first", "local_first", "concurrent"] {
            // Arrange
            let db = TestDatabase::new().await.unwrap();
            let dir = tempfile::tempdir().unwrap();
            let game = dir.path().join("西園家のかくしゴト");
            std::fs::create_dir(&game).unwrap();
            let link = game.join("game.lnk");
            std::fs::write(&link, b"fixture").unwrap();
            let service = WorkRegistrationServiceImpl::new(
                Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone()))),
                Arc::new(TestPaths(dir.path().to_string_lossy().into_owned())),
                Arc::new(Windows::new()),
            );
            let local = request(
                game.to_str().unwrap(),
                title,
                Some(41030),
                Some(RegisterWorkPath::Lnk {
                    lnk_path: link.to_string_lossy().into_owned(),
                }),
            );
            let store = WorkRegistrationRequest {
                keys: vec![key.clone(), UniqueWorkKey::ErogamescapeId(41030)],
                insert: request("unused", title, None, None).insert,
            };

            // Act
            let add_store = || service.register(vec![store.clone()]);
            let add_local = || service.register_local(vec![local.clone()]);
            let (store_result, local_result) = match order {
                "store_first" => (add_store().await, add_local().await),
                "local_first" => {
                    let local_result = add_local().await;
                    (add_store().await, local_result)
                }
                _ => tokio::join!(add_store(), add_local()),
            };
            let store_result = store_result.unwrap();
            let local_result = local_result.unwrap();

            // Assert
            let id = &local_result[0].work_id;
            assert_eq!(&store_result[0].work_id, id, "{order}");
            assert_ne!(store_result[0].is_new_work, local_result[0].is_new_work);
            for result in [add_store().await.unwrap(), add_local().await.unwrap()] {
                assert_eq!(&result[0].work_id, id);
                assert!(!result[0].is_new_work);
            }
            let details = db
                .sqlite_repository()
                .work()
                .find_details_by_work_id(id.clone())
                .await
                .unwrap()
                .unwrap();
            assert!(details.dmm.is_some() || details.dlsite.is_some());
            assert_eq!(details.original_path.as_deref(), link.to_str());
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM works")
                .fetch_one(&db.pool)
                .await
                .unwrap();
            assert_eq!(count, 1);

            let other = dir.path().join("別の保存先").join("西園家のかくしゴト");
            let second_local = service
                .register_local(vec![request(
                    other.to_str().unwrap(),
                    title,
                    Some(41030),
                    None,
                )])
                .await
                .unwrap();
            assert!(!second_local[0].is_new_work);
            assert_eq!(&second_local[0].work_id, id);
            let details_after = db
                .sqlite_repository()
                .work()
                .find_details_by_work_id(id.clone())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(details_after.original_path.as_deref(), link.to_str());
        }
    }
}

#[tokio::test]
async fn register_local_別名と別作品が混在しても一件ずつ登録した場合と同じ起動先を残す() {
    let dir = tempfile::tempdir().unwrap();
    let title = "カタログ照合テスト版";
    let mut requests = Vec::new();
    for (base, name, egs_id) in [
        ("z", title, 42),
        ("a", title, 42),
        ("z", title, 77),
        ("k", "ぜんぜん違う作品", 42),
        ("m", title, 42),
        ("w", "ぜんぜん違う作品", 42),
    ] {
        let folder = dir.path().join(base).join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let link = folder.join("game.lnk");
        std::fs::write(&link, b"fixture").unwrap();
        requests.push(request(
            folder.to_str().unwrap(),
            name,
            Some(egs_id),
            Some(RegisterWorkPath::Lnk {
                lnk_path: link.display().to_string(),
            }),
        ));
    }

    for chunk in [1, 2, requests.len()] {
        let db = TestDatabase::new().await.unwrap();
        let service = WorkRegistrationServiceImpl::new(
            Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone()))),
            Arc::new(TestPaths(dir.path().join("out").display().to_string())),
            Arc::new(Windows::new()),
        );
        let store = service
            .register(vec![WorkRegistrationRequest {
                keys: vec![
                    UniqueWorkKey::Dlsite {
                        store_id: "RJ000100".into(),
                        category: "pc".into(),
                    },
                    UniqueWorkKey::ErogamescapeId(42),
                ],
                insert: request("unused", title, None, None).insert,
            }])
            .await
            .unwrap();
        let mut results = Vec::new();
        for group in requests.chunks(chunk) {
            results.extend(service.register_local(group.to_vec()).await.unwrap());
        }
        let existing = &store[0].work_id;
        let other = &results[3].work_id;
        assert_ne!(existing, other);
        for (i, row) in results.iter().enumerate() {
            assert_eq!(
                &row.work_id,
                if i == 3 || i == 5 { other } else { existing }
            );
            assert_eq!(row.is_new_work, i == 3);
            assert_eq!(row.resolved_keys.is_empty(), i == 2);
        }
        let mut links: Vec<String> = sqlx::query_scalar("SELECT lnk_path FROM work_lnks")
            .fetch_all(&db.pool)
            .await
            .unwrap();
        links.sort();
        let expected = [3, 0].map(|index| {
            Path::new(&requests[index].source_path)
                .join("game.lnk")
                .display()
                .to_string()
        });
        assert_eq!(links, expected);
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM work_local_sources")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(count, 5);
    }
}

#[tokio::test]
#[ignore = "task bench:tauri:scan"]
async fn bench_scan_千件のローカル作品を一括登録し再取り込みする() {
    let dir = tempfile::tempdir().unwrap();
    let requests: Vec<_> = (1..=1000)
        .map(|id| {
            let title = format!("テスト作品 {id}");
            let file = dir.path().join(format!("{title}.lnk"));
            std::fs::write(&file, b"fixture").unwrap();
            let path = file.display().to_string();
            request(
                &path,
                &title,
                Some(id),
                Some(RegisterWorkPath::Lnk {
                    lnk_path: path.clone(),
                }),
            )
        })
        .collect();
    for _ in 0..5 {
        let db = TestDatabase::new().await.unwrap();
        let service = WorkRegistrationServiceImpl::new(
            Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone()))),
            Arc::new(TestPaths(dir.path().join("out").display().to_string())),
            Arc::new(Windows::new()),
        );
        let batch = requests.clone();
        let replay = batch.clone();
        let start = std::time::Instant::now();
        let added = service.register_local(batch).await.unwrap();
        let elapsed = start.elapsed();
        let start = std::time::Instant::now();
        let repeated = service.register_local(replay).await.unwrap();
        eprintln!(
            "scan_register_1000={elapsed:?} replay={:?}",
            start.elapsed()
        );

        assert_eq!(added.len(), 1000);
        assert_eq!(added.len(), repeated.len());
        for (first, second) in added.iter().zip(&repeated) {
            assert!(first.is_new_work && !second.is_new_work);
            assert_eq!(first.work_id, second.work_id);
        }
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM works w JOIN work_installs i ON w.id = i.work_id
             JOIN work_lnks l ON w.id = l.work_id JOIN work_erogamescape_map m ON w.id = m.work_id
             WHERE l.lnk_path = i.original_path",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(count, 1000);
    }
}
