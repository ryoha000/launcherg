use super::TestDatabase;
use domain::{
    erogamescape::NewErogamescapeInformation,
    repository::{erogamescape::ErogamescapeRepository, RepositoriesExt},
};

#[tokio::test]
async fn upsert_information_batch_複数バッチと重複を含む登録と更新() -> anyhow::Result<()> {
    struct Case {
        count: i32,
        label: &'static str,
        expected_count: i32,
    }
    let db = TestDatabase::new().await?;
    let repo = db.sqlite_repository();
    for case in [
        Case {
            count: 0,
            label: "空",
            expected_count: 0,
        },
        Case {
            count: 6001,
            label: "登録",
            expected_count: 6001,
        },
        Case {
            count: 501,
            label: "更新",
            expected_count: 6001,
        },
    ] {
        let mut infos: Vec<_> = (1..=case.count)
            .map(|id| {
                NewErogamescapeInformation::new(
                    id,
                    format!("作品{id}"),
                    case.label.into(),
                    "ぶらんど".into(),
                    "2024-04-01".into(),
                    id % 2 == 1,
                )
            })
            .collect();
        if let Some(first) = infos.first() {
            let mut last = first.clone();
            last.gamename_ruby = "さいご".into();
            infos.push(last);
        }

        repo.erogamescape().upsert_information_batch(infos).await?;

        let count: i32 = sqlx::query_scalar("SELECT count(*) FROM erogamescape_information")
            .fetch_one(&db.pool)
            .await?;
        assert_eq!(count, case.expected_count);
        if case.count > 0 {
            let row: (String, String, String, String, bool) = sqlx::query_as(
                "SELECT gamename_ruby, brandname, brandname_ruby, sellday, is_nukige FROM erogamescape_information WHERE id=1"
            ).fetch_one(&db.pool).await?;
            assert_eq!(
                row,
                (
                    "さいご".into(),
                    case.label.into(),
                    "ぶらんど".into(),
                    "2024-04-01".into(),
                    true
                )
            );
            let updated: i32 = sqlx::query_scalar(
                "SELECT count(*) FROM erogamescape_information WHERE brandname=?",
            )
            .bind(case.label)
            .fetch_one(&db.pool)
            .await?;
            assert_eq!(updated, case.count);
        }
    }
    Ok(())
}
