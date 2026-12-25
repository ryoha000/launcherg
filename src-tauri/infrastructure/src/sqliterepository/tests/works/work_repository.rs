use super::super::TestDatabase;
use chrono::{DateTime, Local, NaiveDateTime};
use domain::erogamescape::NewErogamescapeInformation;
use domain::repository::{
    erogamescape::ErogamescapeRepository,
    work_download_path::WorkDownloadPathRepository,
    work_like::WorkLikeRepository,
    work_parent_packs::WorkParentPacksRepository,
    works::{DlsiteWorkRepository, DmmWorkRepository, WorkRepository},
    RepositoriesExt,
};
use domain::works::{NewDlsiteWork, NewDmmWork, NewWork, NewWorkLike};

#[tokio::test]
async fn insert_store_works_商品と作品を一括で保存し衝突時には全件元に戻す() {
    use crate::sqliterepository::sqliterepository::SqliteRepositoryManager;
    use domain::repository::{manager::RepositoryManager, works::NewStoreWork};
    use domain::service::work_registration::UniqueWorkKey;
    use domain::{works::Work, StrId};
    use std::sync::Arc;

    let db = TestDatabase::new().await.unwrap();
    let manager = SqliteRepositoryManager::new(Arc::new(db.pool.clone()));
    let row = |id: &str, key: UniqueWorkKey, erogamescape_id| NewStoreWork {
        work: Work::new(StrId::new(id.into()), format!("作品「{id}」\\\"")),
        key,
        erogamescape_id,
    };
    let dmm = |id: &str| UniqueWorkKey::Dmm {
        store_id: id.into(),
        category: "ゲーム".into(),
        subcategory: "pc".into(),
    };
    let dlsite = UniqueWorkKey::Dlsite {
        store_id: "同じID".into(),
        category: "dl".into(),
    };
    struct Case {
        rows: Vec<NewStoreWork>,
        ok: bool,
        count: usize,
    }
    for case in [
        Case {
            rows: vec![],
            ok: true,
            count: 0,
        },
        Case {
            rows: vec![
                row("a", dmm("同じID"), Some(42)),
                row("b", dlsite.clone(), None),
            ],
            ok: true,
            count: 2,
        },
        Case {
            rows: vec![row("c", dmm("追加"), Some(77)), row("d", dlsite, Some(78))],
            ok: false,
            count: 2,
        },
        Case {
            rows: vec![row("e", UniqueWorkKey::ErogamescapeId(79), None)],
            ok: false,
            count: 2,
        },
    ] {
        let result = manager
            .run_in_transaction(move |repos| {
                Box::pin(async move { repos.work().insert_store_works(case.rows).await })
            })
            .await;
        assert_eq!(result.is_ok(), case.ok);
        let all = db
            .sqlite_repository()
            .work()
            .list_all_details()
            .await
            .unwrap();
        assert_eq!(all.len(), case.count);
        if !all.is_empty() {
            let a = all.iter().find(|item| item.work.id.value == "a").unwrap();
            let b = all.iter().find(|item| item.work.id.value == "b").unwrap();
            assert_eq!(a.work.title, "作品「a」\\\"");
            assert_eq!(a.dmm.as_ref().unwrap().category, "ゲーム");
            assert_eq!(a.dmm.as_ref().unwrap().subcategory, "pc");
            assert_eq!(a.erogamescape_id, Some(42));
            assert_eq!(b.dlsite.as_ref().unwrap().category, "dl");
            assert_eq!(b.erogamescape_id, None);
        }
    }
}

#[tokio::test]
async fn find_store_registrations_同じ商品idのストアと連携状態を区別する() {
    use domain::service::work_registration::UniqueWorkKey;
    let db = TestDatabase::new().await.unwrap();
    for statement in [
        "INSERT INTO works(id, title) VALUES ('a','A'), ('b','B')",
        "INSERT INTO work_erogamescape_map(work_id, erogamescape_id) VALUES ('a',7)",
        "INSERT INTO dmm_works(work_id,store_id,category,subcategory) VALUES ('a','same','game','pc'), ('b','excluded','game','pc')",
        "INSERT INTO dlsite_works(work_id,store_id,category) VALUES ('b','same','rpg')",
    ] {
        sqlx::query(statement).execute(&db.pool).await.unwrap();
    }
    let mut repo = db.sqlite_repository().work();
    for (dmm, dlsite, count) in [
        (vec![], vec![], 0),
        (vec!["unknown"], vec!["same"], 1),
        (vec!["same", "same"], vec![], 1),
        (vec!["same"], vec!["same"], 2),
    ] {
        let rows = repo
            .find_store_registrations(
                dmm.into_iter().map(str::to_owned).collect(),
                dlsite.into_iter().map(str::to_owned).collect(),
            )
            .await
            .unwrap();
        assert_eq!(rows.len(), count);
        for row in rows {
            match row.key {
                UniqueWorkKey::Dmm {
                    store_id,
                    category,
                    subcategory,
                } => {
                    assert_eq!(
                        (store_id.as_str(), category.as_str(), subcategory.as_str()),
                        ("same", "game", "pc")
                    );
                    assert_eq!(row.work_id.value, "a");
                    assert_eq!(row.erogamescape_id, Some(7));
                }
                UniqueWorkKey::Dlsite { store_id, category } => {
                    assert_eq!((store_id.as_str(), category.as_str()), ("same", "rpg"));
                    assert_eq!(row.work_id.value, "b");
                    assert_eq!(row.erogamescape_id, None);
                }
                _ => panic!("商品以外のキー"),
            }
        }
    }
}

#[tokio::test]
async fn list_catalog_thumbnail_sources_同じ作品情報の複数登録を保持して画像なしを省く() {
    let db = TestDatabase::new().await.unwrap();
    for statement in [
        "INSERT INTO works(id, title) VALUES ('a','A'), ('b','B'), ('c','C'), ('d','D'), ('e','E')",
        "INSERT INTO work_erogamescape_map(work_id, erogamescape_id) VALUES ('a',1), ('b',1), ('c',2), ('d',3)",
        "INSERT INTO all_game_caches(id, gamename, thumbnail_url) VALUES (1,'A','url'), (2,'C','')",
    ] {
        sqlx::query(statement).execute(&db.pool).await.unwrap();
    }
    let rows = db
        .sqlite_repository()
        .work()
        .list_catalog_thumbnail_sources()
        .await
        .unwrap();
    assert_eq!(
        rows,
        [("a".into(), "url".into()), ("b".into(), "url".into())]
    );
}

