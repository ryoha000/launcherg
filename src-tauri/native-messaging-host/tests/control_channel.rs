use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};

use serde_json::{json, Value};

/// 実行ファイルへ Native Messaging のフレームを送り、別プロセスの保存先も一時領域に限定する。
#[test]
fn control_channel_定期通信では作品dbを作らず通常要求で初期化する() -> anyhow::Result<()> {
    let activity = json!({"case": "ExchangeActivity", "value": {
        "client_id": "client", "version": "1", "jobs": [{
            "id": "client:DLsite:RJ1:1", "store": "DLsite", "store_id": "RJ1",
            "phase": "blocked", "hold_reason": "review", "completed": 0, "expected": 1,
            "received_bytes": 100, "total_bytes": 100, "error": "game.exe"
        }, {
            "id": "client:DLsite:RJ2:1", "store": "DLsite", "store_id": "RJ2",
            "phase": "blocked", "completed": 0, "expected": 1,
            "received_bytes": 50, "total_bytes": 100, "error": "旧版の保留"
        }], "syncs": [], "acknowledgements": []
    }});
    let diagnostic = json!({"case": "RecordDiagnostics", "value": {"events": [{
        "timestamp": "2026-10-24T05:00:00Z", "store": "dlsite", "stage": "sync_finished",
        "trigger": "auto", "page_kind": "library", "count": 1, "detail": "完了"
    }]}});
    let health = json!({"case": "HealthCheck", "value": {}});
    for (messages, opens_db) in [
        (vec![activity.clone(), diagnostic.clone()], false),
        (vec![activity.clone(), health, diagnostic, activity], true),
    ] {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("data");
        let host = temp.path().join("native-messaging-host.exe");
        std::fs::copy(env!("CARGO_BIN_EXE_native-messaging-host"), &host)?;
        let mut child = Command::new(host)
            .env("LAUNCHERG_DATA_DIR", &dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut writer = child.stdin.take().unwrap();
        for (i, message) in messages.iter().enumerate() {
            let data =
                serde_json::to_vec(&json!({"request_id": i.to_string(), "message": message}))?;
            writer.write_all(&(data.len() as u32).to_le_bytes())?;
            writer.write_all(&data)?;
        }
        drop(writer);
        let output = child.wait_with_output()?;

        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut frames = output.stdout.as_slice();
        for i in 0..messages.len() {
            let mut prefix = [0; 4];
            frames.read_exact(&mut prefix)?;
            let length = u32::from_le_bytes(prefix) as usize;
            assert!(length <= frames.len());
            let (data, rest) = frames.split_at(length);
            let response: Value = serde_json::from_slice(data)?;
            assert_eq!(response["request_id"], i.to_string());
            assert_eq!(response["success"], true, "{response}");
            frames = rest;
        }
        assert!(frames.is_empty());
        let stored = usecase::integration_activity::read(&dir)?;
        assert_eq!(stored.jobs[0].hold_reason.as_deref(), Some("review"));
        assert!(stored.jobs[1].hold_reason.is_none());
        assert!(dir.join("diagnostics/browser-sync.jsonl").is_file());
        assert_eq!(dir.join("launcherg_sqlite.db3").exists(), opens_db);
    }
    Ok(())
}
