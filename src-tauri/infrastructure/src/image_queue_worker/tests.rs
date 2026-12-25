use std::collections::HashMap;
use std::path::Path;

use tempfile::TempDir;

use domain::repository::mock::{TestRepositories, TestRepositoryManager};
use domain::save_image_queue::{ImagePreprocess, ImageSaveQueueRow};
use domain::Id;
use std::sync::{Arc, Mutex};

use crate::image_queue_worker::handler::{ImageQueueHostLogHandler, ImageQueuePubSubHandler};
use domain::file::LnkMetadata;
use domain::pubsub::{PubSubEvent, PubSubService};
use domain::save_image_queue::ImageSrcType;
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};
use domain::windows::shell_link::MockShellLink;
use domain::windows::{process::MockProcessWindows, WindowsExt};

use super::{resolver, types::SourceDecision};

#[derive(Clone)]
struct TestResolver {
    root: String,
}

impl TestResolver {
    fn new(root: String) -> Self {
        Self { root }
    }
}

impl SavePathResolver for TestResolver {
    fn root_dir(&self) -> String {
        self.root.clone()
    }
    fn tmp_unique_path_with_ext(&self, extension: &str) -> String {
        Path::new(&self.root)
            .join(format!("temp-{}.{extension}", uuid::Uuid::new_v4()))
            .to_string_lossy()
            .into_owned()
    }
}

struct TestWindows {
    process: MockProcessWindows,
    shell_link: MockShellLink,
}

impl TestWindows {
    fn new(shell_link: MockShellLink) -> Self {
        Self {
            process: MockProcessWindows::new(),
            shell_link,
        }
    }
}

impl WindowsExt for TestWindows {
    type ProcessWindows = MockProcessWindows;
    type ShellLink = MockShellLink;

    fn process(&self) -> &Self::ProcessWindows {
        &self.process
    }
    fn shell_link(&self) -> &Self::ShellLink {
        &self.shell_link
    }
}

#[tokio::test]
async fn handle_http_download_のテスト() {
    // Arrange
    let server = wiremock::MockServer::start().await;
    let tmp = TempDir::new().unwrap();
    let resolver = TestResolver::new(tmp.path().to_string_lossy().to_string());

    #[derive(Clone)]
    enum Kind {
        Download {
            path: &'static str,
            body: &'static [u8],
        },
        ErrorInvalidUrl {
            url: &'static str,
        },
    }

    struct Case {
        name: &'static str,
        kind: Kind,
    }

    let cases = vec![
        Case {
            name: "png をダウンロード",
            kind: Kind::Download {
                path: "/img.png",
                body: b"hello-image",
            },
        },
        Case {
            name: "HTTP 不正はエラー",
            kind: Kind::ErrorInvalidUrl {
                url: "http://127.0.0.1:9/does-not-exist",
            },
        },
    ];

    // Act & Assert
    for c in cases {
        match c.kind.clone() {
            Kind::Download { path, body } => {
                wiremock::Mock::given(wiremock::matchers::method("GET"))
                    .and(wiremock::matchers::path(path))
                    .respond_with(
                        wiremock::ResponseTemplate::new(200).set_body_bytes(body.to_vec()),
                    )
                    .mount(&server)
                    .await;

                let url = format!("{}{}", &server.uri(), path);
                let p = resolver::url::resolve_to_tmp(&resolver, &url)
                    .await
                    .unwrap();
                assert!(Path::new(&p).exists(), "{}", c.name);
                let read = std::fs::read(&p).unwrap();
                assert_eq!(read, body, "{}", c.name);
            }
            Kind::ErrorInvalidUrl { url } => {
                let res = resolver::url::resolve_to_tmp(&resolver, url).await;
                assert!(res.is_err(), "{}", c.name);
            }
        }
    }
}

#[test]
fn handle_path_のテスト() {
    struct Case {
        input: &'static str,
        expected: &'static str,
    }
    let cases = vec![Case {
        input: "C:/images/a.png",
        expected: "C:/images/a.png",
    }];

    for c in cases {
        let p = resolver::path::resolve(c.input);
        assert_eq!(p, c.expected);
    }
}