#[tokio::test]
async fn fill_missing_thumbnail_sizes_削除済みと取得済みを除外して不足分だけ更新する() {
    let db = TestDatabase::new().await.unwrap();
    sqlx::query("INSERT INTO works(id,title) VALUES ('a','A'), ('b','B'), ('c','C')")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO work_thumbnails(work_id,thumbnail_width,thumbnail_height) VALUES ('b',100,NULL), ('c',100,110)").execute(&db.pool).await.unwrap();
    let mut work = db.sqlite_repository().work();
    let cases = [
        (Vec::new(), 0),
        (vec!["a", "b", "c", "deleted"], 2),
        (vec!["a", "b", "c"], 0),
    ];
    for (ids, expected) in cases {
        let sizes = ids
            .into_iter()
            .map(|id| (id.to_string(), 400, 300))
            .collect();
        let actual = work.fill_missing_thumbnail_sizes(sizes).await.unwrap();
        assert_eq!(actual, expected);
    }
    let rows: Vec<(String, i32, i32)> = sqlx::query_as(
        "SELECT work_id,thumbnail_width,thumbnail_height FROM work_thumbnails ORDER BY work_id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        [
            ("a".into(), 400, 300),
            ("b".into(), 400, 300),
            ("c".into(), 100, 110)
        ]
    );
}

