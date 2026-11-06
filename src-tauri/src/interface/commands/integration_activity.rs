use crate::interface::{
    error::CommandError,
    models::integration_activity::IntegrationActivityVm,
    module::{Modules, ModulesExt},
};
use std::{path::Path, sync::Arc};
use tauri::State;

#[tauri::command]
pub async fn get_integration_activity(
    modules: State<'_, Arc<Modules>>,
) -> Result<IntegrationActivityVm, CommandError> {
    let resolver = modules.save_path_resolver();
    let mut result: IntegrationActivityVm =
        usecase::integration_activity::read(Path::new(&resolver.root_dir()))?.into();
    result.download_directory = Path::new(&resolver.downloaded_game_storage_root_dir())
        .join("downloaded_games")
        .to_string_lossy()
        .into_owned();
    Ok(result)
}

#[tauri::command]
pub async fn retry_installation(
    job_id: String,
    modules: State<'_, Arc<Modules>>,
) -> Result<(), CommandError> {
    usecase::integration_activity::request_retry(
        Path::new(&modules.save_path_resolver().root_dir()),
        &job_id,
    )?;
    Ok(())
}
