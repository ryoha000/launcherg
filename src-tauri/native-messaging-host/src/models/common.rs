use typeshare::typeshare;

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct NativeMessageTs {
    pub request_id: String,
    pub message: NativeMessageCase,
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(tag = "case", content = "value")] // Buf JSON と互換なタグ付け
pub enum NativeMessageCase {
    SyncDmmGames(super::sync::DmmSyncGamesRequestTs),
    SyncDlsiteGames(super::sync::DlsiteSyncGamesRequestTs),
    DownloadsCompleted(super::downloads::DownloadsCompletedRequestTs),
    GetStatus(GetStatusRequestTs),
    SetConfig(super::status::ExtensionConfigTs),
    HealthCheck(HealthCheckRequestTs),
    RecordDiagnostics(super::diagnostics::RecordDiagnosticsRequestTs),
    ExchangeActivity(super::activity::ExchangeActivityRequestTs),
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct GetStatusRequestTs {}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct HealthCheckRequestTs {}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct NativeResponseTs {
    pub success: bool,
    pub error: String,
    pub request_id: String,
    pub response: Option<NativeResponseCase>,
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(tag = "case", content = "value")] // Buf JSON と互換
pub enum NativeResponseCase {
    SyncGamesResult(super::sync::SyncBatchResultTs),
    StatusResult(super::status::SyncStatusTs),
    ConfigResult(super::status::ConfigUpdateResultTs),
    HealthCheckResult(HealthCheckResultTs),
    RecordDiagnosticsResult(super::diagnostics::RecordDiagnosticsResultTs),
    ExchangeActivityResult(super::activity::ExchangeActivityResultTs),
}

#[typeshare]
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct HealthCheckResultTs {
    pub message: String,
    pub version: String,
}