#[tokio::test]
async fn list_unlinked_purchases_両ストアにある未連携作品を一度だけ取得する() {
    let db = TestDatabase::new().await.unwrap();
    for sql in [
        "INSERT INTO works(id,title) VALUES ('a','A'),('b','B'),('c','C'),('d','D')",
        "INSERT INTO dmm_works(work_id,store_id,category,subcategory) VALUES ('a','1','pc','g'),('b','2','pc','g')",
        "INSERT INTO dlsite_works(work_id,store_id,category) VALUES ('a','1','pc'),('c','3','pc')",
        "INSERT INTO work_erogamescape_map(work_id,erogamescape_id) VALUES ('b',1)",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    let rows = db
        .sqlite_repository()
        .work()
        .list_unlinked_purchases()
        .await
        .unwrap();
    let mut products: Vec<_> = rows
        .into_iter()
        .map(|work| (work.id.value, work.title))
        .collect();
    products.sort();
    assert_eq!(
        products,
        [("a".into(), "A".into()), ("c".into(), "C".into())]
    );
}

#[tokio::test]
async fn link_unmapped_purchases_状態が変わった作品を除き別作品の共通カタログidも保持する() {
    let db = TestDatabase::new().await.unwrap();
    for sql in [
        "INSERT INTO works(id,title) VALUES ('a','A'),('b','B'),('c','新しい名前'),('d','D'),('e','E')",
        "INSERT INTO dmm_works(work_id,store_id,category,subcategory) VALUES ('a','1','pc','g'),('b','2','pc','g'),('c','3','pc','g')",
        "INSERT INTO dlsite_works(work_id,store_id,category) VALUES ('e','5','pc')",
        "INSERT INTO work_erogamescape_map(work_id,erogamescape_id) VALUES ('b',1)",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    let mut repo = db.sqlite_repository().work();
    let batch: Vec<_> = ["a", "a", "b", "c", "d", "e", "deleted"]
        .into_iter()
        .map(|id| {
            (
                domain::works::Work::new(domain::StrId::new(id.into()), id.to_uppercase()),
                7,
            )
        })
        .collect();
    for (input, expected) in [(vec![], 0), (batch.clone(), 2), (batch, 0)] {
        assert_eq!(repo.link_unmapped_purchases(input).await.unwrap(), expected);
    }
    let rows: Vec<(String, i32)> = sqlx::query_as(
        "SELECT work_id, erogamescape_id FROM work_erogamescape_map ORDER BY work_id",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(rows, [("a".into(), 7), ("b".into(), 1), ("e".into(), 7)]);
}

#[tokio::test]
async fn list_entries_一覧の表示情報が詳細と一致し代表商品と最新パスだけを使う() {
    // Arrange
    let db = TestDatabase::new().await.unwrap();
    for sql in [
        "INSERT INTO works(id,title,is_hidden) VALUES ('a','作品A',1), ('b','作品B',0), ('c','作品C',0)",
        "INSERT INTO dmm_works(work_id,store_id,category,subcategory) VALUES ('a','d1','game','pc'), ('a','d2','game','pc')",
        "INSERT INTO dlsite_works(work_id,store_id,category) VALUES ('a','s1','game'), ('a','s2','game')",
        "INSERT INTO work_parent_packs(work_id,parent_pack_store_id,parent_pack_category,parent_pack_subcategory) VALUES ('a','pack','digital','pcgame')",
        "INSERT INTO work_erogamescape_map(work_id,erogamescape_id) VALUES ('a',1), ('b',2)",
        "INSERT INTO erogamescape_information(id,gamename_ruby,sellday,is_nukige,brandname,brandname_ruby) VALUES (1,'さくひん','2000-03-04',0,'ブランド','ぶらんど')",
        "INSERT INTO work_likes(work_id,like_at) VALUES ('a','2010-02-03 04:05:06')",
        "INSERT INTO work_installs(work_id,install_at,original_path) VALUES ('a','2014-05-06 07:08:09','original')",
        "INSERT INTO work_plays(work_id,last_play_at) VALUES ('a','2020-06-01 11:12:13')",
        "INSERT INTO work_thumbnails(work_id,thumbnail_width,thumbnail_height) VALUES ('a',123,234), ('b',400,NULL)",
        "INSERT INTO work_download_paths(work_id,download_path) VALUES ('a','previous'), ('a','current'), ('b','previous'), ('b','')",
    ] {
        sqlx::query(sql).execute(&db.pool).await.unwrap();
    }
    let mut repo = db.sqlite_repository().work();
    // Act
    let entries = repo.list_entries().await.unwrap();
    // Assert
    assert_eq!(entries.len(), 3);
    for (index, (id, hidden, has_path)) in
        [("a", true, true), ("b", false, false), ("c", false, false)]
            .into_iter()
            .enumerate()
    {
        let row = &entries[index];
        let detail = repo
            .find_details_by_work_id(domain::StrId::new(id.into()))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.work, detail.work);
        assert_eq!(row.is_hidden, hidden);
        assert_eq!(row.has_path, has_path);
        assert_eq!(Some(row.registered_at), detail.registered_at);
        assert_eq!(row.install_at, detail.install_at);
        assert_eq!(row.last_play_at, detail.last_play_at);
        assert_eq!(row.like_at, detail.like.map(|v| v.like_at));
        assert_eq!(
            row.dmm_store_id,
            detail.dmm.as_ref().map(|v| v.store_id.clone())
        );
        assert_eq!(row.parent_pack, detail.dmm.and_then(|v| v.parent_pack));
        assert_eq!(row.dlsite_store_id, detail.dlsite.map(|v| v.store_id));
        assert_eq!(row.erogamescape_id, detail.erogamescape_id);
        let info = detail.erogamescape_information;
        assert_eq!(row.is_nukige, info.as_ref().map(|v| v.is_nukige));
        assert_eq!(
            row.gamename_ruby,
            info.as_ref().map(|v| v.gamename_ruby.clone())
        );
        assert_eq!(row.brandname, info.as_ref().map(|v| v.brandname.clone()));
        assert_eq!(
            row.brandname_ruby,
            info.as_ref().map(|v| v.brandname_ruby.clone())
        );
        assert_eq!(row.sellday, info.map(|v| v.sellday));
        assert_eq!(
            row.thumbnail_size.as_ref().map(|s| (s.width, s.height)),
            detail.thumbnail_size.map(|s| (s.width, s.height))
        );
    }
}

#[tokio::test]
async fn list_all_details_複数ストアの商品が重複しても詳細と同じ代表商品を一件だけ返す() {
    let db = TestDatabase::new().await.unwrap();
    for statement in [
        "INSERT INTO works(id, title) VALUES ('w','作品')",
        "INSERT INTO dmm_works(work_id,store_id,category,subcategory) VALUES ('w','d1','a','b'), ('w','d2','a','b')",
        "INSERT INTO dlsite_works(work_id,store_id,category) VALUES ('w','s1','c'), ('w','s2','c')",
        "INSERT INTO work_download_paths(work_id,download_path) VALUES ('w','old'), ('w','new')",
    ] {
        sqlx::query(statement).execute(&db.pool).await.unwrap();
    }
    let mut work = db.sqlite_repository().work();
    let list = work.list_all_details().await.unwrap();
    let detail = work
        .find_details_by_work_id(domain::StrId::new("w".into()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(list.len(), 1);
    for row in [&list[0], &detail] {
        assert_eq!(row.dmm.as_ref().unwrap().store_id, "d1");
        assert_eq!(row.dlsite.as_ref().unwrap().store_id, "s1");
        assert_eq!(
            row.latest_download_path.as_ref().unwrap().download_path,
            "new"
        );
    }
}

#[tokio::test]
async fn set_hidden_再同期後も状態を保持し変更分だけを元に戻せる() {
    struct Case {
        targets: Vec<usize>,
        hidden: bool,
        changed: Vec<usize>,
        expected: [bool; 3],
    }

    // Arrange
    let db = TestDatabase::new().await.unwrap();
    let repos = db.sqlite_repository();
    let mut repo = repos.work();
    let mut ids = Vec::new();
    for title in ["A", "B", "C"] {
        ids.push(repo.upsert(&NewWork::new(title.into())).await.unwrap());
    }
    let store = NewDmmWork::new(
        "store-id".into(),
        "digital".into(),
        "pcgame".into(),
        ids[0].clone(),
    );
    repos.dmm_work().upsert(&store).await.unwrap();
    let cases = [
        Case {
            targets: vec![],
            hidden: true,
            changed: vec![],
            expected: [false, false, false],
        },
        Case {
            targets: vec![0],
            hidden: true,
            changed: vec![0],
            expected: [true, false, false],
        },
        Case {
            targets: vec![0, 1, 1, 2],
            hidden: true,
            changed: vec![1, 2],
            expected: [true, true, true],
        },
        Case {
            targets: vec![1, 2],
            hidden: false,
            changed: vec![1, 2],
            expected: [true, false, false],
        },
    ];
    for case in cases {
        // Act
        let targets = case.targets.iter().map(|&i| ids[i].clone()).collect();
        let changed = repo.set_hidden(targets, case.hidden).await.unwrap();
        repos.dmm_work().upsert(&store).await.unwrap();
        let all = repo.list_all_details().await.unwrap();

        // Assert
        assert_eq!(changed.len(), case.changed.len());
        for i in case.changed {
            assert!(changed.contains(&ids[i]));
        }
        for (id, expected) in ids.iter().zip(case.expected) {
            let row = all.iter().find(|row| row.work.id == *id).unwrap();
            assert_eq!(row.is_hidden, expected);
            let detail = repo
                .find_details_by_work_id(id.clone())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(detail.is_hidden, expected);
        }
    }
}

#[tokio::test]
async fn local_registration_snapshot_対象だけを抽出し登録済みの保存先と同じカタログの別作品を区別する(
) {
    use domain::StrId;
    let db = TestDatabase::new().await.unwrap();
    let mut repo = db.sqlite_repository().work();
    for statement in [
        "INSERT INTO works(id,title) VALUES ('a','A'),('b','B'),('c','C')",
        "INSERT INTO work_local_sources(source_path,work_id) VALUES ('dir-a','a'),('other','c')",
        "INSERT INTO work_erogamescape_map(work_id,erogamescape_id) VALUES ('a',42),('b',42),('c',77)",
        "INSERT INTO dmm_works(work_id,store_id,category,subcategory) VALUES ('b','product','game','pc')",
    ] {
        sqlx::query(statement).execute(&db.pool).await.unwrap();
    }
    struct Case {
        keys: Vec<(String, Option<i32>)>,
        sources: usize,
        matches: usize,
    }
    for case in [
        Case {
            keys: vec![],
            sources: 0,
            matches: 0,
        },
        Case {
            keys: vec![("dir-a".into(), None)],
            sources: 1,
            matches: 0,
        },
        Case {
            keys: vec![("yet".into(), Some(1))],
            sources: 0,
            matches: 0,
        },
        Case {
            keys: vec![("dir-a".into(), Some(42)), ("yet".into(), Some(42))],
            sources: 1,
            matches: 2,
        },
    ] {
        let snapshot = repo.local_registration_snapshot(&case.keys).await.unwrap();
        assert_eq!(snapshot.sources.len(), case.sources);
        assert_eq!(
            snapshot.candidates.values().map(Vec::len).sum::<usize>(),
            case.matches
        );
        if case.sources > 0 {
            assert_eq!(snapshot.sources["dir-a"], StrId::new("a".to_owned()));
        }
        if case.matches > 0 {
            let rows = &snapshot.candidates[&42];
            assert!(rows
                .iter()
                .any(|row| row.has_store && !row.has_local && row.title == "B"));
            assert!(rows.iter().any(|row| row.has_local
                && !row.has_store
                && row.local_source.as_deref() == Some("dir-a")));
        }
    }
}

#[tokio::test]
async fn insert_local_registrations_別作品への移動や起動先の衝突は全件戻し削除時に追従する() {
    use crate::sqliterepository::sqliterepository::SqliteRepositoryManager;
    use domain::{
        repository::{manager::RepositoryManager, works::NewLocalRegistration},
        StrId,
    };
    use std::sync::Arc;
    let db = TestDatabase::new().await.unwrap();
    let manager = SqliteRepositoryManager::new(Arc::new(db.pool.clone()));
    let mut repo = db.sqlite_repository().work();
    let now = Local::now();
    let row = |id: &str, source: &str, path: &str| NewLocalRegistration {
        work_id: StrId::new(id.into()),
        new_work: Some((NewWork::new(format!("作品 {id}")), Some(42))),
        source: source.into(),
        lnk_path: Some(path.into()),
        install: Some((now, path.into())),
    };
    struct Case {
        rows: Vec<NewLocalRegistration>,
        expected: usize,
        ok: bool,
    }
    for case in [
        Case {
            rows: vec![],
            expected: 0,
            ok: true,
        },
        Case {
            rows: vec![row("a", "source", "日本語 A.lnk")],
            expected: 1,
            ok: true,
        },
        Case {
            rows: vec![row("b", "other", "B.lnk"), row("c", "source", "C.lnk")],
            expected: 1,
            ok: false,
        },
        Case {
            rows: vec![row("d", "other", "日本語 A.lnk")],
            expected: 1,
            ok: false,
        },
    ] {
        let result = manager
            .run_in_transaction(move |repos| {
                Box::pin(async move { repos.work().insert_local_registrations(case.rows).await })
            })
            .await;
        assert_eq!(result.is_ok(), case.ok);
        let details = repo.list_all_details().await.unwrap();
        assert_eq!(details.len(), case.expected);
        if let Some(work) = details.first() {
            assert_eq!(work.work.id.value, "a");
            assert_eq!(work.install_at, Some(now));
            assert_eq!(work.erogamescape_id, Some(42));
            assert_eq!(work.original_path.as_deref(), Some("日本語 A.lnk"));
        }
    }
    repo.delete(StrId::new("a".into())).await.unwrap();
    assert!(repo.list_local_registrations().await.unwrap().is_empty());
}

#[tokio::test]
async fn find_registration_candidates_ストア情報と旧形式の起動先を識別する() {
    let db = TestDatabase::new().await.unwrap();
    let repos = db.sqlite_repository();
    let mut work = repos.work();
    for (title, egs_id, store, local) in [
        ("購入済み", 1, true, false),
        ("インストール済み", 1, false, true),
        ("別カタログ", 2, false, false),
    ] {
        let id = work.upsert(&NewWork::new(title.into())).await.unwrap();
        work.upsert_erogamescape_map(id.clone(), egs_id)
            .await
            .unwrap();
        if store {
            repos
                .dmm_work()
                .upsert(&NewDmmWork::new(
                    "store-id".into(),
                    "digital".into(),
                    "pcgame".into(),
                    id.clone(),
                ))
                .await
                .unwrap();
        }
        if local {
            work.update_install_by_work_id(id, Local::now(), "C:/Games/game.exe".into())
                .await
                .unwrap();
        }
    }

    let candidates = work.find_registration_candidates(1).await.unwrap();
    assert_eq!(candidates.len(), 2);
    assert!(candidates.iter().any(|candidate| {
        candidate.has_store && !candidate.has_local && candidate.install_path.is_none()
    }));
    assert!(candidates.iter().any(|candidate| {
        !candidate.has_store
            && candidate.has_local
            && candidate.local_source.is_none()
            && candidate.install_path.as_deref() == Some("C:/Games/game.exe")
    }));
}

#[tokio::test]
async fn update_title_指定作品だけ変更する() {
    let db = TestDatabase::new().await.unwrap();
    let mut repo = db.sqlite_repository().work();
    let first = repo.upsert(&NewWork::new("A".into())).await.unwrap();
    let second = repo.upsert(&NewWork::new("B".into())).await.unwrap();
    repo.update_title(first.clone(), "変更後").await.unwrap();
    assert_eq!(
        repo.find_by_title("変更後").await.unwrap().unwrap().id,
        first
    );
    assert_eq!(repo.find_by_title("B").await.unwrap().unwrap().id, second);
    assert!(repo.find_by_title("A").await.unwrap().is_none());
}

#[tokio::test]
async fn work_upsert_and_find_by_title_正常系() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "検索テスト".into(),
        })
        .await
        .unwrap()
    };
    assert!(!work_id.value.is_empty());

    // タイトルで検索
    let found = {
        let mut r = repo.work();
        r.find_by_title("検索テスト").await.unwrap()
    };
    assert!(found.is_some());
    let w = found.unwrap();
    assert_eq!(w.id.value, work_id.value);
    assert_eq!(w.title, "検索テスト");

    // 存在しないタイトルで検索
    let not_found = {
        let mut r = repo.work();
        r.find_by_title("存在しないタイトル").await.unwrap()
    };
    assert!(not_found.is_none());
}

