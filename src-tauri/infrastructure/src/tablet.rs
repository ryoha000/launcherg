//! Ergroid's same-user agent owns credential storage, pairing and save locks.
//! The UI receives presentation data only. It cannot select a pipe or an executable.
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::time::{sleep, timeout};

mod watchdog;
pub use watchdog::watch_agent;

const PIPE: &str = r"\\.\pipe\Ergroid.Link.v1";
const MAX_REPLY: u64 = 2 * 1024 * 1024;

fn local() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .context("Windows のユーザーフォルダーが見つかりません")
}

fn home() -> Result<PathBuf> {
    Ok(local()?.join(r"Programs\Ergroid\ergroid-usb-import"))
}

pub fn installed() -> bool {
    home().is_ok_and(|path| {
        path.join(r"app\ergroid-link.exe").is_file()
            && path.join(r"app\ergroid-sync-agent.exe").is_file()
    })
}

pub fn paired() -> bool {
    local().is_ok_and(|dir| dir.join(r"Ergroid\link\device.dpapi").is_file())
}

pub fn open_settings() -> Result<()> {
    let base = home()?;
    Command::new(base.join(r"app\ergroid-usb-import.exe"))
        .arg("--sync")
        .current_dir(base.join("app"))
        .spawn()
        .context("セーブ同期の設定を開けませんでした")?;
    Ok(())
}

pub async fn start() -> Result<()> {
    ensure_started(false).await
}

async fn ensure_started(automatic: bool) -> Result<()> {
    // Launch checks, manual starts and the background watcher can race.
    static START: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = START.lock().await;
    if automatic && !paired() {
        return Ok(());
    }
    if !installed() {
        bail!("PC 版 Ergroid の連携サービスをインストールしてください")
    }
    match request(json!({"op":"status"}), 2).await {
        Ok(reply) if reply["ok"] == true => return Ok(()),
        Err(e) if watchdog::missing(&e) => {}
        Err(e) => return Err(e.context("連携サービスの状態を確認できませんでした")),
        Ok(_) => bail!("連携サービスの状態を確認できませんでした"),
    }
    let base = home()?.join("app");
    let mut child = Command::new(base.join("ergroid-sync-agent.exe"))
        .current_dir(base)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("連携サービスを起動できませんでした")?;
    let pid = child.id();
    log::info!("tablet: starting agent pid={pid} automatic={automatic}");
    timeout(Duration::from_secs(6), async {
        loop {
            sleep(Duration::from_millis(100)).await;
            match request(json!({"op":"status"}), 2).await {
                Ok(reply) if reply["ok"] == true => {
                    log::info!("tablet: agent ready after start pid={pid}");
                    return Ok(());
                }
                Err(e) if watchdog::missing(&e) => {
                    if let Some(status) = child.try_wait()? {
                        log::warn!("tablet: agent exited during startup pid={pid} {status}");
                        bail!("連携サービスが起動中に終了しました ({status})");
                    }
                }
                Err(e) => return Err(e.context("連携サービスの起動確認に失敗しました")),
                Ok(_) => bail!("連携サービスの起動確認に失敗しました"),
            }
        }
    })
    .await
    .context("連携サービスの起動がタイムアウトしました")?
}

async fn exchange(body: Value) -> Result<Value> {
    let mut message = serde_json::to_vec(&body)?;
    message.push(b'\n');
    let mut attempts = 0;
    let mut pipe = loop {
        // SECURITY_IDENTIFICATION denies impersonation by a same-name pipe.
        match ClientOptions::new().security_qos_flags(0x10000).open(PIPE) {
            Ok(client) => break client,
            Err(error) if error.raw_os_error() == Some(231) && attempts < 6 => {
                attempts += 1;
                sleep(Duration::from_millis(40)).await;
            }
            Err(error) => return Err(error.into()),
        }
    };
    pipe.write_all(&message).await?;
    let mut response = Vec::new();
    BufReader::new(pipe.take(MAX_REPLY))
        .read_until(b'\n', &mut response)
        .await?;
    if !response.ends_with(b"\n") {
        bail!("連携サービスからの応答が途中で終了しました")
    }
    let mut value: Value = serde_json::from_slice(&response)?;
    if let Some(obj) = value.as_object_mut() {
        obj.remove("code"); // QR image only; never log or expose raw invitations.
    }
    Ok(value)
}

pub async fn request(body: Value, seconds: u64) -> Result<Value> {
    timeout(Duration::from_secs(seconds), exchange(body))
        .await
        .context("タブレット連携の応答がありません")?
}

pub async fn before(link: i32, offline: bool) -> Option<Value> {
    let op = if offline { "offline" } else { "before" };
    let query = json!({"op":op, "link":link});
    let mut result = request(query.clone(), 42).await;
    if result.is_err() && paired() && installed() && start().await.is_ok() {
        result = request(query, 42).await;
    }
    match result {
        Ok(reply) if reply["ok"] == true => None,
        Ok(reply) => Some(reply),
        Err(_) if !offline && paired() => Some(json!({
            "message":"連携サービスに接続できず、タブレットのセーブを確認できません。",
            "canOffline":true
        })),
        Err(_) => None, // PCs without a tablet retain their normal launch behavior.
    }
}

pub async fn launched(link: i32, pid: Option<u32>) {
    let _ = request(
        json!({"op":"launched", "link":link, "pid":pid.unwrap_or(0)}),
        2,
    )
    .await;
}