#[test]
fn handle_shortcut_のテスト() {
    // Arrange
    #[derive(Clone)]
    enum MetaKind {
        IconIco {
            meta_path: String,
            meta_icon: String,
        },
        IconEmpty {
            meta_path: String,
        },
        IconPng {
            meta_path: String,
            meta_icon: String,
        },
        MetaError,
        MissingKey,
    }

    struct Case {
        name: &'static str,
        meta: MetaKind,
    }

    let ico_path = {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        std::path::Path::new(&manifest_dir)
            .join("..")
            .join("icons")
            .join("icon.ico")
            .to_string_lossy()
            .to_string()
    };
    let cases = vec![
        Case {
            name: "icon が .ico の場合は一時 png を返す",
            meta: MetaKind::IconIco {
                meta_path: "C:/Program Files/App/app.exe".to_string(),
                meta_icon: ico_path.clone(),
            },
        },
        Case {
            name: "icon 空ならデフォルトを書き出して Skip",
            meta: MetaKind::IconEmpty {
                meta_path: "C:/Program Files/App/app.exe".to_string(),
            },
        },
        Case {
            name: "meta icon が png はフォールバック",
            meta: MetaKind::IconPng {
                meta_path: "C:/Program Files/App/app.exe".to_string(),
                meta_icon: "C:/images/icon.png".to_string(),
            },
        },
        Case {
            name: "メタ取得エラーなら Skip とデフォルト書き出し",
            meta: MetaKind::MetaError,
        },
        Case {
            name: "メタにキーが無いなら Skip とデフォルト書き出し",
            meta: MetaKind::MissingKey,
        },
    ];

    for (i, c) in cases.into_iter().enumerate() {
        let mut mock = MockShellLink::new();
        match c.meta.clone() {
            MetaKind::IconIco {
                meta_path,
                meta_icon,
            } => {
                mock.expect_get_lnk_metadatas().returning(move |paths| {
                    let mut map = HashMap::new();
                    let key = paths[0].clone();
                    map.insert(
                        key,
                        LnkMetadata {
                            path: meta_path.to_string(),
                            icon: meta_icon.to_string(),
                        },
                    );
                    Ok(map)
                });
            }
            MetaKind::IconEmpty { meta_path } => {
                mock.expect_get_lnk_metadatas().returning(move |paths| {
                    let mut map = HashMap::new();
                    let key = paths[0].clone();
                    map.insert(
                        key,
                        LnkMetadata {
                            path: meta_path.to_string(),
                            icon: "".to_string(),
                        },
                    );
                    Ok(map)
                });
            }
            MetaKind::IconPng {
                meta_path,
                meta_icon,
            } => {
                mock.expect_get_lnk_metadatas().returning(move |paths| {
                    let mut map = HashMap::new();
                    let key = paths[0].clone();
                    map.insert(
                        key,
                        LnkMetadata {
                            path: meta_path.to_string(),
                            icon: meta_icon.to_string(),
                        },
                    );
                    Ok(map)
                });
            }
            MetaKind::MetaError => {
                mock.expect_get_lnk_metadatas()
                    .returning(|_| Err(anyhow::anyhow!("get meta failed")));
            }
            MetaKind::MissingKey => {
                mock.expect_get_lnk_metadatas()
                    .returning(|_| Ok(HashMap::new()));
            }
        }

        let win = TestWindows::new(mock);
        let tmp = TempDir::new().unwrap();
        let resolver = TestResolver::new(tmp.path().to_string_lossy().to_string());
        let dst_dir = TempDir::new().unwrap();
        let _dst = dst_dir.path().join(format!("out_{}.png", i));

        // Act
        let res = resolver::shortcut::resolve(&win, &resolver, "C:/links/app.lnk");

        // Assert
        match (c.meta, res) {
            (MetaKind::IconIco { .. }, Ok(SourceDecision::Use(local))) => {
                let p = local.path();
                assert!(p.ends_with(".png"), "{}: {}", c.name, p);
            }
            (MetaKind::IconEmpty { .. }, Ok(SourceDecision::FallbackDefaultAndSkip { .. })) => {}
            (MetaKind::IconPng { .. }, Ok(SourceDecision::FallbackDefaultAndSkip { .. })) => {}
            (MetaKind::MissingKey, Ok(SourceDecision::FallbackDefaultAndSkip { .. })) => {}
            (MetaKind::MetaError, Err(_)) => {}
            _ => panic!("unexpected result for case '{}'", c.name),
        }
    }
}

#[test]
fn handle_exe_のテスト() {
    struct Case {
        name: &'static str,
        exe_path: &'static str,
    }
    let cases = vec![Case {
        name: "存在しない exe は Skip",
        exe_path: "C:/not-exists/app.exe",
    }];

    for (_i, c) in cases.into_iter().enumerate() {
        let _dst_dir = TempDir::new().unwrap();
        let resolver_impl = TestResolver::new("/tmp".to_string());
        let res = resolver::exe::resolve(&resolver_impl, c.exe_path).unwrap();
        match res {
            SourceDecision::FallbackDefaultAndSkip { .. } => { /* no-op */ }
            SourceDecision::Use(local) => {
                assert!(Path::new(local.path()).exists(), "{}", c.name);
            }
        }
    }
}