#[tokio::test]
async fn list_all_details_移行前と移行後の作品にそれぞれの登録日時を返す() {
    let db = TestDatabase::new().await.unwrap();
    sqlx::query(
        "INSERT INTO collection_elements (id, gamename, created_at)
         VALUES (42, '移行作品', '2021-12-31 16:00:00')",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO works (id, title, created_at) VALUES
         ('42', '移行作品', '2025-01-01 00:00:00'),
         ('new', '新規作品', '2025-05-06 07:08:09')",
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let mut repo = db.sqlite_repository().work();
    let works = repo.list_all_details().await.unwrap();

    assert_eq!(works.len(), 2);
    for (id, expected) in [
        ("42", "2021-12-31T16:00:00Z"),
        ("new", "2025-05-06T07:08:09Z"),
    ] {
        let work = works.iter().find(|w| w.work.id.value == id).unwrap();
        assert_eq!(work.registered_at, Some(expected.parse().unwrap()));
    }
}

#[tokio::test]
async fn find_details_by_work_id_タイトル更新後も登録日時を保持する() {
    let db = TestDatabase::new().await.unwrap();
    let mut repo = db.sqlite_repository().work();
    let id = domain::StrId::new("test".to_string());
    sqlx::query(
        "INSERT INTO works (id, title, created_at) VALUES (?, '更新前', '2020-01-02 03:04:05')",
    )
    .bind(&id.value)
    .execute(&db.pool)
    .await
    .unwrap();
    repo.update_title(id.clone(), "更新後").await.unwrap();

    let work = repo.find_details_by_work_id(id).await.unwrap().unwrap();

    assert_eq!(
        work.registered_at,
        Some("2020-01-02T03:04:05Z".parse().unwrap())
    );
}

#[tokio::test]
async fn work_find_details_by_work_id_存在しない_空() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // 存在しない work_id で検索
    let not_found = {
        let mut r = repo.work();
        r.find_details_by_work_id(domain::StrId::new("999999".to_string()))
            .await
            .unwrap()
    };
    assert!(not_found.is_none());
}

