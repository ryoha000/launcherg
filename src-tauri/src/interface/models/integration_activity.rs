use std::collections::HashSet;
use usecase::integration_activity::ActivityState;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationActivityVm {
    pub connected: bool,
    pub jobs: Vec<InstallJobVm>,
    pub syncs: Vec<StoreSyncVm>,
    pub download_directory: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallJobVm {
    pub id: String,
    pub store: String,
    pub store_id: String,
    pub phase: String,
    pub hold_reason: Option<String>,
    pub completed: u32,
    pub expected: u32,
    pub received_bytes: f64,
    pub total_bytes: f64,
    pub error: String,
    pub updated_at: i64,
    pub connected: bool,
    pub retry_requested: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreSyncVm {
    pub store: String,
    pub at: String,
    pub count: u32,
    pub error: String,
}

impl From<ActivityState> for IntegrationActivityVm {
    fn from(value: ActivityState) -> Self {
        let cutoff = chrono::Utc::now().timestamp_millis() - 15_000;
        let connected: HashSet<_> = value
            .clients
            .iter()
            .filter(|c| c.last_seen > cutoff)
            .map(|c| &c.id)
            .collect();
        let retries: HashSet<_> = value.retries.iter().map(|r| &r.job_id).collect();
        Self {
            connected: !connected.is_empty(),
            jobs: value
                .jobs
                .into_iter()
                .map(|j| InstallJobVm {
                    connected: connected.contains(&j.client_id),
                    retry_requested: retries.contains(&j.id),
                    id: j.id,
                    store: j.store,
                    store_id: j.store_id,
                    phase: j.phase,
                    hold_reason: j.hold_reason,
                    completed: j.completed,
                    expected: j.expected,
                    received_bytes: j.received_bytes,
                    total_bytes: j.total_bytes,
                    error: j.error,
                    updated_at: j.updated_at,
                })
                .collect(),
            syncs: value
                .syncs
                .into_iter()
                .map(|s| StoreSyncVm {
                    store: s.store,
                    at: s.at,
                    count: s.count,
                    error: s.error,
                })
                .collect(),
            download_directory: String::new(),
        }
    }
}
