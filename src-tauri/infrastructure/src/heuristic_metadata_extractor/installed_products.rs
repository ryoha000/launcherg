use std::path::{Path, PathBuf};
use winreg::{
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ},
    RegKey,
};

#[derive(Clone)]
pub(super) struct InstalledProduct {
    pub executable: PathBuf,
    pub title: String,
}

/// 表示アイコンが実際のEXEであり、登録されたインストール先内にある製品だけを返す。
pub(super) fn read() -> Vec<InstalledProduct> {
    let mut products = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let hive = RegKey::predef(hive);
        for branch in [
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Ok(key) = hive.open_subkey_with_flags(branch, KEY_READ) else {
                continue;
            };
            for name in key.enum_keys().take(4096).flatten() {
                let Ok(entry) = key.open_subkey_with_flags(name, KEY_READ) else {
                    continue;
                };
                let values: (Result<String, _>, Result<String, _>, Result<String, _>) = (
                    entry.get_value("DisplayName"),
                    entry.get_value("InstallLocation"),
                    entry.get_value("DisplayIcon"),
                );
                let (Ok(title), Ok(location), Ok(icon)) = values else {
                    continue;
                };
                let version: String = entry.get_value("DisplayVersion").unwrap_or_default();
                if let Some(product) = parse(&title, &version, &location, &icon) {
                    products.push(product);
                }
            }
        }
    }
    products
}

fn parse(title: &str, version: &str, location: &str, icon: &str) -> Option<InstalledProduct> {
    let icon = icon.trim();
    let icon = if let Some(quoted) = icon.strip_prefix('"') {
        quoted.split('"').next()?
    } else if let Some((path, index)) = icon.rsplit_once(',') {
        if index.trim().parse::<i32>().is_ok() {
            path
        } else {
            icon
        }
    } else {
        icon
    };
    let executable = PathBuf::from(icon);
    let location = Path::new(location.trim().trim_matches('"'));
    if !location.is_absolute()
        || !executable.is_absolute()
        || !executable
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return None;
    }
    let root = location
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
        + "\\";
    if !executable
        .to_string_lossy()
        .replace('/', "\\")
        .to_lowercase()
        .starts_with(&root)
    {
        return None;
    }
    let title = if !version.is_empty() {
        title
            .strip_suffix(version)
            .filter(|base| version.contains('.') || base.ends_with(char::is_whitespace))
            .map(str::trim_end)
            .unwrap_or(title)
    } else {
        title
    };
    if title.trim().is_empty() {
        return None;
    }
    Some(InstalledProduct {
        executable,
        title: title.trim().into(),
    })
}

#[cfg(test)]
#[path = "installed_products_test.rs"]
mod tests;