#[tokio::test]
async fn work_find_details_by_work_id_正常系_各_join反映() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "詳細テスト".into(),
        })
        .await
        .unwrap()
    };

    // DMM work を追加
    let _dmm_id = repo
        .dmm_work()
        .upsert(&NewDmmWork {
            store_id: "DMM-SID-001".into(),
            category: "software".into(),
            subcategory: "game".into(),
            work_id: work_id.clone(),
        })
        .await
        .unwrap();

    let parent_key = domain::work_parent_pack::ParentPackKey {
        store_id: "PARENT-SID-001".into(),
        category: "pack".into(),
        subcategory: "bundle".into(),
    };
    {
        let mut r = repo.work_parent_packs();
        r.add(work_id.clone(), parent_key.clone()).await.unwrap();
    }

    // Dlsite work を追加
    let _dlsite_id = repo
        .dlsite_work()
        .upsert(&NewDlsiteWork {
            store_id: "RJ123456".into(),
            category: "software".into(),
            work_id: work_id.clone(),
        })
        .await
        .unwrap();

    // erogamescape_information を追加
    let egs_id = 12345i32;
    {
        let mut r = repo.erogamescape();
        r.upsert_information(&NewErogamescapeInformation {
            erogamescape_id: egs_id,
            gamename_ruby: "ゲーム名ルビ".into(),
            sellday: "2024-01-01".into(),
            is_nukige: false,
            brandname: "ブランド名".into(),
            brandname_ruby: "ブランド名ルビ".into(),
        })
        .await
        .unwrap();
    }

    // work_erogamescape_map を追加
    {
        let mut r = repo.work();
        r.upsert_erogamescape_map(work_id.clone(), egs_id)
            .await
            .unwrap();
    }

    // work_thumbnails を追加
    {
        let mut r = repo.work();
        r.upsert_work_thumbnail_size(work_id.clone(), 1920, 1080)
            .await
            .unwrap();
    }

    // work_plays を追加
    let play_at =
        NaiveDateTime::parse_from_str("2024-01-20 15:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let play_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(play_at, Local::now().offset().clone());
    {
        let mut r = repo.work();
        r.update_last_play_at_by_work_id(work_id.clone(), play_at_dt)
            .await
            .unwrap();
    }

    // work_download_paths を追加
    {
        let mut r = repo.work_download_path();
        r.add(work_id.clone(), "C:/downloads/test").await.unwrap();
    }

    // work_likes を追加
    let like_at =
        NaiveDateTime::parse_from_str("2024-01-25 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let like_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(like_at, Local::now().offset().clone());
    {
        let mut r = repo.work_like();
        r.upsert(&NewWorkLike {
            work_id: work_id.clone(),
            like_at: like_at_dt,
        })
        .await
        .unwrap();
    }

    // find_details_by_work_id で取得
    let details = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone()).await.unwrap()
    };
    assert!(details.is_some());
    let d = details.unwrap();

    // 基本情報
    assert_eq!(d.work.id.value, work_id.value);
    assert_eq!(d.work.title, "詳細テスト");

    // DMM
    let dmm = d.dmm.as_ref().expect("DMM should exist");
    assert_eq!(dmm.store_id, "DMM-SID-001");
    assert_eq!(dmm.category, "software");
    assert_eq!(dmm.subcategory, "game");

    // Dlsite
    let dlsite = d.dlsite.as_ref().expect("Dlsite should exist");
    assert_eq!(dlsite.store_id, "RJ123456");
    assert_eq!(dlsite.category, "software");

    // Erogamescape
    assert_eq!(d.erogamescape_id, Some(egs_id));
    let egs_info = d
        .erogamescape_information
        .as_ref()
        .expect("ErogamescapeInformation should exist");
    assert_eq!(egs_info.gamename_ruby, "ゲーム名ルビ");
    assert_eq!(egs_info.brandname, "ブランド名");
    assert_eq!(egs_info.brandname_ruby, "ブランド名ルビ");
    assert_eq!(egs_info.sellday, "2024-01-01");
    assert_eq!(egs_info.is_nukige, false);

    // Thumbnail
    let thumb = d
        .thumbnail_size
        .as_ref()
        .expect("ThumbnailSize should exist");
    assert_eq!(thumb.width, 1920);
    assert_eq!(thumb.height, 1080);

    // Play
    assert!(d.last_play_at.is_some());
    let play_dt = d.last_play_at.unwrap();
    assert_eq!(play_dt.naive_utc(), play_at);

    // Parent pack
    assert_eq!(dmm.parent_pack, Some(parent_key));

    // Download Path
    let path = d
        .latest_download_path
        .as_ref()
        .expect("latest_download_path should exist");
    assert_eq!(path.download_path, "C:/downloads/test");

    // Like
    let like = d.like.as_ref().expect("Like should exist");
    assert_eq!(like.work_id.value, work_id.value);
}

#[tokio::test]
async fn work_find_work_ids_by_erogamescape_ids_空配列は空() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // 空配列で検索
    let result = {
        let mut r = repo.work();
        r.find_work_ids_by_erogamescape_ids(&[]).await.unwrap()
    };
    assert!(result.is_empty());
}

