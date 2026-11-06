use super::super::TestDatabase;
use domain::{
    repository::{
        work_lnk::{NewWorkLnk, WorkLnkRepository},
        works::WorkRepository,
        RepositoriesExt,
    },
    works::NewWork,
};

#[tokio::test]
async fn list_local_registrations_実行ファイルとリンクを登録先付きで一括取得する() {
    let db = TestDatabase::new().await.unwrap();
    let repos = db.sqlite_repository();
    for (title, exe, link, egs) in [
        ("実行ファイル", Some("C:/game/main.exe"), None, Some(1)),
        ("リンクのみ", None, Some("C:/StartMenu/game.lnk"), None),
        (
            "両方",
            Some("D:/game/main.exe"),
            Some("D:/StartMenu/game.lnk"),
            Some(2),
        ),
        ("未インストール", None, None, None),
    ] {
        let id = repos
            .work()
            .upsert(&NewWork::new(title.into()))
            .await
            .unwrap();
        if let Some(egs) = egs {
            repos
                .work()
                .upsert_erogamescape_map(id.clone(), egs)
                .await
                .unwrap();
        }
        if let Some(exe) = exe {
            repos
                .work()
                .update_install_by_work_id(id.clone(), chrono::Local::now(), exe.into())
                .await
                .unwrap();
        }
        if let Some(link) = link {
            repos
                .work_lnk()
                .insert(&NewWorkLnk {
                    work_id: id,
                    lnk_path: link.into(),
                })
                .await
                .unwrap();
        }
    }
    let rows = repos.work().list_local_registrations().await.unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        rows.iter()
            .filter(|r| r.title == "両方" && r.egs_id == Some(2))
            .count(),
        2
    );
    assert!(rows
        .iter()
        .any(|r| r.title == "リンクのみ" && r.egs_id.is_none()));
    assert!(rows
        .iter()
        .all(|r| !r.work_id.value.is_empty() && !r.path.is_empty()));
}
