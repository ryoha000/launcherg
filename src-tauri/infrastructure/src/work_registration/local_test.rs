use std::sync::Arc;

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