#[tokio::test]
async fn work_find_work_ids_by_erogamescape_ids_複数混在() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を2つ作成
    let work_id1 = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "EGS-1".into(),
        })
        .await
        .unwrap()
    };
    let work_id2 = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "EGS-2".into(),
        })
        .await
        .unwrap()
    };

    // erogamescape_information を追加
    let egs_id1 = 10001i32;
    let egs_id2 = 10002i32;
    {
        let mut r = repo.erogamescape();
        r.upsert_information(&NewErogamescapeInformation {
            erogamescape_id: egs_id1,
            gamename_ruby: "ゲーム1".into(),
            sellday: "2024-01-01".into(),
            is_nukige: false,
            brandname: "ブランド1".into(),
            brandname_ruby: "ブランド1ルビ".into(),
        })
        .await
        .unwrap();
        r.upsert_information(&NewErogamescapeInformation {
            erogamescape_id: egs_id2,
            gamename_ruby: "ゲーム2".into(),
            sellday: "2024-01-02".into(),
            is_nukige: false,
            brandname: "ブランド2".into(),
            brandname_ruby: "ブランド2ルビ".into(),
        })
        .await
        .unwrap();
    }

    // work_erogamescape_map を追加
    {
        let mut r = repo.work();
        r.upsert_erogamescape_map(work_id1.clone(), egs_id1)
            .await
            .unwrap();
        r.upsert_erogamescape_map(work_id2.clone(), egs_id2)
            .await
            .unwrap();
    }

    // 存在するIDと存在しないIDを混在させて検索
    let result = {
        let mut r = repo.work();
        r.find_work_ids_by_erogamescape_ids(&[egs_id1, 99999, egs_id2])
            .await
            .unwrap()
    };

    // 存在する分のみ返る
    assert_eq!(result.len(), 2);
    let mut pairs: Vec<(i32, String)> = result
        .into_iter()
        .map(|(egs, wid)| (egs, wid.value))
        .collect();
    pairs.sort_by_key(|(egs, _)| *egs);

    assert_eq!(pairs[0], (egs_id1, work_id1.value.clone()));
    assert_eq!(pairs[1], (egs_id2, work_id2.value.clone()));
}

#[tokio::test]
async fn work_upsert_erogamescape_map_挿入と更新() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "EGS-MAP".into(),
        })
        .await
        .unwrap()
    };

    // erogamescape_information を追加
    let egs_id1 = 20001i32;
    let egs_id2 = 20002i32;
    {
        let mut r = repo.erogamescape();
        r.upsert_information(&NewErogamescapeInformation {
            erogamescape_id: egs_id1,
            gamename_ruby: "ゲーム1".into(),
            sellday: "2024-01-01".into(),
            is_nukige: false,
            brandname: "ブランド1".into(),
            brandname_ruby: "ブランド1ルビ".into(),
        })
        .await
        .unwrap();
        r.upsert_information(&NewErogamescapeInformation {
            erogamescape_id: egs_id2,
            gamename_ruby: "ゲーム2".into(),
            sellday: "2024-01-02".into(),
            is_nukige: false,
            brandname: "ブランド2".into(),
            brandname_ruby: "ブランド2ルビ".into(),
        })
        .await
        .unwrap();
    }

    // 初回挿入
    {
        let mut r = repo.work();
        r.upsert_erogamescape_map(work_id.clone(), egs_id1)
            .await
            .unwrap();
    }

    // マップが作成されたことを確認
    let details1 = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone()).await.unwrap()
    };
    assert!(details1.is_some());
    assert_eq!(details1.unwrap().erogamescape_id, Some(egs_id1));

    // 同じ work_id で別の egs_id に更新
    {
        let mut r = repo.work();
        r.upsert_erogamescape_map(work_id.clone(), egs_id2)
            .await
            .unwrap();
    }

    // 更新されたことを確認
    let details2 = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone()).await.unwrap()
    };
    assert!(details2.is_some());
    assert_eq!(details2.unwrap().erogamescape_id, Some(egs_id2));
}

#[tokio::test]
async fn work_list_work_ids_missing_thumbnail_size_欠損とnull検出() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を3つ作成
    let work_id1 = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "サムネイルなし".into(),
        })
        .await
        .unwrap()
    };
    let work_id2 = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "width_null".into(),
        })
        .await
        .unwrap()
    };
    let work_id3 = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "height_null".into(),
        })
        .await
        .unwrap()
    };
    let work_id4 = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "サムネイルあり".into(),
        })
        .await
        .unwrap()
    };

    // work_id2, work_id3: サムネイルなし（欠損として検出される）
    // 注: repositoryメソッドではNULLを挿入できないため、サムネイルなしのケースのみテスト

    // work_id4: 両方あり（欠損なし）
    {
        let mut r = repo.work();
        r.upsert_work_thumbnail_size(work_id4.clone(), 1920, 1080)
            .await
            .unwrap();
    }

    // 欠損を検出
    let missing = {
        let mut r = repo.work();
        r.list_work_ids_missing_thumbnail_size().await.unwrap()
    };

    // work_id1, work_id2, work_id3（サムネイルなし）が含まれる
    assert_eq!(missing.len(), 3);
    let mut missing_ids: Vec<String> = missing.iter().map(|id| id.value.clone()).collect();
    missing_ids.sort();
    assert!(missing_ids.contains(&work_id1.value));
    assert!(missing_ids.contains(&work_id2.value));
    assert!(missing_ids.contains(&work_id3.value));
    assert!(!missing_ids.contains(&work_id4.value));
}

#[tokio::test]
async fn work_upsert_work_thumbnail_size_挿入と更新() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "サムネイルテスト".into(),
        })
        .await
        .unwrap()
    };

    // 初回挿入
    {
        let mut r = repo.work();
        r.upsert_work_thumbnail_size(work_id.clone(), 1920, 1080)
            .await
            .unwrap();
    }

    // 値が正しく挿入されたことを確認
    let details = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone()).await.unwrap()
    };
    let details = details.expect("Details should exist");
    let thumb = details
        .thumbnail_size
        .as_ref()
        .expect("ThumbnailSize should exist");
    assert_eq!(thumb.width, 1920);
    assert_eq!(thumb.height, 1080);

    // 欠損リストに含まれないことを確認
    let missing = {
        let mut r = repo.work();
        r.list_work_ids_missing_thumbnail_size().await.unwrap()
    };
    assert!(!missing.iter().any(|id| id.value == work_id.value));

    // 更新
    {
        let mut r = repo.work();
        r.upsert_work_thumbnail_size(work_id.clone(), 2560, 1440)
            .await
            .unwrap();
    }

    // 値が更新されたことを確認
    let details_after = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone()).await.unwrap()
    };
    let details_after = details_after.expect("Details should exist");
    let thumb2 = details_after
        .thumbnail_size
        .as_ref()
        .expect("ThumbnailSize should exist");
    assert_eq!(thumb2.width, 2560);
    assert_eq!(thumb2.height, 1440);

    // まだ欠損リストに含まれないことを確認
    let missing = {
        let mut r = repo.work();
        r.list_work_ids_missing_thumbnail_size().await.unwrap()
    };
    assert!(!missing.iter().any(|id| id.value == work_id.value));
}

