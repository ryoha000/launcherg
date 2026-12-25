use std::sync::Arc;

use derive_new::new;

use domain::windows::process::ProcessWindows;
use domain::windows::WindowsExt;

#[derive(new)]
pub struct ProcessUseCase<R: WindowsExt> {
    windows: Arc<R>,
}

impl<R: WindowsExt + Send + Sync + 'static> ProcessUseCase<R> {
    pub async fn save_screenshot_by_pid(
        &self,
        process_id: u32,
        filepath: &str,
    ) -> anyhow::Result<()> {
        let windows = self.windows.clone();
        let filepath = filepath.to_owned();
        tokio::task::spawn_blocking(move || {
            windows
                .process()
                .save_screenshot_by_process_id(process_id, &filepath)
        })
        .await?
    }
}
