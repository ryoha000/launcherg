use domain::save_image_queue::ImageSrcType;
use domain::service::save_path_resolver::SavePathResolver;
use domain::windows::WindowsExt;

use crate::image_queue_worker::types::{Cleanup, LocalSource, SourceDecision};

pub mod exe;
#[cfg(test)]
mod exe_test;
pub mod path;
#[cfg(test)]
mod path_test;
pub mod shortcut;
#[cfg(test)]
mod shortcut_test;
pub mod url;
#[cfg(test)]
mod url_test;

pub async fn resolve_source<W: WindowsExt>(
    windows: &W,
    resolver: &dyn SavePathResolver,
    src: &str,
    src_type: ImageSrcType,
) -> anyhow::Result<SourceDecision> {
    Ok(match src_type {
        ImageSrcType::Url => {
            let tmp = url::resolve_to_tmp(resolver, src).await?;
            SourceDecision::Use(LocalSource::temporary(tmp))
        }
        ImageSrcType::Path => {
            SourceDecision::Use(LocalSource::new(path::resolve(src), Cleanup::None))
        }
        ImageSrcType::Shortcut => shortcut::resolve(windows, resolver, src)?,
        ImageSrcType::Exe => exe::resolve(resolver, src)?,
    })
}

/// アイコンの変換に直結できる場合は、外部プログラムと中間 PNG を経由しない。
/// 抽出できない実行ファイルは従来の処理に任せる。
#[cfg(windows)]
pub(super) fn read_icon(
    src: &str,
    src_type: ImageSrcType,
    metas: &std::collections::HashMap<String, domain::file::LnkMetadata>,
) -> Option<image::RgbaImage> {
    let path = match src_type {
        ImageSrcType::Exe => src,
        ImageSrcType::Shortcut => {
            let meta = metas.get(src)?;
            let path = if meta.icon.trim().is_empty() {
                meta.path.trim()
            } else {
                meta.icon.trim()
            };
            let ext = std::path::Path::new(path).extension()?;
            if ext.eq_ignore_ascii_case("ico") {
                let image = domain::file::decode_ico(path).ok()?;
                return image::RgbaImage::from_raw(
                    image.width(),
                    image.height(),
                    image.rgba_data().to_vec(),
                );
            }
            if !ext.eq_ignore_ascii_case("exe") {
                return None;
            }
            path
        }
        ImageSrcType::Path | ImageSrcType::Url => return None,
    };
    crate::windowsimpl::icon::extract(path).ok()
}

/// キュー内ではショートカットのメタデータを取得済みのため COM の呼び出しを繰り返さない。
pub(super) fn resolve_local(
    resolver: &dyn SavePathResolver,
    src: &str,
    src_type: ImageSrcType,
    shortcut_metas: &std::collections::HashMap<String, domain::file::LnkMetadata>,
) -> anyhow::Result<SourceDecision> {
    match src_type {
        ImageSrcType::Url => anyhow::bail!("expected a local image"),
        ImageSrcType::Path => Ok(SourceDecision::Use(LocalSource::new(
            path::resolve(src),
            Cleanup::None,
        ))),
        ImageSrcType::Shortcut => shortcut::decision_from_metadata(resolver, src, shortcut_metas),
        ImageSrcType::Exe => exe::resolve(resolver, src),
    }
}