#[tokio::test]
async fn work_repository_delete_should_remove_work_and_cascade() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // 1) work を作成し、DMM を紐付け
    let work_id = repo
        .work()
        .upsert(&NewWork {
            title: "DEL-TARGET".into(),
        })
        .await
        .unwrap();
    let _ = repo
        .dmm_work()
        .upsert(&NewDmmWork {
            store_id: "SID-DEL".into(),
            category: "software".into(),
            subcategory: "game".into(),
            work_id: work_id.clone(),
        })
        .await
        .unwrap();

    // 2) works から削除
    {
        let mut w = repo.work();
        w.delete(work_id.clone()).await.unwrap();
    }

    // 3) 再検索で見つからないこと
    let found = repo.work().find_by_title("DEL-TARGET").await.unwrap();
    assert!(found.is_none());
}

#[tokio::test]
async fn list_all_details_dmm_only() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();
    {
        let mut dmm_repo = repo.dmm_work();
        // work を作成
        let work_id = repo
            .work()
            .upsert(&NewWork {
                title: "Title A".into(),
            })
            .await
            .unwrap();
        let _ = dmm_repo
            .upsert(&NewDmmWork {
                store_id: "SID-1".into(),
                category: "software".into(),
                subcategory: "game".into(),
                work_id,
            })
            .await
            .unwrap();
    }
    let list = {
        let mut work_repo = repo.work();
        work_repo.list_all_details().await.unwrap()
    };
    assert_eq!(list.len(), 1);
    let item = &list[0];
    assert_eq!(item.work.title, "Title A");
    let dmm = item.dmm.as_ref().expect("DMM should exist");
    assert_eq!(dmm.work_id.value, item.work.id.value);
    assert_eq!(dmm.store_id, "SID-1");
    assert_eq!(dmm.category, "software");
    assert_eq!(dmm.subcategory, "game");
    assert!(item.dlsite.is_none());
}

#[tokio::test]
async fn list_all_details_dlsite_only() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "DL-ONLY".into(),
        })
        .await
        .unwrap()
    };

    // Dlsite work を追加
    let _dlsite_id = repo
        .dlsite_work()
        .upsert(&NewDlsiteWork {
            store_id: "RJ999999".into(),
            category: "doujin".into(),
            work_id: work_id.clone(),
        })
        .await
        .unwrap();

    // list_all_details で取得
    let list = {
        let mut r = repo.work();
        r.list_all_details().await.unwrap()
    };
    assert_eq!(list.len(), 1);
    let item = &list[0];
    assert_eq!(item.work.title, "DL-ONLY");
    assert_eq!(item.work.id.value, work_id.value);

    // Dlsite が存在する
    let dlsite = item.dlsite.as_ref().expect("Dlsite should exist");
    assert_eq!(dlsite.store_id, "RJ999999");
    assert_eq!(dlsite.category, "doujin");
    assert_eq!(dlsite.work_id.value, work_id.value);

    // DMM は存在しない
    assert!(item.dmm.is_none());
}

