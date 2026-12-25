use super::WorkLinkerImpl;
use crate::{
    sqliterepository::{sqliterepository::SqliteRepositoryManager, tests::TestDatabase},
    windowsimpl::windows::Windows,
};
use domain::{
    repository::RepositoriesExt, service::save_path_resolver::SavePathResolver,
    work_link_pending_exe::WorkLinkPendingExeRepository,
};
use std::{sync::Arc, time::Duration};
use usecase::work_link_pending_exe::WorkLinkPendingExeUseCase;

struct TestPaths(String);
impl SavePathResolver for TestPaths {
    fn root_dir(&self) -> String {
        self.0.clone()
    }
}

#[tokio::test]
async fn process_pending_exe_links_単一接続の移行でロック待ちせず各作品を一度だけ登録する() {
    let db = TestDatabase::new().await.unwrap();
    let out = tempfile::tempdir().unwrap();
    let manager = Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone())));
    let resolver = Arc::new(TestPaths(out.path().display().to_string()));
    let linker = Arc::new(WorkLinkerImpl::new(
        manager.clone(),
        resolver.clone(),
        Arc::new(Windows::new()),
    ));
    let migration = WorkLinkPendingExeUseCase::new(manager, linker);
    let exe = crate::test_support::icon_source_exe();
    sqlx::query("INSERT INTO works(id,title) VALUES ('a','作品A'),('b','作品B')")
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO work_link_pending_exe(work_id,exe_path) VALUES ('a',?1),('b',?1),('a',?1)",
    )
    .bind(exe.display().to_string())
    .execute(&db.pool)
    .await
    .unwrap();

    for _ in 0..2 {
        tokio::time::timeout(
            Duration::from_secs(3),
            migration.process_pending_exe_links(),
        )
        .await
        .expect("移行中に別の書き込み接続を待っている")
        .unwrap();
        let links: Vec<(String, String)> =
            sqlx::query_as("SELECT work_id,lnk_path FROM work_lnks ORDER BY work_id")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            links.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert!(links.iter().all(|x| std::path::Path::new(&x.1).is_file()));
        assert!(db
            .sqlite_repository()
            .work_link_pending_exe()
            .list_all()
            .await
            .unwrap()
            .is_empty());
        assert_eq!(std::fs::read_dir(resolver.lnks_dir()).unwrap().count(), 2);
    }
}
