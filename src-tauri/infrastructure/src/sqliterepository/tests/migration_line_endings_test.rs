use super::{embedded, migration_runner};

#[test]
fn v6_の改行違いだけを適用済み履歴に合わせる() {
    let original = embedded::migrations::runner();
    let v6 = original
        .get_migrations()
        .iter()
        .find(|m| m.version() == 6)
        .unwrap();
    let lf_checksum = v6.checksum().to_string();
    let crlf = refinery::Migration::unapplied(
        &v6.to_string(),
        &v6.sql()
            .unwrap()
            .replace("\r\n", "\n")
            .replace('\n', "\r\n"),
    )
    .unwrap();
    let crlf_checksum = crlf.checksum().to_string();
    assert_ne!(lf_checksum, crlf_checksum);

    for (history, expected) in [
        (None, lf_checksum.as_str()),
        (Some(lf_checksum.as_str()), lf_checksum.as_str()),
        (Some(crlf_checksum.as_str()), crlf_checksum.as_str()),
        (Some("123"), lf_checksum.as_str()),
    ] {
        let runner = migration_runner(history);
        let actual = runner
            .get_migrations()
            .iter()
            .find(|m| m.version() == 6)
            .unwrap();
        assert_eq!(actual.checksum().to_string(), expected);
        assert_eq!(
            actual.sql().unwrap().replace("\r\n", "\n"),
            v6.sql().unwrap()
        );
        for migration in runner.get_migrations().iter().filter(|m| m.version() != 6) {
            assert_eq!(
                migration.checksum(),
                original
                    .get_migrations()
                    .iter()
                    .find(|m| m.version() == migration.version())
                    .unwrap()
                    .checksum()
            );
        }
    }
}
