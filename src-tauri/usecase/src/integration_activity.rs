use anyhow::{ensure, Context};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstallJob {
    pub id: String,
    pub client_id: String,
    pub store: String,
    pub store_id: String,
    pub phase: String,
    pub completed: u32,
    pub expected: u32,
    pub received_bytes: f64,
    pub total_bytes: f64,
    pub error: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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

fn access<T>(
    root: &Path,
    write: bool,
    action: impl FnOnce(&mut ActivityState) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let dir = root.join("integration");
    fs::create_dir_all(&dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(dir.join("activity.lock"))?;
    lock.lock_exclusive()?;
    let path = dir.join("activity.json");
    let mut state = match fs::read(&path) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).context("ブラウザ連携の状態を読み込めませんでした")?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ActivityState::default(),
        Err(e) => return Err(e.into()),
    };
    let result = action(&mut state)?;
    if write {
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        serde_json::to_writer(&mut file, &state)?;
        file.flush()?;
        file.persist(path)?;
    }
    Ok(result)
}

pub fn read(root: &Path) -> anyhow::Result<ActivityState> {
    access(root, false, |s| Ok(s.clone()))
}

pub fn exchange(
    root: &Path,
    client_id: String,
    version: String,
    jobs: Vec<InstallJob>,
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
    for job in &jobs {
        ensure!(
            job.client_id == client_id
                && job.id.starts_with(&format!("{client_id}:"))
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
    access(root, true, |state| {
        let now = chrono::Utc::now().timestamp_millis();
        state
            .clients
            .retain(|c| c.id != client_id && c.last_seen > now - 30 * 24 * 60 * 60 * 1000);
        state.clients.push(BrowserClient {
            id: client_id.clone(),
            last_seen: now,
            version,
        });
        state.jobs.retain(|j| {
            j.client_id != client_id
                || j.phase == "ready"
                || jobs.iter().any(|incoming| incoming.id == j.id)
        });
        for mut job in jobs {
            if let Some(previous) = state.jobs.iter().find(|j| j.id == job.id) {
                // Heartbeats must not reorder unchanged history.
                job.updated_at = if previous.phase == job.phase
                    && previous.completed == job.completed
                    && previous.received_bytes == job.received_bytes
                    && previous.error == job.error
                {
                    previous.updated_at
                } else {
                    now
                };
            } else {
                job.updated_at = now;
            }
            state.jobs.retain(|j| j.id != job.id);
            state.jobs.push(job);
        }
        state.jobs.sort_by_key(|j| std::cmp::Reverse(j.updated_at));
        let mut finished = std::collections::HashMap::<String, usize>::new();
        state.jobs.retain(|j| {
            if j.phase == "ready" {
                let count = finished.entry(j.client_id.clone()).or_default();
                *count += 1;
                *count <= 30
            } else {
                true
            }
        });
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
        state.retries.retain(|r| {
            state.jobs.iter().any(|j| j.id == r.job_id)
                && !(r.client_id == client_id && acknowledgements.contains(&r.id))
        });
        Ok(state
            .retries
            .iter()
            .filter(|r| r.client_id == client_id)
            .cloned()
            .collect())
    })
}

pub fn request_retry(root: &Path, job_id: &str) -> anyhow::Result<()> {
    access(root, true, |state| {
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
        Ok(())
    })
}

#[cfg(test)]
#[path = "integration_activity_test.rs"]
mod tests;
