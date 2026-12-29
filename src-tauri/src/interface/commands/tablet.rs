use crate::interface::error::CommandError;
use crate::interface::models::tablet::TabletAction;
use infrastructure::tablet;
use serde_json::{json, Value};

#[tauri::command]
pub async fn tablet_link(action: TabletAction) -> Result<Value, CommandError> {
    match action {
        TabletAction::OpenSettings => {
            tablet::open_settings()?;
            return Ok(json!({"ok": true}));
        }
        TabletAction::Start => {
            tablet::start().await?;
            return Ok(json!({"ok": true}));
        }
        _ => {}
    }
    let body = serde_json::to_value(&action).map_err(anyhow::Error::from)?;
    let status = matches!(action, TabletAction::Status { .. });
    let reply = tablet::request(body, if status { 3 } else { 30 }).await;
    match reply {
        Ok(value) if value["ok"] == true => Ok(value),
        Ok(value) => Err(anyhow::anyhow!(
            "{}",
            value["message"].as_str().unwrap_or("連携に失敗しました")
        )
        .into()),
        Err(_) if status => Ok(json!({
            "ok":false, "installed":tablet::installed(), "paired":tablet::paired(),
            "online":false, "items":[], "orders":[], "titles":{}
        })),
        Err(_) => Err(anyhow::anyhow!("PC の連携サービスから応答がありません").into()),
    }
}
