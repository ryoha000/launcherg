use super::*;

struct Config {
    resources: PathBuf,
    data: PathBuf,
}
impl AppConfigProvider for Config {
    fn get_app_config_dir(&self) -> String {
        self.data.to_string_lossy().into()
    }
    fn get_resource_dir(&self) -> Result<PathBuf, io::Error> {
        Ok(self.resources.clone())
    }
}

#[tokio::test]
async fn 配布物だけで拡張を展開し公開鍵から固定のidを取得できる() {
    let temp = tempfile::tempdir().unwrap();
    let resources = temp.path().join("installed resources");
    let source = resources.join("integrations/browser-extension");
    fs::create_dir_all(source.join("background")).unwrap();
    fs::write(
        source.join("manifest.json"),
        include_str!("../../../browser-extension/manifest.json"),
    )
    .unwrap();
    fs::write(source.join("background/background.js"), b"test").unwrap();
    let installer = ExtensionInstallerUseCase::new(Arc::new(Config {
        resources,
        data: temp.path().join("user data"),
    }));
    let info = installer.get_extension_manifest_info().await.unwrap();
    assert_eq!(info.extension_id.len(), 32);
    assert!(info
        .extension_id
        .bytes()
        .all(|b| (b'a'..=b'p').contains(&b)));
    let package = installer.generate_extension_package().await.unwrap();
    let mut zip = zip::ZipArchive::new(fs::File::open(&package.package_path).unwrap()).unwrap();
    assert!(zip.by_name("background/background.js").is_ok());
    let destination = installer.copy_extension_for_development().await.unwrap();
    assert_eq!(
        fs::read(Path::new(&destination).join("background/background.js")).unwrap(),
        b"test"
    );
    // Invalid IDs cannot reach registry writes or launch an external command.
    assert!(installer
        .setup_native_messaging_host(Some("invalid-id".into()))
        .await
        .is_err());
}

#[test]
fn 公開鍵のidはchromeのsha256アルゴリズムと一致する() {
    // SHA256("abc") starts with ba7816bf8f01cfea414140de5dae2223.
    assert_eq!(
        extension_id_from_key("YWJj").unwrap(),
        "lkhibglpipabmpokebebeanofnkocccd"
    );
    assert!(extension_id_from_key("?").is_err());
    assert!(extension_id_from_key("").is_err());
}

#[test]
fn stage_native_host_同じビルドを再利用し異なるビルドは既存ファイルを残す() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("bundled-host.exe");
    let version_dir = temp.path().join("0.4.0");
    fs::write(&source, b"first build").unwrap();
    let first = stage_native_host(&source, &version_dir).unwrap();
    assert_eq!(stage_native_host(&source, &version_dir).unwrap(), first);

    let _running_host = fs::File::open(&first).unwrap();
    fs::write(&source, b"second build").unwrap();
    let second = stage_native_host(&source, &version_dir).unwrap();
    assert_ne!(first, second);
    assert_eq!(fs::read(first).unwrap(), b"first build");
    assert_eq!(fs::read(second).unwrap(), b"second build");
}

#[tokio::test]
async fn refresh_existing_integration_設定済みの連携だけを更新する() {
    let temp = tempfile::tempdir().unwrap();
    let resources = temp.path().join("resources");
    let source = resources.join("integrations/browser-extension");
    let data = temp.path().join("data");
    fs::create_dir_all(source.join("background")).unwrap();
    fs::write(
        source.join("manifest.json"),
        include_str!("../../../browser-extension/manifest.json"),
    )
    .unwrap();
    fs::write(source.join("background/background.js"), b"new extension").unwrap();
    fs::write(
        resources.join("integrations/native-messaging-host.exe"),
        b"new host",
    )
    .unwrap();
    let installer = ExtensionInstallerUseCase::new(Arc::new(Config { resources, data }));

    assert!(!installer.refresh_existing_integration().await.unwrap());
    assert!(!installer.get_package_dir().exists());

    let extension_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let installed = installer.get_dev_extension_path();
    fs::create_dir_all(installed.join("background")).unwrap();
    fs::write(installed.join("manifest.json"), b"old manifest").unwrap();
    fs::write(installed.join("background/background.js"), b"old extension").unwrap();
    let host_manifest = installer
        .get_package_dir()
        .join("native-messaging-manifest.json");
    fs::write(
        &host_manifest,
        format!(r#"{{"allowed_origins":["chrome-extension://{extension_id}/"]}}"#),
    )
    .unwrap();

    assert!(installer.refresh_existing_integration().await.unwrap());
    assert_eq!(
        fs::read(installed.join("background/background.js")).unwrap(),
        b"new extension"
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&host_manifest).unwrap()).unwrap();
    assert_eq!(
        manifest["allowed_origins"][0],
        format!("chrome-extension://{extension_id}/")
    );
    assert_eq!(
        fs::read(manifest["path"].as_str().unwrap()).unwrap(),
        b"new host"
    );
    assert!(installer.refresh_existing_integration().await.unwrap());
}
