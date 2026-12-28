use super::{migration_runner, Config, ConfigDbType};
use refinery::{Migration, Runner};
use tempfile::NamedTempFile;

#[test]
fn migration_runner_改行だけが異なる履歴に合わせて再適用しない() -> anyhow::Result<()> {
    struct Case {
        crlf_versions: &'static [u32],
        changed_sql: bool,
    }
    let cases = [
        Case {
            crlf_versions: &[],
            changed_sql: false,
        },
        Case {
            crlf_versions: &[1, 2, 3, 6, 7, 8, 9, 10, 11],
            changed_sql: false,
        },
        Case {
            crlf_versions: &[6, 7],
            changed_sql: true,
        },
    ];
    for case in cases {
        let db = NamedTempFile::new()?;
        let mut conf = Config::new(ConfigDbType::Sqlite).set_db_path(db.path().to_str().unwrap());
        let fresh = migration_runner(&mut conf, false);
        let mut previous = fresh.get_migrations().clone();
        for migration in &mut previous {
            let mut sql = migration.sql().unwrap().to_owned();
            assert!(!sql.contains("\r\n"));
            if case.crlf_versions.contains(&migration.version()) {
                sql = sql.replace('\n', "\r\n");
            }
            if case.changed_sql && migration.version() == 7 {
                sql.push_str("\r\nSELECT 1;\r\n");
            }
            *migration = Migration::unapplied(&migration.to_string(), &sql)?;
        }
        let previous = Runner::new(&previous);
        previous.run(&mut conf)?;
        let history = previous.get_applied_migrations(&mut conf)?;

        // 差異を許可しない既定設定で実行し、改行以外の変更だけが検出されることを確認する。
        let runner = migration_runner(&mut conf, true);
        let result = runner.run(&mut conf);

        if case.changed_sql {
            assert!(result.is_err());
        } else {
            assert!(result?.applied_migrations().is_empty());
        }
        assert_eq!(runner.get_applied_migrations(&mut conf)?, history);
    }
    Ok(())
}