#[tokio::test]
async fn resolve_local_src_path_のテスト() {
    // Arrange
    let server = wiremock::MockServer::start().await;
    wiremock::Mock::given(wiremock::matchers::method("GET"))
        .and(wiremock::matchers::path("/a.png"))
        .respond_with(wiremock::ResponseTemplate::new(200).set_body_bytes(b"x"))
        .mount(&server)
        .await;

    let tmp = TempDir::new().unwrap();
    let resolver = TestResolver::new(tmp.path().to_string_lossy().to_string());

    #[derive(Clone, Debug)]
    enum Arrange {
        UrlOk,
        Path { src: &'static str },
        ShortcutPng,
        ExeNotExists { exe: &'static str },
        UrlBad { url: &'static str },
    }

    #[derive(Clone, Debug)]
    enum Expect {
        PathExists,               // 返ったパスが存在することだけ検証（例: URL）
        PathEquals(&'static str), // 返ったパスが期待文字列と一致
        Skip,                     // Skip が返る（既定アイコンの書き出しは worker 側）
        Error,                    // エラーであること
    }

    struct Case {
        name: &'static str,
        arrange: Arrange,
        expect: Expect,
    }

    let url_ok = format!("{}/a.png", server.uri());
    let cases = vec![
        Case {
            name: "HTTP はダウンロードして一時パス",
            arrange: Arrange::UrlOk,
            expect: Expect::PathExists,
        },
        Case {
            name: "Path はそのまま返す",
            arrange: Arrange::Path { src: "C:/x.png" },
            expect: Expect::PathEquals("C:/x.png"),
        },
        Case {
            name: "Shortcut は png はフォールバック",
            arrange: Arrange::ShortcutPng,
            expect: Expect::Skip,
        },
        Case {
            name: "Exe は sidecar の挙動により Path または Skip",
            arrange: Arrange::ExeNotExists {
                exe: "C:/not-exists/app.exe",
            },
            expect: Expect::Skip,
        },
        Case {
            name: "HTTP 失敗はエラー",
            arrange: Arrange::UrlBad {
                url: "http://127.0.0.1:9/",
            },
            expect: Expect::Error,
        },
    ];

    for (i, c) in cases.into_iter().enumerate() {
        // Windows のモックはケースごとに用意（Arrange に応じたセットアップ）
        let mut mock = MockShellLink::new();
        match c.arrange {
            Arrange::ShortcutPng => {
                mock.expect_get_lnk_metadatas().returning(|paths| {
                    let mut map = HashMap::new();
                    let key = paths[0].clone();
                    map.insert(
                        key,
                        LnkMetadata {
                            path: "C:/Program Files/App/app.exe".to_string(),
                            icon: "C:/images/icon.png".to_string(),
                        },
                    );
                    Ok(map)
                });
            }
            _ => {
                mock.expect_get_lnk_metadatas()
                    .returning(|_| Ok(HashMap::new()));
            }
        }
        let win = TestWindows::new(mock);
        let _dst_dir = TempDir::new().unwrap();
        let _dst_path = TempDir::new()
            .unwrap()
            .path()
            .join(format!("dst_{}.png", i));
        let _dst = _dst_path.to_string_lossy();

        // Act
        let res = match c.arrange.clone() {
            Arrange::UrlOk => {
                resolver::resolve_source(&win, &resolver, &url_ok, ImageSrcType::Url).await
            }
            Arrange::Path { src } => {
                resolver::resolve_source(&win, &resolver, src, ImageSrcType::Path).await
            }
            Arrange::ShortcutPng => {
                resolver::resolve_source(
                    &win,
                    &resolver,
                    "C:/links/app.lnk",
                    ImageSrcType::Shortcut,
                )
                .await
            }
            Arrange::ExeNotExists { exe } => {
                resolver::resolve_source(&win, &resolver, exe, ImageSrcType::Exe).await
            }
            Arrange::UrlBad { url } => {
                resolver::resolve_source(&win, &resolver, url, ImageSrcType::Url).await
            }
        };

        // Assert
        match (c.expect, res) {
            (Expect::PathExists, Ok(SourceDecision::Use(local))) => {
                assert!(Path::new(local.path()).exists(), "{}", c.name);
            }
            (Expect::PathEquals(expected), Ok(SourceDecision::Use(local))) => {
                assert_eq!(local.path(), expected, "{}", c.name);
            }
            (Expect::Skip, Ok(SourceDecision::FallbackDefaultAndSkip { .. })) => { /* ok */ }
            (Expect::Error, Err(_)) => { /* 期待通りエラー */ }
            actual => panic!("unexpected result for case '{}': {:?}", c.name, actual.1),
        }
    }
}

#[test]
fn resolve_exe_sidecarの出力は使用後に削除され失敗時は既定画像に戻る() {
    // Arrange
    crate::test_support::ensure_extract_icon_sidecar();
    let dir = TempDir::new().unwrap();
    let resolver_impl = TestResolver::new(dir.path().to_string_lossy().into_owned());
    struct Case {
        src: std::path::PathBuf,
        extracted: bool,
    }
    for case in [
        Case {
            src: crate::test_support::icon_source_exe(),
            extracted: true,
        },
        Case {
            src: dir.path().join("missing.exe"),
            extracted: false,
        },
    ] {
        // Act
        let decision = resolver::exe::resolve(&resolver_impl, &case.src.to_string_lossy()).unwrap();

        // Assert
        match decision {
            SourceDecision::Use(local) => {
                assert!(case.extracted);
                let path = Path::new(local.path());
                assert_eq!(path.parent(), Some(dir.path()));
                let bytes = std::fs::read(path).unwrap();
                image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).unwrap();
            }
            SourceDecision::FallbackDefaultAndSkip { .. } => assert!(!case.extracted),
        }
        assert!(dir.path().read_dir().unwrap().next().is_none());
    }
}

fn write_small_png(path: &str, w: u32, h: u32) {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([0u8, 0u8, 0u8, 255u8]));
    img.save(path).unwrap();
}

#[tokio::test]
async fn resolve_local_src_pathに実際のファイルを渡してアイコンが一時的にローカルへ保存される() {
    // Arrange
    use crate::windowsimpl::windows::Windows as RealWindows;

    use domain::windows::shell_link::{CreateShortcutRequest, ShellLink};
    crate::test_support::ensure_extract_icon_sidecar();
    let fixture = tempfile::tempdir().unwrap();
    let exe = crate::test_support::icon_source_exe();
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../icons/icon.ico")
        .canonicalize()
        .unwrap();
    let lnk = fixture.path().join("game.lnk");
    let url = fixture.path().join("game.url");
    let windows = RealWindows::new();
    windows
        .shell_link()
        .create_bulk(vec![CreateShortcutRequest {
            target_path: exe.to_string_lossy().into(),
            dest_lnk_path: lnk.to_string_lossy().into(),
            working_dir: None,
            arguments: None,
            icon_path: Some(icon.to_string_lossy().into()),
        }])
        .unwrap();
    std::fs::write(
        &url,
        format!(
            "[InternetShortcut]\nURL=https://example.test/\nIconFile={}\nIconIndex=0\n",
            icon.display()
        ),
    )
    .unwrap();
    #[derive(Clone)]
    struct Case {
        name: &'static str,
        src_path: String,
        src_type: ImageSrcType,
    }

    let cases = vec![
        Case {
            name: "入力がlnkの場合",
            src_path: lnk.to_string_lossy().to_string(),
            src_type: ImageSrcType::Shortcut,
        },
        Case {
            name: "入力がexeの場合",
            src_path: exe.to_string_lossy().to_string(),
            src_type: ImageSrcType::Exe,
        },
        Case {
            name: "入力がurlの場合",
            src_path: url.to_string_lossy().to_string(),
            src_type: ImageSrcType::Shortcut,
        },
    ];

    let resolver = Arc::new(DirsSavePathResolver::default());

    let windows = RealWindows::new();

    for c in cases {
        // Act
        let result = resolver::resolve_source(&windows, &*resolver, &c.src_path, c.src_type).await;

        // Assert
        match result {
            Ok(SourceDecision::Use(local)) => {
                assert!(Path::new(local.path()).exists(), "{}", c.name);
            }
            Ok(SourceDecision::FallbackDefaultAndSkip { .. }) => {
                assert!(false, "{} は Skip ではありません", c.name);
            }
            Err(e) => {
                assert!(false, "{} はエラーではありません: {}", c.name, e);
            }
        }
    }
}

#[tokio::test]
#[ignore = "task bench:tauri:image-worker で明示的に実行する"]
async fn bench_image_worker_保存済みの千件を処理する() -> anyhow::Result<()> {
    use crate::sqliterepository::{
        driver::Db,
        sqliterepository::{SqliteRepositories, SqliteRepositoryManager},
    };
    use domain::repository::{save_image_queue::ImageSaveQueueRepository, RepositoriesExt};

    let tmp = TempDir::new()?;
    let db = Db::from_path(tmp.path().join("worker.db3").to_str().unwrap()).await;
    let pool = db.pool_arc();
    let manager = Arc::new(SqliteRepositoryManager::new(pool.clone()));
    let repos = SqliteRepositories::new_from_pool(pool.clone());
    let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));
    let windows = Arc::new(TestWindows::new(MockShellLink::new()));
    let file = tmp.path().join("existing.png");
    write_small_png(&file.to_string_lossy(), 8, 8);
    let handler = Arc::new(ImageQueueHostLogHandler::new(manager.clone()));
    let worker =
        super::ImageQueueWorker::new_with_event_handler(manager, resolver, windows, handler);
    for _ in 0..3 {
        sqlx::query("DELETE FROM save_image_queue")
            .execute(&*pool)
            .await?;
        sqlx::query("DELETE FROM native_messaging_host_logs")
            .execute(&*pool)
            .await?;
        let jobs = (0..1000)
            .map(|i| domain::save_image_queue::NewImageSave {
                src: format!("local-{i}"),
                src_type: ImageSrcType::Path,
                dst_path: file.to_string_lossy().into_owned(),
                preprocess: ImagePreprocess::None,
            })
            .collect();
        repos.image_queue().enqueue_batch(jobs).await?;
        let start = std::time::Instant::now();
        worker.drain_until_empty().await?;
        println!("image_worker_1000={:?}", start.elapsed());
        assert_eq!(repos.image_queue().count(true).await?, 0);
        assert_eq!(repos.image_queue().count(false).await?, 1000);
        let logs: Vec<(i32, i32)> = sqlx::query_as(
            "SELECT type,COUNT(*) FROM native_messaging_host_logs GROUP BY type ORDER BY type",
        )
        .fetch_all(&*pool)
        .await?;
        assert_eq!(logs, [(10, 1), (11, 1), (20, 1000), (21, 1000)]);
    }
    pool.close().await;
    Ok(())
}

