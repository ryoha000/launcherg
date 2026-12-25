use std::sync::Arc;
use tauri::State;

use crate::infrastructure::thumbnail::ThumbnailServiceImpl;
use crate::interface::error::CommandError;
use crate::interface::models::work_details::WorkDetailsVm;
use crate::interface::models::work_list::WorkListVm;
use crate::interface::module::{Modules, ModulesExt};

#[tauri::command]
pub async fn get_work_list(
    modules: State<'_, Arc<Modules>>,
) -> anyhow::Result<WorkListVm, CommandError> {
    let rows = modules.work_use_case().list_entries().await?;
    let resolver = modules.save_path_resolver().clone();
    tokio::task::spawn_blocking(move || WorkListVm::from_list(rows, resolver.as_ref()))
        .await
        .map_err(|error| CommandError::Anyhow(error.into()))
}

#[tauri::command]
pub async fn get_work_details_all(
    modules: State<'_, Arc<Modules>>,
) -> anyhow::Result<Vec<WorkDetailsVm>, CommandError> {
    let rows = modules.work_use_case().list_all_details().await?;
    let resolver = modules.save_path_resolver().clone();
    tokio::task::spawn_blocking(move || WorkDetailsVm::from_list(rows, resolver.as_ref()))
        .await
        .map_err(|error| CommandError::Anyhow(error.into()))
}

#[tauri::command]
pub async fn get_work_details_by_work_id(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
) -> anyhow::Result<Option<WorkDetailsVm>, CommandError> {
    let row = modules
        .work_use_case()
        .find_details_by_work_id(work_id)
        .await?;
    let resolver = modules.save_path_resolver().clone();
    Ok(row.map(|w| WorkDetailsVm::from_work_details_with_resolver(w, resolver.as_ref())))
}

#[tauri::command]
pub async fn get_work_original_image(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
) -> anyhow::Result<Option<String>, CommandError> {
    let service = ThumbnailServiceImpl::new(modules.save_path_resolver().clone());
    Ok(modules
        .work_thumbnail_use_case()
        .get_original_image(work_id, &service)
        .await?)
}
