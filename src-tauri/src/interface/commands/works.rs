use std::sync::Arc;
use tauri::State;

use crate::interface::error::CommandError;
use crate::interface::models::all_game_cache::AllGameCacheOne;
use crate::interface::models::tablet::LaunchWorkVm;
use crate::interface::models::work_path_input::WorkPathInput;
use crate::interface::module::{Modules, ModulesExt};
use domain::service::image_queue_drain::ImageQueueDrainService;
use domain::service::work_registration::RegisterWorkPath;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkLnkVm {
    pub id: i32,
    pub lnk_path: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkPathsVm {
    pub lnks: Vec<WorkLnkVm>,
}

#[tauri::command]
pub async fn backfill_thumbnail_sizes(
    modules: State<'_, Arc<Modules>>,
) -> anyhow::Result<usize, CommandError> {
    let updated = modules
        .work_thumbnail_use_case()
        .backfill_thumbnail_sizes()
        .await?;
    Ok(updated)
}

#[tauri::command]
pub async fn retry_missing_catalog_thumbnails(
    modules: State<'_, Arc<Modules>>,
) -> anyhow::Result<usize, CommandError> {
    let enqueued = modules
        .work_thumbnail_use_case()
        .enqueue_missing_catalog_thumbnails()
        .await?;
    if enqueued > 0 {
        ImageQueueDrainService::drain_until_empty(modules.image_queue_runner().as_ref()).await?;
        modules
            .work_thumbnail_use_case()
            .backfill_thumbnail_sizes()
            .await?;
    }
    Ok(enqueued)
}

#[tauri::command]
pub async fn list_work_lnks(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
) -> anyhow::Result<Vec<(i32, String)>, CommandError> {
    Ok(modules.work_use_case().list_work_lnks(work_id).await?)
}

#[tauri::command]
pub async fn get_work_paths(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
) -> anyhow::Result<WorkPathsVm, CommandError> {
    let list = modules.work_use_case().list_work_lnks(work_id).await?;
    let lnks = list
        .into_iter()
        .map(|(id, path)| WorkLnkVm { id, lnk_path: path })
        .collect();
    Ok(WorkPathsVm { lnks })
}

#[tauri::command]
pub async fn delete_work(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
) -> anyhow::Result<(), CommandError> {
    Ok(modules.work_use_case().delete_work(work_id).await?)
}

#[tauri::command]
pub async fn launch_work(
    modules: State<'_, Arc<Modules>>,
    is_run_as_admin: bool,
    work_lnk_id: i32,
    offline: Option<bool>,
) -> anyhow::Result<LaunchWorkVm, CommandError> {
    if let Some(hold) = infrastructure::tablet::before(work_lnk_id, offline.unwrap_or(false)).await
    {
        return Ok(LaunchWorkVm {
            pid: None,
            hold: Some(hold),
        });
    }
    let tracking = infrastructure::play::prepare();
    let launch = modules
        .work_use_case()
        .launch_work(is_run_as_admin, work_lnk_id)
        .await;
    let pid = launch.as_ref().ok().and_then(|result| result.pid);
    infrastructure::tablet::launched(work_lnk_id, pid).await;
    let launch = launch?;
    let pid = launch.pid;
    if let Some(start) = tracking {
        if let Err(err) = infrastructure::play::enqueue(start, launch) {
            log::warn!("ゲームの起動は成功しましたが、プレイ時間を記録できません: {err}");
        }
    }
    Ok(LaunchWorkVm { pid, hold: None })
}

#[tauri::command]
pub async fn set_works_hidden(
    modules: State<'_, Arc<Modules>>,
    work_ids: Vec<String>,
    hidden: bool,
) -> anyhow::Result<Vec<String>, CommandError> {
    Ok(modules.work_use_case().set_hidden(work_ids, hidden).await?)
}

#[tauri::command]
pub async fn update_work_like(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
    is_like: bool,
) -> anyhow::Result<(), CommandError> {
    Ok(modules
        .work_use_case()
        .update_like(work_id, is_like)
        .await?)
}

#[tauri::command]
pub async fn register_work_from_path(
    modules: State<'_, Arc<Modules>>,
    path: WorkPathInput,
    game_cache: AllGameCacheOne,
) -> anyhow::Result<(), CommandError> {
    let input = match path {
        WorkPathInput::Exe { exe_path } => RegisterWorkPath::Exe { exe_path },
        WorkPathInput::Lnk { lnk_path } => RegisterWorkPath::Lnk { lnk_path },
    };

    // 1. Work を登録
    modules
        .work_use_case()
        .register_work_from_input(
            game_cache.id,
            game_cache.gamename,
            game_cache.thumbnail_url,
            input,
        )
        .await?;

    // 2. ImageQueue の完了を待機
    let runner = modules.image_queue_runner();
    ImageQueueDrainService::drain_until_empty(runner.as_ref()).await?;

    // 3. thumbnail_size を backfill
    modules
        .work_thumbnail_use_case()
        .backfill_thumbnail_sizes()
        .await?;

    Ok(())
}

#[tauri::command]
pub async fn update_work_catalog(
    modules: State<'_, Arc<Modules>>,
    work_id: String,
    game_cache: AllGameCacheOne,
) -> anyhow::Result<(), CommandError> {
    modules
        .work_use_case()
        .update_catalog(
            work_id,
            game_cache.id,
            game_cache.gamename,
            game_cache.thumbnail_url,
        )
        .await?;
    ImageQueueDrainService::drain_until_empty(modules.image_queue_runner().as_ref()).await?;
    modules
        .work_thumbnail_use_case()
        .backfill_thumbnail_sizes()
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn process_pending_exe_links(
    modules: State<'_, Arc<Modules>>,
) -> anyhow::Result<(), CommandError> {
    Ok(modules
        .work_link_pending_exe_use_case()
        .process_pending_exe_links()
        .await?)
}
