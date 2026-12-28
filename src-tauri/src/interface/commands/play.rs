use crate::interface::{error::CommandError, models::play::PlayRecordVm};
use infrastructure::play;

#[tauri::command]
pub fn get_play_recording() -> bool {
    play::enabled()
}

#[tauri::command]
pub async fn set_play_recording(enabled: bool) -> Result<bool, CommandError> {
    Ok(play::set_enabled(enabled)?)
}

#[tauri::command]
pub async fn get_play_records(work_id: Option<String>) -> Result<Vec<PlayRecordVm>, CommandError> {
    Ok(play::records(work_id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}