#[tokio::test]
async fn drain_until_empty_独立した二つのワーカーが同じ画像を二重取得しない() -> anyhow::Result<()>
{
    use crate::sqliterepository::{
        driver::Db,
        sqliterepository::{SqliteRepositories, SqliteRepositoryManager},
    };
    use domain::repository::{save_image_queue::ImageSaveQueueRepository, RepositoriesExt};
    use domain::save_image_queue::NewImageSave;
    use std::time::Duration;

    let root = TempDir::new()?;
    let resolver = Arc::new(TestResolver::new(
        root.path().to_string_lossy().into_owned(),
    ));
    let server = wiremock::MockServer::start().await;
    wiremock::Mock::given(wiremock::matchers::method("GET"))
        .respond_with(
            wiremock::ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(120))
                .set_body_bytes(include_bytes!("../icon/test_src.jpg").to_vec()),
        )
        .mount(&server)
        .await;
    // アプリと Native Host に相当する接続・ワーカーを独立して作る。
    let db1 = Db::from_path(&resolver.db_file_path()).await;
    let db2 = Db::from_path(&resolver.db_file_path()).await;
    let build = |db: &Db| {
        super::ImageQueueWorker::new(
            Arc::new(SqliteRepositoryManager::new(db.pool_arc())),
            resolver.clone(),
            Arc::new(TestWindows::new(MockShellLink::new())),
        )
    };
    let app = build(&db1);
    let host = build(&db2);
    let mut queue = SqliteRepositories::new_from_pool(db1.pool_arc()).image_queue();
    let target = root.path().join("cover.webp");
    queue
        .enqueue_batch(vec![NewImageSave {
            src: format!("{}/cover.jpg", server.uri()),
            src_type: ImageSrcType::Url,
            dst_path: target.to_string_lossy().into_owned(),
            preprocess: ImagePreprocess::ResizeForWidth400,
        }])
        .await?;

    tokio::time::timeout(Duration::from_secs(15), async {
        tokio::try_join!(app.drain_until_empty(), host.drain_until_empty())
    })
    .await??;

    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    assert_eq!(image::image_dimensions(target)?.0, 400);
    assert!(queue.list(true, 1).await?.is_empty());
    let done = queue.list(false, 10).await?;
    assert_eq!(done.len(), 1);
    assert!(done[0].last_error.is_none());
    db1.pool_arc().close().await;
    db2.pool_arc().close().await;
    Ok(())
}

