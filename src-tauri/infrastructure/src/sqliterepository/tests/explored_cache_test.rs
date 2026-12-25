use super::TestDatabase;
use domain::repository::{explored_cache::ExploredCacheRepository, RepositoriesExt};
use std::collections::HashSet;

#[tokio::test]
async fn explored_cache_normal_flows() {
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();

    // get_all empty
    {
        let mut r = repo.explored_cache();
        let all = r.get_all().await.unwrap();
        assert_eq!(all.len(), 0);
    }

    // add
    {
        let mut r = repo.explored_cache();
        let mut set = HashSet::new();
        set.insert("a".into());
        set.insert("b".into());
        r.add(set).await.unwrap();
    }

    // get_all
    {
        let mut r = repo.explored_cache();
        let all = r.get_all().await.unwrap();
        assert_eq!(all.len(), 2);
    }
}

#[tokio::test]
async fn add_バインド上限を超える件数を再登録しても既存のパスを保持する() {
    struct Case {
        start: i32,
        end: i32,
    }
    let test_db = TestDatabase::new().await.unwrap();
    let repo = test_db.sqlite_repository();
    let mut expected = HashSet::new();
    for case in [
        Case {
            start: 0,
            end: 40_000,
        },
        Case {
            start: 39_900,
            end: 40_003,
        },
        Case { start: 0, end: 0 },
    ] {
        let paths: HashSet<String> = (case.start..case.end)
            .map(|i| format!(r"C:\作品{i}\game.exe"))
            .collect();
        expected.extend(paths.iter().cloned());

        repo.explored_cache().add(paths).await.unwrap();

        let all = repo.explored_cache().get_all().await.unwrap();
        assert_eq!(all.len(), expected.len());
        assert!(all == expected);
    }
}
