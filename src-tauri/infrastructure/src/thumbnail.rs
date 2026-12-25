use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    time::Duration,
};

use crate::image_resize::ResizeSource;
use anyhow::Context as _;
use fast_image_resize::FilterType;
use image::ImageFormat;
use tempfile::NamedTempFile;

use domain::service::save_path_resolver::SavePathResolver;
use domain::{thumbnail::ThumbnailService, works::Work, StrId};

// 同じ配信元のサムネイルには接続プールを再利用する。
static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

pub(crate) async fn download(url: &str) -> anyhow::Result<bytes::Bytes> {
    let res = HTTP_CLIENT
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("download failed")?
        .error_for_status()
        .context("download returned an HTTP error")?;
    res.bytes().await.context("read body failed")
}

pub async fn download_to_file(url: &str, path: &str) -> anyhow::Result<()> {
    tokio::fs::write(path, download(url).await?).await?;
    Ok(())
}

pub(crate) async fn download_cover(url: &str, dst: &str) -> anyhow::Result<String> {
    let bytes = download(url).await?;
    let dst = PathBuf::from(dst);
    tokio::task::spawn_blocking(move || save_cover(bytes.as_ref(), &dst)).await?
}

const ORIGINAL_EXTENSIONS: [&str; 4] = ["jpg", "png", "webp", "gif"];

fn original_path(thumbnail: &Path, ext: &str) -> PathBuf {
    let mut path = thumbnail.with_file_name("originals");
    path.push(thumbnail.file_name().unwrap_or_default());
    path.with_extension(ext)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let dir = path.parent().context("missing image directory")?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist(path)?;
    Ok(())
}

/// 拡張子や Content-Type が実データと異なる場合も、元画像は実際の形式で保存する。
pub(crate) fn save_cover(bytes: &[u8], dst: &Path) -> anyhow::Result<String> {
    PreparedImage::decode(bytes)?.save_cover(bytes, dst)
}

pub(crate) struct PreparedImage {
    pub pixels: ResizeSource,
    extension: &'static str,
    converted_png: Option<Vec<u8>>,
}

impl PreparedImage {
    pub fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        let format = image::guess_format(bytes)?;
        let img = image::load_from_memory_with_format(bytes, format)?;
        let mut converted_png = None;
        let extension = match format {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Png => "png",
            ImageFormat::WebP => "webp",
            ImageFormat::Gif => "gif",
            _ => {
                // WebView で表示できない形式は原寸の PNG に変換する。
                let mut png = std::io::Cursor::new(Vec::new());
                img.write_to(&mut png, ImageFormat::Png)?;
                converted_png = Some(png.into_inner());
                "png"
            }
        };
        Ok(Self {
            pixels: ResizeSource::new(img)?,
            extension,
            converted_png,
        })
    }

    pub fn save_cover(&self, bytes: &[u8], dst: &Path) -> anyhow::Result<String> {
        let (width, height) = self.pixels.dimensions();
        let dst_width = 400;
        let dst_height = (height as f32 / width as f32 * dst_width as f32) as u32;
        let resized = self
            .pixels
            .resize(dst_width, dst_height, FilterType::Lanczos3)?;
        let encoded = webp::Encoder::from_rgba(&resized, dst_width, dst_height)
            .encode_simple(false, 85.0)
            .map_err(|err| anyhow::anyhow!("WebP encoding failed: {err:?}"))?;

        let original = original_path(dst, self.extension);
        write_atomic(&original, self.converted_png.as_deref().unwrap_or(bytes))?;
        write_atomic(dst, &encoded)?;
        // カタログの差し替えで形式が変わった場合に古い元画像を選ばない。
        for old in ORIGINAL_EXTENSIONS {
            if old != self.extension {
                let _ = fs::remove_file(original_path(dst, old));
            }
        }
        Ok(original.to_string_lossy().into_owned())
    }
}

pub struct ThumbnailServiceImpl {
    resolver: Arc<dyn SavePathResolver>,
}

impl ThumbnailServiceImpl {
    pub fn new(resolver: Arc<dyn SavePathResolver>) -> Self {
        Self { resolver }
    }
}

impl ThumbnailService for ThumbnailServiceImpl {
    fn cached_original(&self, id: &StrId<Work>) -> Option<String> {
        for thumbnail in self.resolver.thumbnail_candidates(&id.value) {
            for ext in ORIGINAL_EXTENSIONS {
                let path = original_path(&thumbnail, ext);
                if path.is_file() {
                    return Some(path.to_string_lossy().into_owned());
                }
            }
        }
        None
    }

    async fn save_thumbnail(&self, id: &StrId<Work>, url: &str) -> anyhow::Result<String> {
        let dst = self.resolver.thumbnail_webp_path(&id.value);
        download_cover(url, &dst).await
    }

    async fn get_thumbnail_size(&self, id: &StrId<Work>) -> anyhow::Result<Option<(u32, u32)>> {
        Ok(image::image_dimensions(self.resolver.thumbnail_path(&id.value)).ok())
    }
}
