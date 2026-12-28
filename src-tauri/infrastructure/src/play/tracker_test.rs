use super::*;
use ::windows::Win32::Foundation::HWND;

#[tokio::test]
async fn ランチャーの仮記録を置き換え本体終了後に戻らない() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("library.db");
    store::tests::library(&db).await?;
    let mut conn = store::open(dir.path(), &db).await?;
    let mut t = Track::new(
        &mut conn,
        Job {
            id: "a".into(),
            link: String::new(),
            token: "test".into(),
            pid: Some(11),
            at: 1000000,
            related: HashMap::from([(11, None), (22, None)]),
        },
    )
    .await?;
    t.target = Some(r"C:\Games\作品\Menu.exe".into());
    let window = |pid, path: &str| Foreground {
        pid,
        path: Some(path.into()),
        normal: true,
        hwnd: HWND(0),
        created: Some(116444746000000000),
    };
    let menu = window(11, r"C:\Games\作品\Menu.exe");
    let game = window(22, r"C:\Games\作品\bin\Game.exe");
    let unrelated = window(33, r"C:\Games\別作品\Game.exe");
    assert!(t.score(&unrelated).is_none());
    assert!(t.score(&menu).is_some());
    for at in 1000..1040 {
        t.observe(&mut conn, at, Some(&menu), false, false).await?;
    }
    assert!(!store::load(&mut conn, None).await?.is_empty());
    assert!(t.score(&game).is_some());
    for at in 1040..1100 {
        t.observe(&mut conn, at, Some(&game), false, false).await?;
    }
    t.refresh(&HashMap::from([(11, 0)]), 1100);
    assert_eq!(t.missing, Some(1100));
    assert!(t.score(&menu).is_none());
    t.observe(&mut conn, 1100, None, true, true).await?;
    let data = store::load(&mut conn, None).await?;
    assert_eq!(data.len(), 1);
    assert_eq!(data[0].seconds, 60);
    assert!(!data[0].active);
    assert_eq!(t.hint.as_deref(), Some(r"bin\game.exe"));
    Ok(())
}
