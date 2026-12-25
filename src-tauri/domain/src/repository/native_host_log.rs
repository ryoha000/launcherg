use crate::native_host_log::{HostLogLevel, HostLogType, NativeHostLogRow};

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait NativeHostLogRepository {
    async fn insert_logs(
        &mut self,
        logs: Vec<crate::native_host_log::NewNativeHostLog>,
    ) -> anyhow::Result<()>;
    async fn insert_log(
        &mut self,
        level: HostLogLevel,
        typ: HostLogType,
        message: &str,
    ) -> anyhow::Result<()>;
    async fn list_logs(
        &mut self,
        limit: i64,
        offset: i64,
        level: Option<HostLogLevel>,
        typ: Option<HostLogType>,
        preview_chars: Option<u32>,
    ) -> anyhow::Result<Vec<NativeHostLogRow>>;
    async fn find_message(&mut self, id: i32) -> anyhow::Result<Option<String>>;
    async fn count_logs(
        &mut self,
        level: Option<HostLogLevel>,
        typ: Option<HostLogType>,
    ) -> anyhow::Result<i64>;
}
