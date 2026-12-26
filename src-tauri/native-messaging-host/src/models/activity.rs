use typeshare::typeshare;

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ActivityJobTs {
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
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct StoreSyncTs {
    pub store: String,
    pub at: String,
    pub count: u32,
    pub error: String,
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ExchangeActivityRequestTs {
    pub client_id: String,
    pub version: String,
    pub jobs: Vec<ActivityJobTs>,
    pub syncs: Vec<StoreSyncTs>,
    pub acknowledgements: Vec<String>,
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ActivityRetryTs {
    pub id: String,
    pub job_id: String,
    pub store_id: String,
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct ExchangeActivityResultTs {
    pub retries: Vec<ActivityRetryTs>,
}
