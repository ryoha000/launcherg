// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod interface;
mod logging;
pub mod domain {
    pub use ::domain::*;
}
pub mod infrastructure {
    pub use ::infrastructure::*;
}
pub mod usecase {
    pub use ::usecase::*;
}

use std::sync::Arc;

use ::infrastructure::sqliterepository::driver::Db;
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};
use interface::{
    commands,
    module::{Modules, ModulesExt},
};
use tauri::{async_runtime::block_on, Manager};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_log::{Target, TargetKind};

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--play-tracker")) {
        if let Err(err) = infrastructure::play::run_worker() {
            eprintln!("プレイ時間の計測を終了しました: {err}");
        }
        return;
    }
    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        use tauri_plugin_window_state::StateFlags;

        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            log::info!(
                "single instance triggered by deep link or duplicate launch: args={args:?}, cwd={cwd:?}"
            );

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
        builder = builder.plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::MAXIMIZED | StateFlags::VISIBLE)
                .build(),
        );
    }

    #[cfg(windows)]
    if !cfg!(debug_assertions) {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }

    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            logging::record_lifecycle("start");
            // folder の中身を移動して folder を削除する
            // C:\Users\ryoha\AppData\Roaming\launcherg -> C:\Users\ryoha\AppData\Roaming\ryoha.moe\launcherg

            let dst_dir = DirsSavePathResolver::default().root_dir();
            let src_dir = std::path::Path::new(&dst_dir)
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("launcherg");
            println!("src_dir: {:?}, dst_dir: {:?}", src_dir, dst_dir);
            if src_dir.exists() {
                let dst_dir = std::path::Path::new(&dst_dir);
                std::fs::create_dir_all(&dst_dir).unwrap();
                for entry in std::fs::read_dir(&src_dir).unwrap() {
                    let entry = entry.unwrap();
                    let path = entry.path();
                    let file_name = path.file_name().unwrap();
                    let dst_path = dst_dir.join(file_name);
                    println!("rename {:?} -> {:?}", path, dst_path);
                    std::fs::rename(path, dst_path).unwrap();
                }
                std::fs::remove_dir_all(src_dir).unwrap();
            }

            // Release packages carry the matching integration files; development
            // builds may intentionally use independently built resources.
            #[cfg(not(debug_assertions))]
            let integration = {
                let installer = usecase::extension_installer::ExtensionInstallerUseCase::new(
                    Arc::new(app.handle().clone()),
                );
                tauri::async_runtime::spawn_blocking(move || {
                    installer.refresh_existing_integration()
                })
            };

            let db = block_on(Db::new(&app.handle()));
            let modules = Arc::new(block_on(Modules::new(db, &app.handle())));
            // DB の準備と並行し、手動の連携設定を受け付ける前に更新を終える。
            #[cfg(not(debug_assertions))]
            match block_on(integration) {
                Ok(Ok(_)) => {}
                Ok(Err(err)) => log::error!("failed to refresh browser integration: {err}"),
                Err(err) => log::error!("browser integration task failed: {err}"),
            }
            app.manage(modules.clone());
            tauri::async_runtime::spawn(infrastructure::tablet::watch_agent());

            if let Err(err) =
                infrastructure::app_signal_router::interprocess::listener::spawn_listener(Arc::new(
                    modules.pubsub().clone(),
                ))
            {
                log::error!("failed to start app signal listener: {err}");
            }

            #[cfg(desktop)]
            {
                if let Err(err) = app.deep_link().register_all() {
                    log::error!("failed to register deep link schemes: {err}");
                }
            }

            #[cfg(windows)]
            if !cfg!(debug_assertions) {
                interface::updater::check_on_startup(app.handle().clone());
            }

            Ok(())
        })
        .plugin(
            logging::file_logs(|file_name| TargetKind::LogDir { file_name })
                .target(Target::new(TargetKind::Stdout))
                .target(Target::new(TargetKind::Webview))
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::utils::get_nearest_key_and_distance,
            commands::images::upload_image,
            commands::utils::get_default_import_dirs,
            commands::scan::scan_start,
            commands::utils::get_play_time_minutes,
            commands::play::get_play_recording,
            commands::play::set_play_recording,
            commands::play::get_play_records,
            commands::erogamescape::upsert_erogamescape_information,
            commands::erogamescape::get_not_registered_erogamescape_information_ids,
            commands::works::set_works_hidden,
            commands::works::update_work_like,
            commands::utils::open_folder,
            commands::all_game_cache::get_all_game_cache_last_updated,
            commands::all_game_cache::link_unmapped_dmm_titles,
            commands::all_game_cache::get_invalid_thumbnail_cache_ids,
            commands::all_game_cache::update_all_game_cache,
            commands::matcher::get_game_candidates,
            commands::utils::get_exe_path_by_lnk,
            commands::all_game_cache::get_game_cache_by_id,
            commands::images::save_screenshot_by_pid,
            commands::storage_paths::get_storage_settings,
            commands::integration_activity::get_integration_activity,
            commands::integration_activity::retry_installation,
            commands::storage_paths::set_storage_settings,
            commands::utils::open_url,
            commands::matcher::get_game_candidates_by_name,
            commands::notification::show_os_notification,
            commands::extension::get_sync_status,
            commands::extension::set_extension_config,
            commands::extension::generate_extension_package,
            commands::extension::setup_native_messaging_host,
            commands::extension::get_extension_package_info,
            commands::extension::copy_extension_for_development,
            commands::extension::get_dev_extension_info,
            commands::extension::check_registry_keys,
            commands::extension::remove_registry_keys,
            commands::native_host_logs::get_native_host_logs,
            commands::native_host_logs::get_native_host_log_message,
            commands::work_details::get_work_original_image,
            commands::work_details::get_work_list,
            commands::work_details::get_work_details_all,
            commands::work_details::get_work_details_by_work_id,
            commands::works::backfill_thumbnail_sizes,
            commands::works::retry_missing_catalog_thumbnails,
            commands::works::list_work_lnks,
            commands::works::get_work_paths,
            commands::works::launch_work,
            commands::tablet::tablet_link,
            commands::works::delete_work,
            commands::works::register_work_from_path,
            commands::works::update_work_catalog,
            commands::works::process_pending_exe_links,
            commands::image_queue::get_image_save_queue,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                logging::record_lifecycle("exit");
            }
        });
}
