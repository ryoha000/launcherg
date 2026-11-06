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
        let connected = |id: &str| {
            value
                .clients
                .iter()
                .any(|c| c.id == id && chrono::Utc::now().timestamp_millis() - c.last_seen < 15_000)
        };
        Self {
            connected: value.clients.iter().any(|c| connected(&c.id)),
            jobs: value
                .jobs
                .into_iter()
                .map(|j| InstallJobVm {
                    connected: connected(&j.client_id),
                    retry_requested: value.retries.iter().any(|r| r.job_id == j.id),
                    id: j.id,
                    store: j.store,
                    store_id: j.store_id,
                    phase: j.phase,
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
