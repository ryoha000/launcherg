use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::interface::error::CommandError;
use crate::interface::module::{Modules, ModulesExt};

#[tauri::command]
pub async fn upload_image(
    _handle: AppHandle,
    modules: State<'_, Arc<Modules>>,
    request: tauri::ipc::Request<'_>,
) -> anyhow::Result<String, CommandError> {
    let id = request
        .headers()
        .get("x-work-id")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| anyhow::anyhow!("missing work id"))?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(anyhow::anyhow!("expected PNG data").into());
    };
    Ok(modules.file_use_case().upload_image(id, bytes).await?)
}

#[tauri::command]
pub async fn save_screenshot_by_pid(
    _handle: AppHandle,
    modules: State<'_, Arc<Modules>>,
    work_id: String,
    process_id: u32,
) -> anyhow::Result<String, CommandError> {
    let upload_path = modules
        .file_use_case()
        .get_new_upload_image_path(&work_id)?;
    modules
        .process_use_case()
        .save_screenshot_by_pid(process_id, &upload_path)
        .await?;
    Ok(upload_path)
}
