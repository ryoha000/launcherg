use domain::service::{image_paths::ImagePaths, save_path_resolver::SavePathResolver};
use domain::works::WorkListEntry;
use serde::Serialize;

use super::parent_dmm_pack::DmmPackKeysVm;
use super::work_details::display_time;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImageLocationVm {
    directory: String,
    extension: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkListVm {
    pub(super) items: Vec<WorkListItemVm>,
    icons: Vec<ImageLocationVm>,
    thumbnails: Vec<ImageLocationVm>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StoreItemVm {
    store_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_pack: Option<DmmPackKeysVm>,
}

/// 詳細画面用の情報は一覧の通信に含めない。
pub struct WorkListItemVm {
    id: String,
    title: String,
    is_hidden: bool,
    has_path: bool,
    registered_at: String,
    dmm: Option<StoreItemVm>,
    dlsite: Option<StoreItemVm>,
    erogamescape_id: Option<i32>,
    gamename_ruby: Option<String>,
    brandname: Option<String>,
    brandname_ruby: Option<String>,
    sellday: Option<String>,
    is_nukige: Option<bool>,
    like_at: Option<String>,
    install_at: Option<String>,
    last_play_at: Option<String>,
    icon_location: Option<usize>,
    pub(super) thumbnail_location: Option<usize>,
    thumbnail_width: Option<i32>,
    thumbnail_height: Option<i32>,
}

// 画像パスの共通部分と同様、数万回繰り返す項目名を転送しない。
// src/lib/command.ts の WorkListRow と順序を合わせる。null の位置も省略しない。
impl Serialize for WorkListItemVm {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeTuple;
        let mut row = serializer.serialize_tuple(20)?;
        row.serialize_element(&self.id)?;
        row.serialize_element(&self.title)?;
        row.serialize_element(&self.is_hidden)?;
        row.serialize_element(&self.has_path)?;
        row.serialize_element(&self.registered_at)?;
        row.serialize_element(&self.dmm)?;
        row.serialize_element(&self.dlsite)?;
        row.serialize_element(&self.erogamescape_id)?;
        row.serialize_element(&self.gamename_ruby)?;
        row.serialize_element(&self.brandname)?;
        row.serialize_element(&self.brandname_ruby)?;
        row.serialize_element(&self.sellday)?;
        row.serialize_element(&self.is_nukige)?;
        row.serialize_element(&self.like_at)?;
        row.serialize_element(&self.install_at)?;
        row.serialize_element(&self.last_play_at)?;
        row.serialize_element(&self.icon_location)?;
        row.serialize_element(&self.thumbnail_location)?;
        row.serialize_element(&self.thumbnail_width)?;
        row.serialize_element(&self.thumbnail_height)?;
        row.end()
    }
}

impl WorkListVm {
    pub fn from_list(rows: Vec<WorkListEntry>, resolver: &dyn SavePathResolver) -> Self {
        if rows.is_empty() {
            return Self {
                items: Vec::new(),
                icons: Vec::new(),
                thumbnails: Vec::new(),
            };
        }
        let icons = ImagePaths::icons(resolver, rows.len());
        let thumbnails = ImagePaths::thumbnails(resolver, rows.len());
        let locations = |paths: &ImagePaths| {
            paths
                .locations()
                .map(|(path, extension)| ImageLocationVm {
                    directory: path.join("").to_string_lossy().into_owned(),
                    extension,
                })
                .collect()
        };
        Self {
            items: rows
                .into_iter()
                .map(|row| WorkListItemVm::from((row, &icons, &thumbnails)))
                .collect(),
            icons: locations(&icons),
            thumbnails: locations(&thumbnails),
        }
    }
}

impl From<(WorkListEntry, &ImagePaths, &ImagePaths)> for WorkListItemVm {
    fn from((row, icons, thumbnails): (WorkListEntry, &ImagePaths, &ImagePaths)) -> Self {
        let id = row.work.id.value;
        let thumbnail_location = thumbnails.existing_index(&id);
        let size = row.thumbnail_size.filter(|_| thumbnail_location.is_some());
        Self {
            icon_location: icons.existing_index(&id),
            thumbnail_location,
            thumbnail_width: size.as_ref().map(|s| s.width),
            thumbnail_height: size.as_ref().map(|s| s.height),
            id,
            title: row.work.title,
            is_hidden: row.is_hidden,
            has_path: row.has_path,
            registered_at: display_time(row.registered_at),
            dmm: row.dmm_store_id.map(|store_id| StoreItemVm {
                store_id,
                parent_pack: row.parent_pack.map(|pack| DmmPackKeysVm {
                    store_id: pack.store_id,
                    category: pack.category,
                    subcategory: pack.subcategory,
                }),
            }),
            dlsite: row.dlsite_store_id.map(|store_id| StoreItemVm {
                store_id,
                parent_pack: None,
            }),
            erogamescape_id: row.erogamescape_id,
            gamename_ruby: row.gamename_ruby,
            brandname: row.brandname,
            brandname_ruby: row.brandname_ruby,
            sellday: row.sellday,
            is_nukige: row.is_nukige,
            like_at: row.like_at.map(display_time),
            install_at: row.install_at.map(display_time),
            last_play_at: row.last_play_at.map(display_time),
        }
    }
}

#[cfg(test)]
#[path = "work_list_test.rs"]
mod tests;
