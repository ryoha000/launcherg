use base64::Engine;
use derive_new::new;
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, Manager};
#[cfg(windows)]
use winreg::{enums::*, RegKey};

const HOST_NAME: &str = "moe.ryoha.launcherg.extension_host";
const REGISTRY_KEYS: [(&str, &str); 2] = [
    (
        "Chrome",
        "SOFTWARE\\Google\\Chrome\\NativeMessagingHosts\\moe.ryoha.launcherg.extension_host",
    ),
    (
        "Edge",
        "SOFTWARE\\Microsoft\\Edge\\NativeMessagingHosts\\moe.ryoha.launcherg.extension_host",
    ),
];

pub trait AppConfigProvider {
    fn get_app_config_dir(&self) -> String;
    fn get_resource_dir(&self) -> Result<PathBuf, io::Error>;
}
impl AppConfigProvider for AppHandle {
    fn get_app_config_dir(&self) -> String {
        DirsSavePathResolver::default().root_dir()
    }
    fn get_resource_dir(&self) -> Result<PathBuf, io::Error> {
        self.path().resource_dir().map_err(io::Error::other)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionPackageInfo {
    pub version: String,
    pub package_path: String,
    pub manifest_info: ExtensionManifestInfo,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifestInfo {
    pub name: String,
    pub version: String,
    pub extension_id: String,
    pub description: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryKeyInfo {
    pub browser: String,
    pub key_path: String,
    pub value: Option<String>,
    pub exists: bool,
}
#[derive(Debug, thiserror::Error)]
pub enum ExtensionInstallerError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("{0}")]
    Package(String),
}

pub fn extension_id_from_key(key: &str) -> Result<String, ExtensionInstallerError> {
    let der = base64::engine::general_purpose::STANDARD
        .decode(key)
        .map_err(|e| {
            ExtensionInstallerError::Package(format!("拡張機能の公開鍵が不正です: {e}"))
        })?;
    if der.is_empty() {
        return Err(ExtensionInstallerError::Package(
            "拡張機能の公開鍵が空です".into(),
        ));
    }
    Ok(Sha256::digest(der)[..16]
        .iter()
        .flat_map(|byte| {
            [
                char::from(b'a' + (byte >> 4)),
                char::from(b'a' + (byte & 15)),
            ]
        })
        .collect())
}

#[derive(new)]
pub struct ExtensionInstallerUseCase<T: AppConfigProvider> {
    config_provider: Arc<T>,
}

impl<T: AppConfigProvider> ExtensionInstallerUseCase<T> {
    fn bundled_dir(&self) -> Result<PathBuf, ExtensionInstallerError> {
        Ok(self
            .config_provider
            .get_resource_dir()?
            .join("integrations"))
    }
    pub fn get_package_dir(&self) -> PathBuf {
        PathBuf::from(self.config_provider.get_app_config_dir()).join("browser-extension")
    }
    pub fn get_package_path(&self) -> PathBuf {
        self.get_package_dir().join("launcherg-extension.zip")
    }
    pub fn get_dev_extension_path(&self) -> PathBuf {
        // Stable path keeps the unpacked extension's browser registration valid on updates.
        self.get_package_dir().join("dev-extension")
    }
    pub fn is_dev_extension_available(&self) -> bool {
        self.get_dev_extension_path()
            .join("manifest.json")
            .is_file()
    }
    pub fn is_package_available(&self) -> bool {
        self.get_package_path().is_file()
    }
    pub fn get_package_size(&self) -> Result<u64, ExtensionInstallerError> {
        Ok(fs::metadata(self.get_package_path())?.len())
    }
    pub fn get_extension_manifest_info(
        &self,
    ) -> Result<ExtensionManifestInfo, ExtensionInstallerError> {
        let path = self.bundled_dir()?.join("browser-extension/manifest.json");
        let manifest: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
        let field = |name: &str| -> Result<String, ExtensionInstallerError> {
            manifest[name].as_str().map(str::to_owned).ok_or_else(|| {
                ExtensionInstallerError::Package(format!("拡張機能の{name}がありません"))
            })
        };
        Ok(ExtensionManifestInfo {
            name: field("name")?,
            version: field("version")?,
            extension_id: extension_id_from_key(&field("key")?)?,
            description: field("description")?,
        })
    }
    pub fn generate_extension_package(
        &self,
    ) -> Result<ExtensionPackageInfo, ExtensionInstallerError> {
        let manifest_info = self.get_extension_manifest_info()?;
        let source = self.bundled_dir()?.join("browser-extension");
        fs::create_dir_all(self.get_package_dir())?;
        let mut temp = tempfile::NamedTempFile::new_in(self.get_package_dir())?;
        {
            let mut archive = zip::ZipWriter::new(temp.as_file_mut());
            let options = zip::write::FileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for entry in walkdir::WalkDir::new(&source).sort_by_file_name() {
                let entry = entry.map_err(|e| ExtensionInstallerError::Package(e.to_string()))?;
                if entry.file_type().is_file() {
                    let relative = entry
                        .path()
                        .strip_prefix(&source)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    archive.start_file(relative, options)?;
                    io::copy(&mut fs::File::open(entry.path())?, &mut archive)?;
                }
            }
            archive.finish()?;
        }
        temp.persist(self.get_package_path()).map_err(|e| e.error)?;
        Ok(ExtensionPackageInfo {
            version: manifest_info.version.clone(),
            package_path: self.get_package_path().to_string_lossy().into(),
            manifest_info,
        })
    }
    pub fn copy_extension_for_development(&self) -> Result<String, ExtensionInstallerError> {
        self.get_extension_manifest_info()?;
        let source = self.bundled_dir()?.join("browser-extension");
        let destination = self.get_dev_extension_path();
        copy_directory(&source, &destination)?;
        Ok(destination.to_string_lossy().into())
    }

    /// Refresh an existing browser integration after an application update.
    /// Initial browser registration remains an explicit user action.
    pub fn refresh_existing_integration(&self) -> Result<bool, ExtensionInstallerError> {
        let manifest_path = self
            .get_package_dir()
            .join("native-messaging-manifest.json");
        if !manifest_path.is_file() {
            return Ok(false);
        }

        let existing = fs::read(&manifest_path)?;
        let manifest: serde_json::Value = serde_json::from_slice(&existing)?;
        let extension_id = manifest["allowed_origins"]
            .as_array()
            .and_then(|origins| origins.first())
            .and_then(|origin| origin.as_str())
            .and_then(|origin| origin.strip_prefix("chrome-extension://"))
            .and_then(|origin| origin.strip_suffix('/'))
            .ok_or_else(|| ExtensionInstallerError::Package("連携設定の拡張IDが不正です".into()))?
            .to_owned();

        self.write_native_host_manifest(Some(extension_id), Some(&existing))?;
        if self.is_dev_extension_available() {
            self.copy_extension_for_development()?;
        }
        Ok(true)
    }
    pub fn setup_native_messaging_host(
        &self,
        extension_id: Option<String>,
    ) -> Result<String, ExtensionInstallerError> {
        let manifest_path = self.write_native_host_manifest(extension_id, None)?;
        self.register_host(&manifest_path)?;
        Ok("Chrome / Edge の連携設定が完了しました".into())
    }

    fn write_native_host_manifest(
        &self,
        extension_id: Option<String>,
        existing: Option<&[u8]>,
    ) -> Result<PathBuf, ExtensionInstallerError> {
        let info = self.get_extension_manifest_info()?;
        let extension_id = extension_id.unwrap_or(info.extension_id);
        if extension_id.len() != 32 || !extension_id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
            return Err(ExtensionInstallerError::Package(
                "拡張IDはa〜pの32文字で指定してください".into(),
            ));
        }
        let source = self.bundled_dir()?.join("native-messaging-host.exe");
        if !source.is_file() {
            return Err(ExtensionInstallerError::Package(
                "同梱の連携プログラムがありません。Launchergを再インストールしてください".into(),
            ));
        }
        // Separate builds of the same version must not overwrite a running host either.
        let version = info.version;
        if !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return Err(ExtensionInstallerError::Package(
                "拡張機能のバージョンが不正です".into(),
            ));
        }
        let host_dir = self.get_package_dir().join("native-host").join(version);
        let executable = stage_native_host(&source, &host_dir)?;
        let manifest_path = self
            .get_package_dir()
            .join("native-messaging-manifest.json");
        let manifest = serde_json::json!({
            "name": HOST_NAME, "description": "Launcherg browser integration",
            "path": executable, "type": "stdio",
            "allowed_origins": [format!("chrome-extension://{extension_id}/")]
        });
        let bytes = serde_json::to_vec_pretty(&manifest)?;
        if existing == Some(bytes.as_slice()) {
            return Ok(manifest_path);
        }
        let mut temp = tempfile::NamedTempFile::new_in(self.get_package_dir())?;
        temp.write_all(&bytes)?;
        temp.persist(&manifest_path).map_err(|e| e.error)?;
        Ok(manifest_path)
    }
    #[cfg(windows)]
    fn register_host(&self, manifest: &Path) -> Result<(), ExtensionInstallerError> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        for (_, path) in REGISTRY_KEYS {
            user.create_subkey(path)?
                .0
                .set_value("", &manifest.to_string_lossy().as_ref())?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    fn register_host(&self, _: &Path) -> Result<(), ExtensionInstallerError> {
        Err(ExtensionInstallerError::Package("Windows専用です".into()))
    }
    #[cfg(windows)]
    pub fn check_registry_keys(&self) -> Result<Vec<RegistryKeyInfo>, ExtensionInstallerError> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        Ok(REGISTRY_KEYS
            .iter()
            .map(|(browser, path)| {
                let key = user.open_subkey(path);
                RegistryKeyInfo {
                    browser: browser.to_string(),
                    key_path: format!("HKCU\\{path}"),
                    exists: key.is_ok(),
                    value: key.ok().and_then(|key| key.get_value("").ok()),
                }
            })
            .collect())
    }
    #[cfg(windows)]
    pub fn remove_registry_keys(&self) -> Result<Vec<String>, ExtensionInstallerError> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let mut removed = Vec::new();
        for (browser, path) in REGISTRY_KEYS {
            match user.delete_subkey(path) {
                Ok(()) => removed.push(format!("{browser}の連携設定を解除しました")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(removed)
    }
    #[cfg(not(windows))]
    pub fn check_registry_keys(&self) -> Result<Vec<RegistryKeyInfo>, ExtensionInstallerError> {
        Ok(vec![])
    }
    #[cfg(not(windows))]
    pub fn remove_registry_keys(&self) -> Result<Vec<String>, ExtensionInstallerError> {
        Ok(vec![])
    }
}

fn stage_native_host(source: &Path, version_dir: &Path) -> Result<PathBuf, io::Error> {
    let mut source = fs::File::open(source)?;
    let mut hasher = Sha256::new();
    io::copy(&mut source, &mut hasher)?;
    let digest = hasher.finalize();
    let build_dir = version_dir.join(format!("{digest:x}"));
    let executable = build_dir.join("native-messaging-host.exe");
    if !executable.is_file() {
        fs::create_dir_all(&build_dir)?;
        let mut file = tempfile::NamedTempFile::new_in(&build_dir)?;
        source.rewind()?;
        let mut copied = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let n = source.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n])?;
            copied.update(&buffer[..n]);
        }
        // 2 回の読み取り中に元ファイルが更新されても異なるビルドを公開しない。
        if copied.finalize() != digest {
            return Err(io::Error::other("コピー中に連携プログラムが変更されました"));
        }
        match file.persist_noclobber(&executable) {
            Ok(_) => {}
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.error),
        }
    }
    Ok(executable)
}

