use super::*;

pub(in crate::play) async fn library(db: &Path) -> Result<SqliteConnection> {
    let mut library = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(db)
            .create_if_missing(true),
    )
    .await?;
    library
        .execute(
            "CREATE TABLE works(id TEXT PRIMARY KEY,is_hidden INTEGER);
    CREATE TABLE work_erogamescape_map(work_id TEXT,erogamescape_id INTEGER);
    CREATE TABLE dmm_works(id INTEGER,store_id TEXT,work_id TEXT);
    CREATE TABLE dlsite_works(id INTEGER,store_id TEXT,work_id TEXT);
    INSERT INTO works VALUES('a',0); INSERT INTO dmm_works VALUES(1,'store','a');",
        )
        .await?;
    Ok(library)
}

#[tokio::test]
async fn 日をまたぐ保存と非表示と再登録と旧履歴の再読込() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("library.db");
    let mut library = library(&db).await?;
    let mut c = open(dir.path(), &db).await?;
    let days = [
        PlayDay {
            date: "2026-01-01".into(),
            first: 100,
            last: 140,
            seconds: 40,
        },
        PlayDay {
            date: "2026-01-02".into(),
            first: 140,
            last: 200,
            seconds: 60,
        },
    ];
    save(&mut c, "a", "session", &days, true).await?;
    let r = load(&mut c, None).await?;
    assert!(r[0].active && !r[0].started && r[1].started);
    assert_eq!(r[1].last.as_deref(), Some("24:00:00"));
    save(&mut c, "a", "session", &days, false).await?;
    let path = dir.path().join("a.jsonl");
    std::fs::write(&path,"{\"minutes\":1.5,\"startDate\":\"2026/02/01\"}\nbad\n{\"minutes\":1.5,\"startDate\":\"unknown\"}")?;
    import_file(&mut c, &path, "a").await?;
    import_file(&mut c, &path, "a").await?;
    library.execute("UPDATE works SET is_hidden=1").await?;
    assert!(load(&mut c, None).await?.is_empty());
    library
        .execute("DELETE FROM works; DELETE FROM dmm_works")
        .await?;
    assert!(load(&mut c, None).await?.is_empty());
    library
        .execute("INSERT INTO works VALUES('b',0);INSERT INTO dmm_works VALUES(2,'store','b')")
        .await?;
    let r = load(&mut c, Some("b".into())).await?;
    assert_eq!(r.len(), 4);
    assert_eq!(r.iter().map(|x| x.seconds).sum::<i64>(), 280);
    assert!(!r.iter().any(|x| x.active));
    assert_eq!(r.iter().filter(|x| x.started).count(), 1);
    assert_eq!(r[0].day, "2026-02-01");
    Ok(())
}