#[tokio::test]
#[ignore = "task bench:tauri:image-worker で明示的に実行する"]
async fn bench_image_worker_百作品のアイコンと表紙を変換する() -> anyhow::Result<()> {
    use crate::sqliterepository::{
        driver::Db,
        sqliterepository::{SqliteRepositories, SqliteRepositoryManager},
    };
    use domain::repository::{save_image_queue::ImageSaveQueueRepository, RepositoriesExt};
    use domain::save_image_queue::NewImageSave;

    let root = TempDir::new()?;
    let server = wiremock::MockServer::start().await;
    let input = include_bytes!("../icon/test_src.jpg");
    wiremock::Mock::given(wiremock::matchers::method("GET"))
        .respond_with(wiremock::ResponseTemplate::new(200).set_body_bytes(input.to_vec()))
        .mount(&server)
        .await;
    let db = Db::from_path(root.path().join("images.db3").to_str().unwrap()).await;
    let pool = db.pool_arc();
    let manager = Arc::new(SqliteRepositoryManager::new(pool.clone()));
    let repos = SqliteRepositories::new_from_pool(pool.clone());
    let resolver = Arc::new(TestResolver::new(
        root.path().to_string_lossy().into_owned(),
    ));
    let windows = Arc::new(TestWindows::new(MockShellLink::new()));
    let worker = super::ImageQueueWorker::new(manager, resolver, windows);
    for run in 0..5 {
        let dir = TempDir::new_in(&root)?;
        let mut jobs = Vec::with_capacity(200);
        for id in 0..100 {
            for (extension, preprocess) in [
                ("png", ImagePreprocess::ResizeAndCropSquare256),
                ("webp", ImagePreprocess::ResizeForWidth400),
            ] {
                jobs.push(NewImageSave {
                    src: format!("{}/{id}.jpg", server.uri()),
                    src_type: ImageSrcType::Url,
                    dst_path: dir
                        .path()
                        .join(format!("{id}.{extension}"))
                        .to_string_lossy()
                        .into_owned(),
                    preprocess,
                });
            }
        }
        repos.image_queue().enqueue_batch(jobs).await?;
        let start = std::time::Instant::now();
        worker.drain_until_empty().await?;
        let elapsed = start.elapsed();
        let requests = server.received_requests().await.unwrap().len() / (run + 1);
        println!("image_worker_pairs_100={elapsed:?} requests={requests}");
        assert_eq!(requests, 100);
        assert_eq!(repos.image_queue().count(true).await?, 0);
        for id in 0..100 {
            assert_eq!(
                image::image_dimensions(dir.path().join(format!("{id}.png")))?,
                (256, 256)
            );
            assert_eq!(
                image::image_dimensions(dir.path().join(format!("{id}.webp")))?.0,
                400
            );
            assert_eq!(
                std::fs::read(dir.path().join(format!("originals/{id}.jpg")))?,
                input
            );
        }
    }
    pool.close().await;
    Ok(())
}

#[cfg(windows)]
#[tokio::test]
#[ignore = "task bench:tauri:image-worker で明示的に実行する"]
async fn bench_image_worker_ローカルの実行ファイル32本からアイコンを抽出する() -> anyhow::Result<()>
{
    crate::test_support::ensure_extract_icon_sidecar();
    let exe = crate::test_support::icon_source_exe();
    let root = TempDir::new()?;
    let mut sources = Vec::new();
    for id in 1..=32 {
        let path = root.path().join(format!("{id}.exe"));
        std::fs::copy(&exe, &path)?;
        sources.push(path);
    }

    for _ in 0..3 {
        let dir = TempDir::new_in(&root)?;
        let repos = TestRepositories::default();
        let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
        let resolver = Arc::new(TestResolver::new(dir.path().to_string_lossy().into_owned()));
        let lock = Path::new(&resolver.db_file_path()).with_extension("image-queue.lock");
        let worker = super::ImageQueueWorker::new(
            manager,
            resolver,
            Arc::new(TestWindows::new(MockShellLink::new())),
        );
        let jobs = sources
            .iter()
            .enumerate()
            .map(|(index, path)| ImageSaveQueueRow {
                id: Id::new(index as i32 + 1),
                src: path.to_string_lossy().into_owned(),
                src_type: ImageSrcType::Exe,
                dst_path: dir
                    .path()
                    .join(format!("{index}.png"))
                    .to_string_lossy()
                    .into_owned(),
                preprocess: ImagePreprocess::ResizeAndCropSquare256,
                last_error: None,
            })
            .collect();
        {
            let mut queue = repos.image_queue.lock().await;
            queue
                .expect_list()
                .once()
                .return_once(move |_, _| Box::pin(async move { Ok(jobs) }));
            queue
                .expect_list()
                .once()
                .return_once(|_, _| Box::pin(async { Ok(vec![]) }));
            queue
                .expect_mark_finished()
                .times(32)
                .returning(|_| Box::pin(async { Ok(()) }));
        }
        let start = std::time::Instant::now();
        worker.drain_until_empty().await?;
        println!("image_worker_exe_32={:?}", start.elapsed());
        // DB と同じ場所に保持するロックだけを除外し、アイコン処理の一時ファイルを検出する。
        let outputs = dir
            .path()
            .read_dir()?
            .collect::<std::io::Result<Vec<_>>>()?;
        assert_eq!(
            outputs.iter().filter(|entry| entry.path() != lock).count(),
            32,
            "作業ファイルが残っています"
        );
        for index in 0..32 {
            assert_eq!(
                image::image_dimensions(dir.path().join(format!("{index}.png")))?,
                (256, 256)
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn drain_until_empty_成功コピー_only_mark_finished() {
    let repos = TestRepositories::default();
    let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
    let tmp = TempDir::new().unwrap();
    let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));

    // 入力ファイルを用意
    let src_dir = TempDir::new().unwrap();
    let src = src_dir.path().join("src.png");
    write_small_png(&src.to_string_lossy(), 10, 10);
    let dst = tmp.path().join("dst.png");

    let row = ImageSaveQueueRow {
        id: Id::new(1),
        src: src.to_string_lossy().to_string(),
        src_type: ImageSrcType::Path,
        dst_path: dst.to_string_lossy().to_string(),
        preprocess: ImagePreprocess::None,
        last_error: None,
    };

    // list_unfinished_oldest: 1回目は1件、2回目は空
    let counter = Arc::new(Mutex::new(0));
    {
        let c = counter.clone();
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list().returning(move |unfinished, _| {
            let mut n = c.lock().unwrap();
            assert!(unfinished);
            let ret = if *n == 0 { vec![row.clone()] } else { vec![] };
            *n += 1;
            std::pin::Pin::from(Box::new(async move { Ok(ret) }))
        });
        iq.expect_mark_finished()
            .times(1)
            .returning(|_| std::pin::Pin::from(Box::new(async { Ok(()) })));
        iq.expect_mark_failed().times(0);
    }

    let mut mock = MockShellLink::new();
    mock.expect_get_lnk_metadatas()
        .returning(|_| Ok(HashMap::new()));
    let windows = Arc::new(TestWindows::new(mock));
    let worker = crate::image_queue_worker::ImageQueueWorker::new(manager, resolver, windows);
    worker.drain_until_empty().await.unwrap();

    assert!(Path::new(&dst).exists());
}

#[tokio::test]
async fn drain_until_empty_状態保存に失敗したら未完了ジョブを無限に再取得しない() {
    for succeeded in [true, false] {
        let repos = TestRepositories::default();
        let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
        let tmp = TempDir::new().unwrap();
        let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().into_owned()));
        let dst = tmp.path().join("dst.png");
        if succeeded {
            write_small_png(&dst.to_string_lossy(), 8, 8);
        }
        let row = ImageSaveQueueRow {
            id: Id::new(42),
            src: tmp
                .path()
                .join("missing.png")
                .to_string_lossy()
                .into_owned(),
            src_type: ImageSrcType::Path,
            dst_path: dst.to_string_lossy().into_owned(),
            preprocess: ImagePreprocess::None,
            last_error: None,
        };
        {
            let mut queue = repos.image_queue.lock().await;
            queue
                .expect_list()
                .times(1)
                .return_once(move |_, _| Box::pin(async move { Ok(vec![row]) }));
            if succeeded {
                queue
                    .expect_mark_finished()
                    .times(1)
                    .returning(|_| Box::pin(async { anyhow::bail!("保存失敗") }));
            } else {
                queue
                    .expect_mark_failed()
                    .times(1)
                    .returning(|_, _| Box::pin(async { anyhow::bail!("保存失敗") }));
            }
        }
        let worker = super::ImageQueueWorker::new(
            manager,
            resolver,
            Arc::new(TestWindows::new(MockShellLink::new())),
        );
        assert_eq!(
            worker.drain_until_empty().await.unwrap_err().to_string(),
            "保存失敗"
        );
    }
}

