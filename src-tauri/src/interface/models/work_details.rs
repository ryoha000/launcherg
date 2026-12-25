use domain::service::image_paths::ImagePaths;
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};

use crate::domain::works::WorkDetails;
use crate::interface::models::parent_dmm_pack::DmmPackKeysVm;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkDetailsVm {
    pub is_hidden: bool,
    pub id: String,
    pub title: String,
    pub dmm: Option<DmmSideVm>,
    pub dlsite: Option<DlsiteSideVm>,
    pub erogamescape_id: Option<i32>,
    pub erogamescape_information: Option<ErogamescapeInformationVm>,
    pub icon: Option<IconVm>,
    pub thumbnail: Option<ThumbnailVm>,
    pub latest_download_path: Option<LatestWorkDownloadPathVm>,
    pub original_path: Option<String>,
    pub like_at: Option<String>,
    pub install_at: Option<String>,
    pub last_play_at: Option<String>,
    pub registered_at: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DmmSideVm {
    pub id: i32,
    pub store_id: String,
    pub category: String,
    pub subcategory: String,
    pub parent_pack: Option<DmmPackKeysVm>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DlsiteSideVm {
    pub id: i32,
    pub store_id: String,
    pub category: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestWorkDownloadPathVm {
    pub id: i32,
    pub work_id: String,
    pub download_path: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErogamescapeInformationVm {
    pub gamename_ruby: String,
    pub brandname: String,
    pub brandname_ruby: String,
    pub sellday: String,
    pub is_nukige: bool,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailVm {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconVm {
    pub path: String,
}

impl From<WorkDetails> for WorkDetailsVm {
    fn from(w: WorkDetails) -> Self {
        let resolver = DirsSavePathResolver::default();
        Self::from_work_details_with_resolver(w, &resolver)
    }
}

impl WorkDetailsVm {
    pub fn from_list(rows: Vec<WorkDetails>, resolver: &dyn SavePathResolver) -> Vec<Self> {
        if rows.is_empty() {
            return Vec::new();
        }
        let icons = ImagePaths::icons(resolver, rows.len());
        let thumbnails = ImagePaths::thumbnails(resolver, rows.len());
        rows.into_iter()
            .map(|w| {
                let id = &w.work.id.value;
                let icon = icons.existing(id).map(|p| p.to_string_lossy().into_owned());
                let thumbnail = thumbnails
                    .existing(id)
                    .map(|p| p.to_string_lossy().into_owned());
                Self::from_resolved(w, icon, thumbnail)
            })
            .collect()
    }

    pub fn from_work_details_with_resolver(
        w: WorkDetails,
        resolver: &dyn SavePathResolver,
    ) -> Self {
        let id = &w.work.id.value;
        let icons = ImagePaths::icons(resolver, 1);
        let icon = icons.existing(id).unwrap_or_else(|| icons.destination(id));
        let thumbnail = resolver.thumbnail_path(id);
        Self::from_resolved(
            w,
            Some(icon.to_string_lossy().into_owned()),
            Some(thumbnail),
        )
    }

    fn from_resolved(
        w: WorkDetails,
        icon_path: Option<String>,
        thumbnail_path: Option<String>,
    ) -> Self {
        WorkDetailsVm {
            is_hidden: w.is_hidden,
            id: w.work.id.value,
            title: w.work.title,
            dmm: w.dmm.map(|d| DmmSideVm {
                id: d.id.value,
                store_id: d.store_id,
                category: d.category,
                subcategory: d.subcategory,
                parent_pack: d.parent_pack.map(|p| DmmPackKeysVm {
                    store_id: p.store_id,
                    category: p.category,
                    subcategory: p.subcategory,
                }),
            }),
            dlsite: w.dlsite.map(|d| DlsiteSideVm {
                id: d.id.value,
                store_id: d.store_id,
                category: d.category,
            }),
            erogamescape_id: w.erogamescape_id,
            erogamescape_information: w.erogamescape_information.map(|i| {
                ErogamescapeInformationVm {
                    gamename_ruby: i.gamename_ruby,
                    brandname: i.brandname,
                    brandname_ruby: i.brandname_ruby,
                    sellday: i.sellday,
                    is_nukige: i.is_nukige,
                }
            }),
            icon: icon_path.map(|p| IconVm { path: p }),
            thumbnail: thumbnail_path.map(|path| ThumbnailVm {
                path,
                width: w.thumbnail_size.as_ref().map(|s| s.width),
                height: w.thumbnail_size.as_ref().map(|s| s.height),
            }),
            latest_download_path: w.latest_download_path.map(|p| LatestWorkDownloadPathVm {
                id: p.id.value,
                work_id: p.work_id.value,
                download_path: p.download_path,
            }),
            original_path: w.original_path,
            like_at: w.like.map(|like| display_time(like.like_at)),
            install_at: w.install_at.map(display_time),
            last_play_at: w.last_play_at.map(display_time),
            registered_at: w.registered_at.map(display_time),
        }
    }
}

/// 一覧と詳細の両方で、ローカル日時を秒単位の同じ書式で表示する。
/// NaiveDateTime の標準書式から小数秒だけを除き、項目ごとの書式解析を省く。
pub(super) fn display_time(date: chrono::DateTime<chrono::Local>) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(19);
    write!(&mut text, "{}", date.naive_local()).expect("String への書き込み");
    if let Some(index) = text.find('.') {
        text.truncate(index);
    }
    text
}

#[cfg(test)]
#[path = "work_details_bench.rs"]
mod bench;
