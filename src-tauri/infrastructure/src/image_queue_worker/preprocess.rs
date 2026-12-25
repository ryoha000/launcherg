use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

use domain::save_image_queue::{ImagePreprocess, ImageSaveQueueRow};
use tokio::sync::OnceCell;

use crate::thumbnail::{download, PreparedImage};

/// 同じ URL を同時に処理している間だけ、レスポンスとデコード結果を保持する。
#[derive(Default)]
pub(super) struct RemoteImage {
    bytes: OnceCell<bytes::Bytes>,
    decoded: OnceLock<anyhow::Result<PreparedImage>>,
}

impl RemoteImage {
    pub async fn save(self: Arc<Self>, job: &ImageSaveQueueRow) -> anyhow::Result<()> {
        let bytes = self
            .bytes
            .get_or_try_init(|| download(&job.src))
            .await?
            .clone();
        let dst = job.dst_path.clone();
        let preprocess = job.preprocess;
        tokio::task::spawn_blocking(move || {
            let image = || {
                self.decoded
                    .get_or_init(|| PreparedImage::decode(&bytes))
                    .as_ref()
                    .map_err(|err| anyhow::anyhow!("{err:#}"))
            };
            match preprocess {
                ImagePreprocess::ResizeAndCropSquare256 => {
                    crate::icon::save_square_icon(&image()?.pixels, &dst, 256)
                }
                ImagePreprocess::ResizeForWidth400 => {
                    image()?.save_cover(&bytes, Path::new(&dst)).map(|_| ())
                }
                ImagePreprocess::None => Ok(std::fs::write(&dst, &bytes)?),
            }
        })
        .await?
    }
}

pub fn run_preprocess(
    src_path: &str,
    dst_path: &str,
    preprocess: ImagePreprocess,
) -> anyhow::Result<()> {
    match preprocess {
        ImagePreprocess::ResizeAndCropSquare256 => {
            crate::icon::process_square_icon(src_path, dst_path, 256)
        }
        ImagePreprocess::ResizeForWidth400 => {
            crate::thumbnail::save_cover(&std::fs::read(src_path)?, std::path::Path::new(dst_path))
                .map(|_| ())
        }
        ImagePreprocess::None => std::fs::copy(src_path, dst_path)
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!(e)),
    }
}
