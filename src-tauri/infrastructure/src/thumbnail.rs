use std::{
    fs,
    io::Write,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::Context as _;
use fast_image_resize as fr;
use image::ImageFormat;
use tempfile::NamedTempFile;

use domain::service::save_path_resolver::SavePathResolver;
use domain::{thumbnail::ThumbnailService, works::Work, StrId};

async fn download(url: &str) -> anyhow::Result<Vec<u8>> {
    let res = reqwest::Client::new()
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .context("download failed")?
        .error_for_status()
        .context("download returned an HTTP error")?;
    Ok(res.bytes().await.context("read body failed")?.to_vec())
}

pub async fn download_to_file(url: &str, path: &str) -> anyhow::Result<()> {
    fs::write(path, download(url).await?)?;
    Ok(())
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
    let format = image::guess_format(bytes)?;
    let img = image::load_from_memory_with_format(bytes, format)?;
    let dst_width_px = 400;
    let width = NonZeroU32::new(img.width()).ok_or_else(|| anyhow::anyhow!("invalid width"))?;
    let height = NonZeroU32::new(img.height()).ok_or_else(|| anyhow::anyhow!("invalid height"))?;
    let mut src_image = fr::Image::from_vec_u8(
        width,
        height,
        img.to_rgba8().into_raw(),
        fr::PixelType::U8x4,
    )?;

    let alpha_mul_div = fr::MulDiv::default();
    alpha_mul_div.multiply_alpha_inplace(&mut src_image.view_mut())?;

    let dst_width =
        NonZeroU32::new(dst_width_px).ok_or_else(|| anyhow::anyhow!("invalid dst width"))?;
    let dst_height =
        NonZeroU32::new((height.get() as f32 / width.get() as f32 * dst_width_px as f32) as u32)
            .ok_or_else(|| anyhow::anyhow!("invalid dst height"))?;
    let mut dst_image = fr::Image::new(dst_width, dst_height, src_image.pixel_type());
    let mut dst_view = dst_image.view_mut();
    let mut resizer = fr::Resizer::new(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3));
    resizer.resize(&src_image.view(), &mut dst_view)?;
    alpha_mul_div.divide_alpha_inplace(&mut dst_view)?;

    let encoded = webp::Encoder::from_rgba(dst_image.buffer(), dst_width.get(), dst_height.get())
        .encode_simple(false, 85.0)
        .map_err(|err| anyhow::anyhow!("WebP encoding failed: {err:?}"))?;

    let ext = match format {
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Png => "png",
        ImageFormat::WebP => "webp",
        ImageFormat::Gif => "gif",
        _ => "png",
    };
    let original = original_path(dst, ext);
    if ext == "png" && format != ImageFormat::Png {
        // WebView で表示できない形式は原寸の PNG に変換する。
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, ImageFormat::Png)?;
        write_atomic(&original, png.get_ref())?;
    } else {
        write_atomic(&original, bytes)?;
    }
    write_atomic(dst, &encoded)?;
    // カタログの差し替えで形式が変わった場合に古い元画像を選ばない。
    for old in ORIGINAL_EXTENSIONS {
        if old != ext {
            let _ = fs::remove_file(original_path(dst, old));
        }
    }
    Ok(original.to_string_lossy().into_owned())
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
        let bytes = download(url).await?;
        tokio::task::spawn_blocking(move || save_cover(&bytes, Path::new(&dst))).await?
    }

    async fn get_thumbnail_size(&self, id: &StrId<Work>) -> anyhow::Result<Option<(u32, u32)>> {
        Ok(image::image_dimensions(self.resolver.thumbnail_path(&id.value)).ok())
    }
}