fn same_contents(source: &Path, target: &Path, buffer: &mut [u8]) -> io::Result<bool> {
    let mut target = match fs::File::open(target) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };
    let mut source = fs::File::open(source)?;
    let mut remaining = source.metadata()?.len();
    if buffer.len() < 2 || target.metadata()?.len() != remaining {
        return Ok(false);
    }
    let (left, right) = buffer.split_at_mut(buffer.len() / 2);
    while remaining > 0 {
        let len = remaining.min(left.len() as u64) as usize;
        source.read_exact(&mut left[..len])?;
        target.read_exact(&mut right[..len])?;
        if left[..len] != right[..len] {
            return Ok(false);
        }
        remaining -= len as u64;
    }
    Ok(true)
}

fn copy_directory(source: &Path, destination: &Path) -> Result<(), ExtensionInstallerError> {
    // Publish the manifest last, so the browser never reloads a partial update.
    let mut entries = walkdir::WalkDir::new(source)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| ExtensionInstallerError::Package(e.to_string()))?;
    let manifest = source.join("manifest.json");
    entries.sort_by_key(|entry| entry.path() == manifest);
    let mut buffer = vec![0; 128 * 1024];
    for entry in entries {
        let relative = entry.path().strip_prefix(source).unwrap();
        let target = destination.join(relative);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if !same_contents(entry.path(), &target, &mut buffer)? {
                let mut temp = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
                io::copy(&mut fs::File::open(entry.path())?, temp.as_file_mut())?;
                temp.persist(&target).map_err(|e| e.error)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "extension_installer_test.rs"]
mod tests;
