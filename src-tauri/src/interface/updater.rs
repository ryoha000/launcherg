use std::time::Duration;

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

pub fn check_on_startup(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        match check(&app).await {
            Ok(Some(update)) => prompt(app, update),
            Ok(None) => log::info!("Launcherg: no newer version available"),
            Err(error) => log::warn!("Launcherg update check failed: {error}"),
        }
    });
}

async fn check(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    app.updater_builder()
        .timeout(Duration::from_secs(15))
        .build()?
        .check()
        .await
}

fn prompt(app: AppHandle, mut update: Update) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let mut message = format!("Launcherg {} に更新できます。", update.version);
    if let Some(notes) = update
        .body
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        message.push_str("\n\n");
        message.push_str(notes);
    }
    message.push_str("\n\n更新すると Launcherg が再起動します。");
    app.dialog()
        .message(message)
        .title("Launcherg の更新")
        .parent(&window)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "今すぐ更新".into(),
            "あとで".into(),
        ))
        .show(move |accepted| {
            if !accepted {
                return;
            }
            tauri::async_runtime::spawn(async move {
                update.timeout = Some(Duration::from_secs(300));
                // Windows では署名検証後、プラグインが MSI の起動とアプリの終了を行う。
                if let Err(error) = update.download_and_install(|_, _| {}, || {}).await {
                    log::error!("Launcherg update to {} failed: {error}", update.version);
                    app.dialog()
                        .message("更新を開始できませんでした。次回起動時にもう一度確認します。")
                        .title("Launcherg の更新")
                        .kind(MessageDialogKind::Error)
                        .show(|_| {});
                }
            });
        });
}