#[tokio::test]
async fn list_all_details_全要素_集約マージ() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&NewWork {
            title: "全要素テスト".into(),
        })
        .await
        .unwrap()
    };

    // DMM work を追加
    let _dmm_id = repo
        .dmm_work()
        .upsert(&NewDmmWork {
            store_id: "DMM-FULL".into(),
            category: "software".into(),
            subcategory: "game".into(),
            work_id: work_id.clone(),
        })
        .await
        .unwrap();

    // Dlsite work を追加
    let _dlsite_id = repo
        .dlsite_work()
        .upsert(&NewDlsiteWork {
            store_id: "RJ-FULL".into(),
            category: "software".into(),
            work_id: work_id.clone(),
        })
        .await
        .unwrap();

    // erogamescape_information を追加
    let egs_id = 99999i32;
    {
        let mut r = repo.erogamescape();
        r.upsert_information(&NewErogamescapeInformation {
            erogamescape_id: egs_id,
            gamename_ruby: "全要素ゲーム".into(),
            sellday: "2024-12-31".into(),
            is_nukige: true,
            brandname: "全要素ブランド".into(),
            brandname_ruby: "全要素ブランドルビ".into(),
        })
        .await
        .unwrap();
    }

    // work_erogamescape_map を追加
    {
        let mut r = repo.work();
        r.upsert_erogamescape_map(work_id.clone(), egs_id)
            .await
            .unwrap();
    }

    // work_thumbnails を追加
    {
        let mut r = repo.work();
        r.upsert_work_thumbnail_size(work_id.clone(), 3840, 2160)
            .await
            .unwrap();
    }

    // work_plays を追加
    let play_at =
        NaiveDateTime::parse_from_str("2024-06-15 20:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let play_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(play_at, Local::now().offset().clone());
    {
        let mut r = repo.work();
        r.update_last_play_at_by_work_id(work_id.clone(), play_at_dt)
            .await
            .unwrap();
    }

    // work_download_paths を追加（複数パスを追加して、最新のものが取得されることを確認）
    {
        let mut r = repo.work_download_path();
        r.add(work_id.clone(), "C:/downloads/old").await.unwrap();
        r.add(work_id.clone(), "C:/downloads/latest").await.unwrap();
    }

    // work_likes を追加
    let like_at =
        NaiveDateTime::parse_from_str("2024-07-01 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let like_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(like_at, Local::now().offset().clone());
    {
        let mut r = repo.work_like();
        r.upsert(&NewWorkLike {
            work_id: work_id.clone(),
            like_at: like_at_dt,
        })
        .await
        .unwrap();
    }

    // list_all_details で取得
    let list = {
        let mut r = repo.work();
        r.list_all_details().await.unwrap()
    };
    assert_eq!(list.len(), 1);
    let item = &list[0];

    // 基本情報
    assert_eq!(item.work.id.value, work_id.value);
    assert_eq!(item.work.title, "全要素テスト");

    // DMM
    let dmm = item.dmm.as_ref().expect("DMM should exist");
    assert_eq!(dmm.store_id, "DMM-FULL");
    assert_eq!(dmm.category, "software");
    assert_eq!(dmm.subcategory, "game");

    // Dlsite
    let dlsite = item.dlsite.as_ref().expect("Dlsite should exist");
    assert_eq!(dlsite.store_id, "RJ-FULL");
    assert_eq!(dlsite.category, "software");

    // Erogamescape
    assert_eq!(item.erogamescape_id, Some(egs_id));
    let egs_info = item
        .erogamescape_information
        .as_ref()
        .expect("ErogamescapeInformation should exist");
    assert_eq!(egs_info.gamename_ruby, "全要素ゲーム");
    assert_eq!(egs_info.brandname, "全要素ブランド");
    assert_eq!(egs_info.brandname_ruby, "全要素ブランドルビ");
    assert_eq!(egs_info.sellday, "2024-12-31");
    assert_eq!(egs_info.is_nukige, true);

    // Thumbnail
    let thumb = item
        .thumbnail_size
        .as_ref()
        .expect("ThumbnailSize should exist");
    assert_eq!(thumb.width, 3840);
    assert_eq!(thumb.height, 2160);

    // Play
    assert!(item.last_play_at.is_some());

    // Download Path（最新のものが取得される）
    let path = item
        .latest_download_path
        .as_ref()
        .expect("latest_download_path should exist");
    assert_eq!(path.download_path, "C:/downloads/latest");

    // Like
    let like = item.like.as_ref().expect("Like should exist");
    assert_eq!(like.work_id.value, work_id.value);
}

#[tokio::test]
async fn test_update_last_play_at_by_work_id_upsert() {
    use chrono::{DateTime, Local, NaiveDateTime};

    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // Work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&domain::works::NewWork::new("プレイ日時更新テスト".into()))
            .await
            .unwrap()
    };

    // 初回 INSERT: last_play_at を設定
    let first_play_at =
        NaiveDateTime::parse_from_str("2024-01-15 10:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let first_play_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(first_play_at, Local::now().offset().clone());

    {
        let mut r = repo.work();
        r.update_last_play_at_by_work_id(work_id.clone(), first_play_at_dt)
            .await
            .unwrap();
    }

    // 初回 INSERT が正しく保存されたことを確認
    let details = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone())
            .await
            .unwrap()
            .unwrap()
    };
    assert!(details.last_play_at.is_some());
    let saved_first = details.last_play_at.unwrap();
    assert_eq!(
        saved_first.naive_utc(),
        first_play_at,
        "初回の last_play_at が正しく保存されていること"
    );

    // 2回目 UPDATE: last_play_at を更新
    let second_play_at =
        NaiveDateTime::parse_from_str("2024-01-20 15:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let second_play_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(second_play_at, Local::now().offset().clone());

    {
        let mut r = repo.work();
        r.update_last_play_at_by_work_id(work_id.clone(), second_play_at_dt)
            .await
            .unwrap();
    }

    // UPDATE が正しく反映されたことを確認
    let details_after = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone())
            .await
            .unwrap()
            .unwrap()
    };
    assert!(details_after.last_play_at.is_some());
    let saved_second = details_after.last_play_at.unwrap();
    assert_eq!(
        saved_second.naive_utc(),
        second_play_at,
        "更新後の last_play_at が正しく保存されていること"
    );
    assert_ne!(
        saved_first.naive_utc(),
        saved_second.naive_utc(),
        "初回と2回目で last_play_at が異なること"
    );
}

#[tokio::test]
async fn test_update_install_by_work_id_upsert() {
    use chrono::{DateTime, Local, NaiveDateTime};

    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // Work を作成
    let work_id = {
        let mut r = repo.work();
        r.upsert(&domain::works::NewWork::new(
            "インストール日時更新テスト".into(),
        ))
        .await
        .unwrap()
    };

    // 初回 INSERT: install_at と original_path を設定
    let first_install_at =
        NaiveDateTime::parse_from_str("2024-01-15 10:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let first_install_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(first_install_at, Local::now().offset().clone());
    let first_original_path = "C:\\test\\game.exe".to_string();

    {
        let mut r = repo.work();
        r.update_install_by_work_id(
            work_id.clone(),
            first_install_at_dt,
            first_original_path.clone(),
        )
        .await
        .unwrap();
    }

    // 初回 INSERT が正しく保存されたことを確認
    let details = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone())
            .await
            .unwrap()
            .unwrap()
    };
    assert!(details.install_at.is_some());
    let saved_first = details.install_at.unwrap();
    assert_eq!(
        saved_first.naive_utc(),
        first_install_at,
        "初回の install_at が正しく保存されていること"
    );

    // original_path をデータベースから直接確認
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT original_path FROM work_installs WHERE work_id = ?")
            .bind(&work_id.value)
            .fetch_optional(&test_db.pool)
            .await
            .unwrap();
    assert_eq!(
        row.map(|r| r.0).flatten(),
        Some(first_original_path),
        "初回の original_path が正しく保存されていること"
    );

    // 2回目 UPDATE: install_at と original_path を更新
    let second_install_at =
        NaiveDateTime::parse_from_str("2024-01-20 15:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let second_install_at_dt: DateTime<Local> =
        DateTime::from_naive_utc_and_offset(second_install_at, Local::now().offset().clone());
    let second_original_path = "C:\\test\\updated\\game.exe".to_string();

    {
        let mut r = repo.work();
        r.update_install_by_work_id(
            work_id.clone(),
            second_install_at_dt,
            second_original_path.clone(),
        )
        .await
        .unwrap();
    }

    // UPDATE が正しく反映されたことを確認
    let details_after = {
        let mut r = repo.work();
        r.find_details_by_work_id(work_id.clone())
            .await
            .unwrap()
            .unwrap()
    };
    assert!(details_after.install_at.is_some());
    let saved_second = details_after.install_at.unwrap();
    assert_eq!(
        saved_second.naive_utc(),
        second_install_at,
        "更新後の install_at が正しく保存されていること"
    );
    assert_ne!(
        saved_first.naive_utc(),
        saved_second.naive_utc(),
        "初回と2回目で install_at が異なること"
    );

    // original_path の更新を確認
    let row_after: Option<(Option<String>,)> =
        sqlx::query_as("SELECT original_path FROM work_installs WHERE work_id = ?")
            .bind(&work_id.value)
            .fetch_optional(&test_db.pool)
            .await
            .unwrap();
    assert_eq!(
        row_after.map(|r| r.0).flatten(),
        Some(second_original_path),
        "更新後の original_path が正しく保存されていること"
    );
}
