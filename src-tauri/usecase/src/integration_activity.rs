use anyhow::{ensure, Context};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{Read, Seek, Write},
    path::Path,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ActivityState {
    pub clients: Vec<BrowserClient>,
    pub jobs: Vec<InstallJob>,
    pub syncs: Vec<StoreSync>,
    pub retries: Vec<RetryRequest>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrowserClient {
    pub id: String,
    pub last_seen: i64,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InstallJob {
    pub id: String,
    pub client_id: String,
    pub store: String,
    pub store_id: String,
    pub phase: String,
    // 旧版の拡張機能と既存の activity.json には保留の種類がない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_reason: Option<String>,
    pub completed: u32,
    pub expected: u32,
    pub received_bytes: f64,
    pub total_bytes: f64,
    pub error: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoreSync {
    pub store: String,
    pub at: String,
    pub count: u32,
    pub error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetryRequest {
    pub id: String,
    pub job_id: String,
    pub client_id: String,
    pub store_id: String,
}

fn load(path: &Path) -> anyhow::Result<ActivityState> {
    match fs::read(path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).context("ブラウザ連携の状態を読み込めませんでした")
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ActivityState::default()),
        Err(e) => Err(e.into()),
    }
}

// 通信間隔は3秒、アプリの接続判定は15秒。旧版も読む activity.json を
// 最長9秒ごとに更新し、その間の接続時刻だけを既存の排他ファイルに記録する。
const SNAPSHOT_INTERVAL_MS: i64 = 9_000;

#[derive(Deserialize, Serialize)]
struct Heartbeat {
    client: String,
    snapshot: i64,
    seen: i64,
}

enum Change {
    Snapshot,
    Heartbeat,
}

fn apply_heartbeat(state: &mut ActivityState, lock: &fs::File) -> anyhow::Result<()> {
    let [client] = &mut state.clients[..] else {
        return Ok(());
    };
    // 小さな補助記録が空・書き込み途中・古い世代なら、確定済みの JSON を採用する。
    let mut buffer = [0; 1024];
    let len = (&*lock).read(&mut buffer)?;
    if len != 0 {
        if let Ok(pulse) = serde_json::from_slice::<Heartbeat>(&buffer[..len]) {
            if pulse.client == client.id
                && pulse.snapshot == client.last_seen
                && (0..SNAPSHOT_INTERVAL_MS).contains(&pulse.seen.saturating_sub(pulse.snapshot))
            {
                client.last_seen = pulse.seen;
            }
        }
    }
    Ok(())
}

fn update<T>(
    root: &Path,
    action: impl FnOnce(&mut ActivityState) -> anyhow::Result<(T, Change)>,
) -> anyhow::Result<T> {
    let dir = root.join("integration");
    fs::create_dir_all(&dir)?;
    let mut lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("activity.lock"))?;
    lock.lock_exclusive()?;
    let path = dir.join("activity.json");
    let mut state = load(&path)?;
    let snapshot = state.clients.first().map(|client| client.last_seen);
    apply_heartbeat(&mut state, &lock)?;
    let (result, change) = action(&mut state)?;
    if let (Change::Heartbeat, [client], Some(snapshot)) = (change, &state.clients[..], snapshot) {
        if (0..SNAPSHOT_INTERVAL_MS).contains(&client.last_seen.saturating_sub(snapshot)) {
            let bytes = serde_json::to_vec(&Heartbeat {
                client: client.id.clone(),
                snapshot,
                seen: client.last_seen,
            })?;
            lock.rewind()?;
            lock.write_all(&bytes)?;
            lock.set_len(bytes.len() as u64)?;
            return Ok(result);
        }
    }
    // JSON のフィールドごとにファイルへ書き込まず、完成したデータをまとめて保存する。
    let bytes = serde_json::to_vec(&state)?;
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    file.write_all(&bytes)?;
    file.persist(path)?;
    Ok(result)
}

pub fn read(root: &Path) -> anyhow::Result<ActivityState> {
    let dir = root.join("integration");
    // 未設定の環境では定期チェックのたびにフォルダーやロックファイルを作らない。
    let lock = match fs::File::open(dir.join("activity.lock")) {
        Ok(file) => {
            FileExt::lock_shared(&file)?;
            Some(file)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let mut state = load(&dir.join("activity.json"))?;
    if let Some(lock) = lock {
        apply_heartbeat(&mut state, &lock)?;
    }
    Ok(state)
}

pub fn exchange(
    root: &Path,
    client_id: String,
    version: String,
    mut jobs: Vec<InstallJob>,
    syncs: Vec<StoreSync>,
    acknowledgements: Vec<String>,
) -> anyhow::Result<Vec<RetryRequest>> {
    ensure!(
        !client_id.is_empty() && client_id.len() <= 100 && version.len() <= 40,
        "Invalid browser client"
    );
    ensure!(
        jobs.len() <= 200 && syncs.len() <= 2 && acknowledgements.len() <= 200,
        "Activity report too large"
    );
    let prefix = format!("{client_id}:");
    for job in &jobs {
        ensure!(
            job.client_id == client_id
                && job.id.starts_with(&prefix)
                && job.id.len() <= 250
                && !job.id.is_empty()
                && job.store_id.len() <= 100,
            "Invalid job identity"
        );
        ensure!(
            matches!(job.store.as_str(), "DMM" | "DLsite")
                && matches!(
                    job.phase.as_str(),
                    "downloading" | "blocked" | "extracting" | "failed" | "ready"
                ),
            "Invalid job state"
        );
        if let Some(reason) = &job.hold_reason {
            ensure!(
                job.phase == "blocked"
                    && matches!(
                        reason.as_str(),
                        "review" | "scanning" | "paused" | "blocked"
                    ),
                "Invalid browser hold reason"
            );
        }
        ensure!(
            job.error.len() <= 4096
                && job.received_bytes.is_finite()
                && job.received_bytes >= 0.0
                && job.total_bytes.is_finite()
                && job.total_bytes >= 0.0,
            "Invalid job progress"
        );
    }
    for sync in &syncs {
        ensure!(
            matches!(sync.store.as_str(), "DMM" | "DLsite")
                && sync.error.len() <= 4096
                && chrono::DateTime::parse_from_rfc3339(&sync.at).is_ok(),
            "Invalid sync result"
        );
    }
    update(root, |state| {
        let now = chrono::Utc::now().timestamp_millis();
        // 同じブラウザから前回と完全に同じ報告を受けた場合に限定する。
        // サーバー側で決定する更新日時だけを比較から除く。
        if let [client] = &mut state.clients[..] {
            if client.id == client_id
                && client.version == version
                && state.retries.is_empty()
                && acknowledgements.is_empty()
                && state.syncs == syncs
                && state.jobs.len() == jobs.len()
                && state.jobs.iter().zip(&mut jobs).all(|(old, new)| {
                    new.updated_at = old.updated_at;
                    old == new
                })
            {
                client.last_seen = now;
                return Ok((Vec::new(), Change::Heartbeat));
            }
        }
        state
            .clients
            .retain(|c| c.id != client_id && c.last_seen > now - 30 * 24 * 60 * 60 * 1000);
        state.clients.push(BrowserClient {
            id: client_id.clone(),
            last_seen: now,
            version,
        });
        merge_jobs(&mut state.jobs, jobs, &client_id, now);
        for sync in syncs {
            if state
                .syncs
                .iter()
                .any(|s| s.store == sync.store && s.at > sync.at)
            {
                continue;
            }
            state.syncs.retain(|s| s.store != sync.store);
            state.syncs.push(sync);
        }
        if !state.retries.is_empty() {
            let active: HashSet<_> = state.jobs.iter().map(|j| &j.id).collect();
            let ack: HashSet<_> = acknowledgements.into_iter().collect();
            state.retries.retain(|r| {
                active.contains(&r.job_id) && !(r.client_id == client_id && ack.contains(&r.id))
            });
        }
        let pending = state
            .retries
            .iter()
            .filter(|r| r.client_id == client_id)
            .cloned()
            .collect();
        Ok((pending, Change::Snapshot))
    })
}

/// 同一時刻では既存の履歴、今回の報告の順を保ち、同じ ID は最後の報告を採用する。
fn merge_jobs(stored: &mut Vec<InstallJob>, incoming: Vec<InstallJob>, client: &str, now: i64) {
    let boundary = stored.len();
    let mut by_id: HashMap<_, _> = stored
        .drain(..)
        .enumerate()
        .map(|(index, job)| (job.id.clone(), (index, job)))
        .collect();
    for (index, mut job) in incoming.into_iter().enumerate() {
        job.updated_at = by_id
            .get(&job.id)
            .filter(|(_, previous)| {
                previous.phase == job.phase
                    && previous.hold_reason == job.hold_reason
                    && previous.completed == job.completed
                    && previous.received_bytes == job.received_bytes
                    && previous.error == job.error
            })
            .map_or(now, |(_, previous)| previous.updated_at);
        by_id.insert(job.id.clone(), (boundary + index, job));
    }
    let mut jobs: Vec<_> = by_id
        .into_values()
        .filter(|(index, job)| {
            *index >= boundary || job.client_id != client || job.phase == "ready"
        })
        .collect();
    jobs.sort_unstable_by_key(|(index, job)| (std::cmp::Reverse(job.updated_at), *index));
    let mut finished = HashMap::<String, usize>::new();
    for (_, job) in jobs {
        if job.phase == "ready" {
            let count = finished.entry(job.client_id.clone()).or_default();
            *count += 1;
            if *count > 30 {
                continue;
            }
        }
        stored.push(job);
    }
}

pub fn request_retry(root: &Path, job_id: &str) -> anyhow::Result<()> {
    update(root, |state| {
        let job = state
            .jobs
            .iter()
            .find(|j| j.id == job_id)
            .context("インストール情報が見つかりません")?;
        ensure!(
            job.phase == "failed",
            "失敗したインストールだけ再試行できます"
        );
        if !state.retries.iter().any(|r| r.job_id == job_id) {
            state.retries.push(RetryRequest {
                id: format!("{}-{}", job_id, chrono::Utc::now().timestamp_millis()),
                job_id: job_id.to_string(),
                client_id: job.client_id.clone(),
                store_id: job.store_id.clone(),
            });
        }
        Ok(((), Change::Snapshot))
    })
}

#[cfg(test)]
#[path = "integration_activity_test.rs"]
mod tests;
