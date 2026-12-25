use domain::windows::shell_link::ShellLink as _;
use domain::windows::WindowsExt as _;
use domain::works::Work;
use domain::StrId;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_shell::ShellExt;

use crate::interface::error::CommandError;
use crate::interface::module::{Modules, ModulesExt};

#[tauri::command]
pub async fn get_play_time_minutes(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
) -> anyhow::Result<f32, CommandError> {
    Ok(modules
        .file_use_case()
        .get_play_time_minutes(StrId::<Work>::new(work_id))
        .await?)
}

#[tauri::command]
pub async fn open_folder(path: String) -> anyhow::Result<(), CommandError> {
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let path = resolve_open_folder_path(path)?;
        std::process::Command::new("explorer")
            .arg(&path)
            .status()
            .map_err(|err| anyhow::anyhow!("Failed to open folder at path: {path}: {err}"))?;
        Ok(())
    })
    .await
    .map_err(anyhow::Error::from)??;
    Ok(())
}

fn read_shortcut_target(path: String) -> anyhow::Result<String> {
    crate::infrastructure::windowsimpl::windows::Windows::new()
        .shell_link()
        .get_lnk_metadatas(vec![path])?
        .into_values()
        .next()
        .map(|metadata| metadata.path)
        .ok_or_else(|| anyhow::anyhow!("cannot get lnk metadata"))
}

fn resolve_open_folder_path(path: String) -> anyhow::Result<String> {
    let resolved_path = if std::path::Path::new(&path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
    {
        read_shortcut_target(path.clone()).unwrap_or(path)
    } else {
        path
    };
    let resolved = std::path::Path::new(&resolved_path);
    if resolved.is_file() {
        Ok(resolved
            .parent()
            .ok_or_else(|| anyhow::anyhow!("parent not found"))?
            .to_string_lossy()
            .into_owned())
    } else {
        Ok(resolved_path)
    }
}

#[tauri::command]
pub async fn get_default_import_dirs() -> anyhow::Result<Vec<String>, CommandError> {
    let user_menu = dirs::home_dir()
        .ok_or(anyhow::anyhow!("cannot got home dir"))?
        .join("AppData")
        .join("Roaming")
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .to_string_lossy()
        .to_string();

    let system_menu = "C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs";

    Ok(vec![user_menu, system_menu.to_string()])
}

#[tauri::command]
pub async fn get_exe_path_by_lnk(
    _handle: AppHandle,
    filepath: String,
) -> anyhow::Result<String, CommandError> {
    if !std::path::Path::new(&filepath)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
    {
        return Err(anyhow::anyhow!("filepath is not ends with lnk").into());
    }
    Ok(
        tokio::task::spawn_blocking(move || read_shortcut_target(filepath))
            .await
            .map_err(anyhow::Error::from)??,
    )
}

#[tauri::command]
pub async fn open_url(handle: AppHandle, url: String) -> anyhow::Result<(), CommandError> {
    #[allow(deprecated)]
    let shell = handle.shell();
    #[allow(deprecated)]
    shell
        .open(url, None)
        .map_err(|e| anyhow::anyhow!("Failed to open URL: {}", e))?;
    Ok(())
}

#[tauri::command]
pub async fn get_nearest_key_and_distance(
    key: String,
    calculate_distance_kv: Vec<(String, String)>,
) -> anyhow::Result<(String, f32), CommandError> {
    tokio::task::spawn_blocking(move || nearest_value(&key, calculate_distance_kv))
        .await
        .map_err(anyhow::Error::from)?
        .ok_or_else(|| {
            CommandError::Anyhow(anyhow::anyhow!("maybe calculate_distance_kv is empty."))
        })
}

fn nearest_value(key: &str, mut pairs: Vec<(String, String)>) -> Option<(String, f32)> {
    use domain::game_matcher::normalize;
    let key = normalize(key);
    for (name, value) in &mut pairs {
        *name = normalize(name);
        if *name == key {
            return Some((normalize(value), 1.0));
        }
    }
    let (index, score) =
        domain::distance::nearest_index(&key, pairs.iter().map(|(name, _)| name.as_str()))?;
    Some((normalize(&pairs[index].1), score))
}

#[cfg(test)]
#[path = "utils_test.rs"]
mod tests;
