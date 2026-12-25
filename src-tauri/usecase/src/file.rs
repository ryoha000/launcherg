use std::io::prelude::*;
use std::sync::Arc;

use derive_new::new;
use domain::service::save_path_resolver::SavePathResolver;
use domain::works::Work;
use domain::StrId;

use domain::file::PlayHistory;

#[derive(new)]
pub struct FileUseCase {
    resolver: Arc<dyn SavePathResolver>,
}

impl FileUseCase {
    pub fn get_new_upload_image_path(&self, id: &str) -> anyhow::Result<String> {
        // 既存の数値IDとUUIDをディレクトリ名として扱い、パスの指定は受け付けない。
        anyhow::ensure!(
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "invalid work id"
        );
        Ok(self.resolver.memo_image_new_png_path(id))
    }

    pub async fn upload_image(&self, id: &str, png: &[u8]) -> anyhow::Result<String> {
        anyhow::ensure!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "expected PNG data");
        let path = self.get_new_upload_image_path(id)?;
        tokio::fs::write(&path, png).await?;
        Ok(path)
    }

    pub async fn get_play_time_minutes(&self, work_id: StrId<Work>) -> anyhow::Result<f32> {
        let resolver = self.resolver.clone();
        tokio::task::spawn_blocking(move || {
            let path = resolver.play_history_jsonl_path(work_id);
            let file = match std::fs::File::open(path) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0.0),
                Err(error) => return Err(error.into()),
            };
            // 各行のバッファを再利用し、長期間の履歴でもメモリ使用量を一定にする。
            let mut reader = std::io::BufReader::new(file);
            let mut line = Vec::new();
            let mut minutes = 0.0;
            while reader.read_until(b'\n', &mut line)? != 0 {
                if let Ok(history) = serde_json::from_slice::<PlayHistory>(&line) {
                    minutes += history.minutes;
                }
                line.clear();
            }
            Ok(minutes)
        })
        .await?
    }
}

#[cfg(test)]
#[path = "file_test.rs"]
mod tests;