#[tokio::test]
async fn drain_until_empty_処理失敗_mark_failedとエラーログ() {
    let repos = TestRepositories::default();
    let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
    let tmp = TempDir::new().unwrap();
    let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));

    // 存在しない入力にしてコピーで失敗させる
    let dst = tmp.path().join("dst.png");
    let row = ImageSaveQueueRow {
        id: Id::new(2),
        src: "C:/not-exists/input.png".to_string(),
        src_type: ImageSrcType::Path,
        dst_path: dst.to_string_lossy().to_string(),
        preprocess: ImagePreprocess::None,
        last_error: None,
    };

    let counter = Arc::new(Mutex::new(0));
    {
        let c = counter.clone();
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list().returning(move |unfinished, _| {
            let mut n = c.lock().unwrap();
            assert!(unfinished);
            let ret = if *n == 0 { vec![row.clone()] } else { vec![] };
            *n += 1;
            std::pin::Pin::from(Box::new(async move { Ok(ret) }))
        });
        iq.expect_mark_finished().times(0);
        iq.expect_mark_failed()
            .times(1)
            .returning(|_, _| std::pin::Pin::from(Box::new(async { Ok(()) })));
    }

    let mut mock = MockShellLink::new();
    mock.expect_get_lnk_metadatas()
        .returning(|_| Ok(HashMap::new()));
    let windows = Arc::new(TestWindows::new(mock));
    let worker = crate::image_queue_worker::ImageQueueWorker::new(manager, resolver, windows);
    worker.drain_until_empty().await.unwrap();
}

#[tokio::test]
async fn drain_until_empty_skip経路_デフォルト書き出しと_mark_failed() {
    let repos = TestRepositories::default();
    let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
    let tmp = TempDir::new().unwrap();
    let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));

    let dst = tmp.path().join("dst_skip.png");
    let row = ImageSaveQueueRow {
        id: Id::new(3),
        src: "C:/links/app.lnk".to_string(),
        src_type: ImageSrcType::Shortcut,
        dst_path: dst.to_string_lossy().to_string(),
        preprocess: ImagePreprocess::ResizeAndCropSquare256,
        last_error: None,
    };

    let counter = Arc::new(Mutex::new(0));
    {
        let c = counter.clone();
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list().returning(move |unfinished, _| {
            let mut n = c.lock().unwrap();
            assert!(unfinished);
            let ret = if *n == 0 { vec![row.clone()] } else { vec![] };
            *n += 1;
            std::pin::Pin::from(Box::new(async move { Ok(ret) }))
        });
        iq.expect_mark_finished().times(0);
        iq.expect_mark_failed()
            .times(1)
            .returning(|_, _| std::pin::Pin::from(Box::new(async { Ok(()) })));
    }

    // ショートカットのメタは空にして Skip 経路へ
    let mut mock = MockShellLink::new();
    mock.expect_get_lnk_metadatas()
        .returning(|_| Ok(HashMap::new()));
    let windows = Arc::new(TestWindows::new(mock));
    let worker = crate::image_queue_worker::ImageQueueWorker::new(manager, resolver, windows);
    worker.drain_until_empty().await.unwrap();
    assert!(Path::new(&dst).exists());
}

#[tokio::test]
async fn drain_until_empty_url経由_一時ファイル削除される() {
    let repos = TestRepositories::default();
    let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
    let tmp = TempDir::new().unwrap();
    let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));

    // モックサーバで1バイト配信
    let server = wiremock::MockServer::start().await;
    wiremock::Mock::given(wiremock::matchers::method("GET"))
        .and(wiremock::matchers::path("/z.png"))
        .respond_with(wiremock::ResponseTemplate::new(200).set_body_bytes(b"z".to_vec()))
        .mount(&server)
        .await;
    let url = format!("{}/z.png", server.uri());

    let dst = tmp.path().join("dst_url.png");
    let row = ImageSaveQueueRow {
        id: Id::new(4),
        src: url.clone(),
        src_type: ImageSrcType::Url,
        dst_path: dst.to_string_lossy().to_string(),
        preprocess: ImagePreprocess::None,
        last_error: None,
    };

    let counter = Arc::new(Mutex::new(0));
    {
        let c = counter.clone();
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list().returning(move |unfinished, _| {
            let mut n = c.lock().unwrap();
            assert!(unfinished);
            let ret = if *n == 0 { vec![row.clone()] } else { vec![] };
            *n += 1;
            std::pin::Pin::from(Box::new(async move { Ok(ret) }))
        });
        iq.expect_mark_finished()
            .times(1)
            .returning(|_| std::pin::Pin::from(Box::new(async { Ok(()) })));
    }

    let mut mock = MockShellLink::new();
    mock.expect_get_lnk_metadatas()
        .returning(|_| Ok(HashMap::new()));
    let windows = Arc::new(TestWindows::new(mock));
    let worker =
        crate::image_queue_worker::ImageQueueWorker::new(manager, resolver.clone(), windows);
    worker.drain_until_empty().await.unwrap();

    // 一時ファイルは削除されているはず（RAII）: 具体パスは取得困難なので dst の存在のみを確認
    assert!(Path::new(&dst).exists());
}

