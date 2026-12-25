#[cfg(test)]
mod tests;

use std::{fs, path::Path};

use std::sync::Arc;
use tauri::AppHandle;

use crate::image_resize::ResizeSource;
use crate::thumbnail as thumb;
use anyhow::Context as _;
use domain::file::save_icon_to_png as domain_save_icon_to_png;
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};
use domain::{icon::IconService, works::Work, StrId};
use fast_image_resize as fr;
use image::{io::Reader as ImageReader, ColorType, ImageEncoder};
use std::io::{BufWriter, Write};

// (tests use `process_square_icon` exposed at module scope below)

pub fn process_square_icon(src: &str, dst: &str, target_short_px: u32) -> anyhow::Result<()> {
    let img = ImageReader::open(src)
        .context("open image failed")?
        .decode()
        .context("decode image failed")?;
    save_square_icon(&ResizeSource::new(img)?, dst, target_short_px)
}

pub(crate) fn save_square_icon(source: &ResizeSource, dst: &str, side: u32) -> anyhow::Result<()> {
    let (w, h) = source.dimensions();
    let (width, height) = if w <= h {
        (side, ((h as f32 / w as f32) * side as f32).round() as u32)
    } else {
        (((w as f32 / h as f32) * side as f32).round() as u32, side)
    };
    let mut pixels = source.resize(width, height, fr::FilterType::Box)?;

    // 横長なら中央の各行を先頭に詰める。縦長なら中央の連続した範囲を直接使える。
    let row = side as usize * 4;
    let stride = width as usize * 4;
    let x = ((width - side) / 2) as usize * 4;
    let y = ((height - side) / 2) as usize;
    if stride != row {
        for i in 0..side as usize {
            let start = i * stride + x;
            pixels.copy_within(start..start + row, i * row);
        }
    }
    let start = y * stride;
    let mut out = BufWriter::new(fs::File::create(dst)?);
    image::codecs::png::PngEncoder::new(&mut out).write_image(
        &pixels[start..start + row * side as usize],
        side,
        side,
        ColorType::Rgba8,
    )?;
    out.flush()?;
    Ok(())
}

enum Backend {
    Tauri {
        handle: Arc<AppHandle>,
        resolver: Arc<dyn SavePathResolver>,
    },
    Host {
        resolver: Arc<dyn SavePathResolver>,
    },
}

pub struct IconServiceImpl {
    backend: Backend,
}

impl IconServiceImpl {
    pub fn new_from_app_handle(
        handle: Arc<AppHandle>,
        resolver: Arc<dyn SavePathResolver>,
    ) -> Self {
        Self {
            backend: Backend::Tauri { handle, resolver },
        }
    }
    pub fn new_from_root_path(_root_dir: String) -> Self {
        Self {
            backend: Backend::Host {
                resolver: Arc::new(DirsSavePathResolver::default()),
            },
        }
    }

    pub(crate) fn build_icon_path_host(
        resolver: &dyn SavePathResolver,
        id: &StrId<Work>,
    ) -> anyhow::Result<String> {
        Ok(resolver.icon_png_path(&id.value))
    }

    pub(crate) fn write_default_icon(save_path: &str) -> anyhow::Result<()> {
        let bytes = include_bytes!("../../../icons/notfound.png");
        let mut file = std::fs::File::create(save_path)?;
        file.write_all(bytes)?;
        Ok(())
    }

    const ICON_TARGET_SHORT_PX: u32 = 256;
}

impl IconService for IconServiceImpl {
    async fn save_icon_from_path(&self, id: &StrId<Work>, source_path: &str) -> anyhow::Result<()> {
        match &self.backend {
            Backend::Tauri { handle, resolver } => {
                let _ =
                    domain_save_icon_to_png(handle, resolver.as_ref(), source_path, id)?.await??;
                Ok(())
            }
            Backend::Host { resolver } => {
                let save_path = Self::build_icon_path_host(&**resolver, id)?;
                // Host では PNG のみ受け付け、それ以外はフォールバック
                if source_path.to_lowercase().ends_with("png") {
                    match std::fs::copy(source_path, &save_path) {
                        Ok(_) => Ok(()),
                        Err(e) => {
                            log::warn!("copy png failed: {}", e);
                            Self::write_default_icon(&save_path)
                        }
                    }
                } else {
                    // fallback: デフォルト
                    Self::write_default_icon(&save_path)
                }
            }
        }
    }

    async fn save_icon_from_url(&self, id: &StrId<Work>, url: &str) -> anyhow::Result<()> {
        if url.is_empty() {
            return Ok(());
        }
        match &self.backend {
            Backend::Tauri { resolver, .. } => {
                let save_path = resolver.icon_png_path(&id.value);
                // 既に存在すればスキップ
                if Path::new(&save_path).exists() {
                    return Ok(());
                }
                let dir = Path::new(&save_path)
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| Path::new(".").to_path_buf());
                fs::create_dir_all(&dir).ok();
                let filename = url::Url::parse(url)
                    .ok()
                    .and_then(|u| {
                        u.path_segments()
                            .and_then(|mut s| s.next_back())
                            .map(|s| s.to_string())
                    })
                    .unwrap_or_else(|| "icon".to_string());
                let orig = dir.join(format!("{}-{}", id.value, filename));
                thumb::download_to_file(url, &orig.to_string_lossy()).await?;
                match process_square_icon(
                    &orig.to_string_lossy(),
                    &save_path,
                    Self::ICON_TARGET_SHORT_PX,
                ) {
                    Ok(_) => Ok(()),
                    Err(e) => {
                        log::warn!("icon process failed: {}", e);
                        Self::write_default_icon(&save_path)
                    }
                }
            }
            Backend::Host { resolver } => {
                let save_path = Self::build_icon_path_host(&**resolver, id)?;
                if Path::new(&save_path).exists() {
                    return Ok(());
                }
                let filename = url::Url::parse(url)
                    .ok()
                    .and_then(|u| {
                        u.path_segments()
                            .and_then(|mut s| s.next_back())
                            .map(|s| s.to_string())
                    })
                    .unwrap_or_else(|| "icon".to_string());
                let orig = std::env::temp_dir()
                    .join("launcherg-images")
                    .join(format!("{}-{}", id.value, filename));
                thumb::download_to_file(url, &orig.to_string_lossy()).await?;
                match process_square_icon(
                    &orig.to_string_lossy(),
                    &save_path,
                    Self::ICON_TARGET_SHORT_PX,
                ) {
                    Ok(_) => Ok(()),
                    Err(e) => {
                        log::warn!("icon process failed: {}", e);
                        Self::write_default_icon(&save_path)
                    }
                }
            }
        }
    }

    async fn save_default_icon(&self, id: &StrId<Work>) -> anyhow::Result<()> {
        match &self.backend {
            Backend::Tauri { resolver, .. } => {
                let save_path = resolver.icon_png_path(&id.value);
                Self::write_default_icon(&save_path)
            }
            Backend::Host { resolver } => {
                let save_path = Self::build_icon_path_host(&**resolver, id)?;
                Self::write_default_icon(&save_path)
            }
        }
    }
}
