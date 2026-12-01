use std::{
    fs,
    io::{BufWriter, Write},
    num::NonZeroU32,
    path::Path,
};

use anyhow::Context as _;
use fast_image_resize as fr;
use image::{io::Reader as ImageReader, ColorType, ImageEncoder};

use domain::service::save_path_resolver::SavePathResolver;
use domain::{thumbnail::ThumbnailService, works::Work, StrId};

pub fn build_thumbnail_paths(
    resolver: &dyn SavePathResolver,
    id: &StrId<Work>,
    src_url: &str,
) -> anyhow::Result<(String, String)> {
    let resized = resolver.thumbnail_png_path(&id.value);
    let ext = std::path::Path::new(src_url)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");
    let orig = resolver.tmp_unique_path_with_ext(ext);
    Ok((orig, resized))
}

pub async fn download_to_file(url: &str, path: &str) -> anyhow::Result<()> {
    let client = reqwest::Client::new();
    let res = client
        .get(url)
        .send()
        .await
        .context("download failed")?
        .error_for_status()
        .context("download returned an HTTP error")?;
    let bytes = res.bytes().await.context("read body failed")?;
    let mut file = std::fs::File::create(path).context("create file failed")?;
    file.write_all(&bytes).context("write file failed")?;
    Ok(())
}

pub fn resize_image(src: &str, dst: &str, dst_width_px: u32) -> anyhow::Result<()> {
    let img = ImageReader::open(src)
        .context("open image failed")?
        .with_guessed_format()
        .context("detect image format failed")?
        .decode()
        .context("decode image failed")?;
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
    let mut resizer = fr::Resizer::new(fr::ResizeAlg::Convolution(fr::FilterType::Box));
    resizer.resize(&src_image.view(), &mut dst_view)?;
    alpha_mul_div.divide_alpha_inplace(&mut dst_view)?;

    let mut result_buf = BufWriter::new(fs::File::create(&dst)?);
    image::codecs::png::PngEncoder::new(&mut result_buf).write_image(
        dst_image.buffer(),
        dst_width.get(),
        dst_height.get(),
        ColorType::Rgba8,
    )?;

    Ok(())
}

pub async fn save_thumbnail(
    resolver: &dyn SavePathResolver,
    id: &StrId<Work>,
    url: &str,
    width: u32,
) -> anyhow::Result<()> {
    if url.is_empty() {
        return Ok(());
    }
    let (_orig, resized) = build_thumbnail_paths(resolver, id, url)?;
    if Path::new(&resized).exists() {
        return Ok(());
    }
    let (orig, resized) = build_thumbnail_paths(resolver, id, url)?;
    download_to_file(url, &orig).await?;
    resize_image(&orig, &resized, width)?;
    Ok(())
}

pub struct ThumbnailServiceImpl {
    resolver: std::sync::Arc<dyn SavePathResolver>,
}

impl ThumbnailServiceImpl {
    pub fn new(resolver: std::sync::Arc<dyn SavePathResolver>) -> Self {
        Self { resolver }
    }
}

impl ThumbnailService for ThumbnailServiceImpl {
    async fn save_thumbnail(&self, id: &StrId<Work>, url: &str) -> anyhow::Result<()> {
        save_thumbnail(self.resolver.as_ref(), id, url, 400).await
    }

    async fn get_thumbnail_size(&self, id: &StrId<Work>) -> anyhow::Result<Option<(u32, u32)>> {
        let resized = self.resolver.thumbnail_png_path(&id.value);
        if !Path::new(&resized).exists() {
            return Ok(None);
        }
        match image::image_dimensions(resized) {
            Ok((w, h)) => Ok(Some((w, h))),
            Err(_) => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resize_image_拡張子と異なるpng形式を読み取る() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("source.jpg");
        let dst = dir.path().join("result.png");
        image::RgbImage::new(4, 2)
            .save_with_format(&src, image::ImageFormat::Png)
            .unwrap();
        super::resize_image(src.to_str().unwrap(), dst.to_str().unwrap(), 8).unwrap();
        assert_eq!(image::image_dimensions(dst).unwrap(), (8, 4));
    }
}