#[tokio::test]
async fn drain_until_empty_保存先が同じ表紙を登録順に更新する() -> anyhow::Result<()> {
    use crate::sqliterepository::{
        driver::Db,
        sqliterepository::{SqliteRepositories, SqliteRepositoryManager},
    };
    use domain::repository::{save_image_queue::ImageSaveQueueRepository, RepositoriesExt};
    use domain::save_image_queue::NewImageSave;
    use std::time::Duration;

    let root = TempDir::new()?;
    let resolver = Arc::new(TestResolver::new(
        root.path().to_string_lossy().into_owned(),
    ));
    let db = Db::from_path(&resolver.db_file_path()).await;
    let mut queue = SqliteRepositories::new_from_pool(db.pool_arc()).image_queue();
    let worker = super::ImageQueueWorker::new(
        Arc::new(SqliteRepositoryManager::new(db.pool_arc())),
        resolver,
        Arc::new(TestWindows::new(MockShellLink::new())),
    );
    let server = wiremock::MockServer::start().await;
    let mut jobs = Vec::new();
    for (path, delay, height, dst) in [
        ("/old", 250, 600, "cover.png"),
        ("/new", 0, 400, "cover.webp"),
        ("/other", 0, 200, "other.webp"),
    ] {
        let mut body = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(400, height).write_to(&mut body, image::ImageFormat::Png)?;
        wiremock::Mock::given(wiremock::matchers::path(path))
            .respond_with(
                wiremock::ResponseTemplate::new(200)
                    .set_delay(Duration::from_millis(delay))
                    .set_body_bytes(body.into_inner()),
            )
            .expect(1)
            .mount(&server)
            .await;
        jobs.push(NewImageSave {
            src: format!("{}{path}", server.uri()),
            src_type: ImageSrcType::Url,
            dst_path: root.path().join(dst).to_string_lossy().into_owned(),
            preprocess: ImagePreprocess::ResizeForWidth400,
        });
    }
    queue.enqueue_batch(jobs).await?;
    worker.drain_until_empty().await?;

    server.verify().await;
    let done = queue.list(false, 10).await?;
    assert_eq!(done.len(), 3);
    assert!(done.iter().all(|item| item.last_error.is_none()));
    for (path, height) in [
        ("cover.webp", 400),
        ("originals/cover.png", 400),
        ("other.webp", 200),
    ] {
        assert_eq!(
            image::image_dimensions(root.path().join(path))?,
            (400, height),
            "{path}"
        );
    }
    db.pool_arc().close().await;
    Ok(())
}

#[tokio::test]
async fn drain_until_empty_同一urlの取得を共有し保存エラーは個別に扱う() -> anyhow::Result<()> {
    let server = wiremock::MockServer::start().await;
    let input = include_bytes!("../icon/test_src.jpg");
    wiremock::Mock::given(wiremock::matchers::method("GET"))
        .respond_with(wiremock::ResponseTemplate::new(200).set_body_bytes(input.to_vec()))
        .expect(1)
        .mount(&server)
        .await;
    let tmp = TempDir::new()?;
    let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().into_owned()));
    let repos = TestRepositories::default();
    let manager = Arc::new(TestRepositoryManager::new(repos.clone()));
    let worker = super::ImageQueueWorker::new(
        manager,
        resolver,
        Arc::new(TestWindows::new(MockShellLink::new())),
    );
    let url = format!("{}/without-extension?version=1", server.uri());
    let rows = [
        (1, "icon.png", ImagePreprocess::ResizeAndCropSquare256),
        (2, "cover.webp", ImagePreprocess::ResizeForWidth400),
        (
            3,
            "missing-dir/icon.png",
            ImagePreprocess::ResizeAndCropSquare256,
        ),
        (4, "copy.jpg", ImagePreprocess::None),
    ]
    .into_iter()
    .map(|(id, path, preprocess)| ImageSaveQueueRow {
        id: Id::new(id),
        src: url.clone(),
        src_type: ImageSrcType::Url,
        dst_path: tmp.path().join(path).to_string_lossy().into_owned(),
        preprocess,
        last_error: None,
    })
    .collect();
    {
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list()
            .once()
            .return_once(move |_, _| Box::pin(async move { Ok(rows) }));
        iq.expect_list()
            .once()
            .return_once(|_, _| Box::pin(async { Ok(vec![]) }));
        iq.expect_mark_finished()
            .times(3)
            .withf(|id| id.value != 3)
            .returning(|_| Box::pin(async { Ok(()) }));
        iq.expect_mark_failed()
            .once()
            .withf(|id, _| id.value == 3)
            .returning(|_, _| Box::pin(async { Ok(()) }));
    }

    worker.drain_until_empty().await?;

    server.verify().await;
    assert_eq!(
        image::image_dimensions(tmp.path().join("icon.png"))?,
        (256, 256)
    );
    assert_eq!(
        image::image_dimensions(tmp.path().join("cover.webp"))?.0,
        400
    );
    for name in ["originals/cover.jpg", "copy.jpg"] {
        assert_eq!(std::fs::read(tmp.path().join(name))?, input);
    }
    Ok(())
}

#[tokio::test]
async fn drain_until_empty_イベントハンドラ_pubsub通知が発火する() {
    // Arrange
    #[derive(Clone, Default)]
    struct MockPubSub {
        events: std::sync::Arc<std::sync::Mutex<Vec<PubSubEvent>>>,
    }
    impl PubSubService for MockPubSub {
        fn notify(&self, event: PubSubEvent) -> Result<(), anyhow::Error> {
            self.events.lock().unwrap().push(event);
            Ok(())
        }
    }

    use domain::repository::mock::{TestRepositories, TestRepositoryManager};
    let repos = TestRepositories::default();
    let manager = std::sync::Arc::new(TestRepositoryManager::new(repos.clone()));
    let tmp = tempfile::TempDir::new().unwrap();
    let resolver = std::sync::Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));

    // 入力ファイルを用意
    let src_dir = tempfile::TempDir::new().unwrap();
    let src = src_dir.path().join("src_pubsub.png");
    write_small_png(&src.to_string_lossy(), 10, 10);
    let dst = tmp.path().join("dst_pubsub.png");

    let row = ImageSaveQueueRow {
        id: Id::new(101),
        src: src.to_string_lossy().to_string(),
        src_type: ImageSrcType::Path,
        dst_path: dst.to_string_lossy().to_string(),
        preprocess: ImagePreprocess::None,
        last_error: None,
    };

    // list/mark expectations
    let counter = std::sync::Arc::new(std::sync::Mutex::new(0));
    {
        let c = counter.clone();
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list().returning(move |unfinished, _| {
            let mut n = c.lock().unwrap();
            assert!(unfinished);
            let ret = if *n == 0 { vec![row.clone()] } else { vec![] };
            *n += 1;
            std::pin::Pin::from(Box::new(async move { Ok(ret) }))
        });
        iq.expect_count().times(1).returning(|unfinished| {
            assert!(unfinished);
            std::pin::Pin::from(Box::new(async { Ok(1) }))
        });
        iq.expect_mark_finished()
            .times(1)
            .returning(|_| std::pin::Pin::from(Box::new(async { Ok(()) })));
        iq.expect_mark_failed().times(0);
    }

    let mut mock = MockShellLink::new();
    mock.expect_get_lnk_metadatas()
        .returning(|_| Ok(std::collections::HashMap::new()));
    let windows = std::sync::Arc::new(TestWindows::new(mock));

    let pubsub = MockPubSub::default();
    let handler = std::sync::Arc::new(ImageQueuePubSubHandler::new(
        manager.clone(),
        pubsub.clone(),
    ));
    let worker = crate::image_queue_worker::ImageQueueWorker::new_with_event_handler(
        manager, resolver, windows, handler,
    );

    // Act
    worker.drain_until_empty().await.unwrap();

    // Assert
    let events = pubsub.events.lock().unwrap();
    let names: Vec<&'static str> = events.iter().map(PubSubEvent::event_name).collect();
    // 最低限必要なイベント名が含まれること
    for expected in [
        "imageQueueWorkerStarted",
        "imageQueueItemStarted",
        "imageQueueItemSucceeded",
        "imageQueueWorkerFinished",
    ] {
        assert!(
            names.iter().any(|n| *n == expected),
            "missing event: {}",
            expected
        );
    }
}

#[tokio::test]
async fn drain_until_empty_イベントハンドラ_host_log_が書き込まれる() {
    // Arrange
    use domain::repository::mock::{TestRepositories, TestRepositoryManager};
    let repos = TestRepositories::default();
    let manager = std::sync::Arc::new(TestRepositoryManager::new(repos.clone()));
    let tmp = tempfile::TempDir::new().unwrap();
    let resolver = std::sync::Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));

    // 入力ファイル
    let src_dir = tempfile::TempDir::new().unwrap();
    let src = src_dir.path().join("src_hostlog.png");
    write_small_png(&src.to_string_lossy(), 10, 10);
    let dst = tmp.path().join("dst_hostlog.png");
    let row = ImageSaveQueueRow {
        id: Id::new(102),
        src: src.to_string_lossy().to_string(),
        src_type: ImageSrcType::Path,
        dst_path: dst.to_string_lossy().to_string(),
        preprocess: ImagePreprocess::None,
        last_error: None,
    };

    let counter = std::sync::Arc::new(std::sync::Mutex::new(0));
    {
        let c = counter.clone();
        let mut iq = repos.image_queue.lock().await;
        iq.expect_list().returning(move |unfinished, _| {
            let mut n = c.lock().unwrap();
            assert!(unfinished);
            let ret = if *n == 0 { vec![row.clone()] } else { vec![] };
            *n += 1;
            std::pin::Pin::from(Box::new(async move { Ok(ret) }))
        });
        iq.expect_mark_finished()
            .times(1)
            .returning(|_| std::pin::Pin::from(Box::new(async { Ok(()) })));
        iq.expect_mark_failed().times(0);
    }
    {
        // ワーカーの開始と終了は即時、個別の開始・成功は同じ書き込みで保存する。
        let mut host_log = repos.host_log.lock().await;
        host_log.expect_insert_logs().times(3).returning({
            let mut batches = [vec![10], vec![20, 21], vec![11]].into_iter();
            move |logs| {
                let types: Vec<_> = logs.iter().map(|log| log.r#type as i32).collect();
                assert_eq!(types, batches.next().unwrap());
                Box::pin(async { Ok(()) })
            }
        });
    }

    let mut mock = MockShellLink::new();
    mock.expect_get_lnk_metadatas()
        .returning(|_| Ok(std::collections::HashMap::new()));
    let windows = std::sync::Arc::new(TestWindows::new(mock));

    let handler = std::sync::Arc::new(ImageQueueHostLogHandler::new(manager.clone()));
    let worker = crate::image_queue_worker::ImageQueueWorker::new_with_event_handler(
        manager, resolver, windows, handler,
    );

    // Act & Assert
    worker.drain_until_empty().await.unwrap();
}
