use crate::{
    works::{DlsiteWork, DmmWork, NewDlsiteWork, NewDmmWork, NewWork, Work, WorkDetails},
    Id, StrId,
};
use anyhow::Result;
use chrono::{DateTime, Local};

#[derive(Clone, Debug)]
pub struct LocalWorkRegistration {
    pub work_id: StrId<Work>,
    pub title: String,
    pub egs_id: Option<i32>,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct WorkRegistrationCandidate {
    pub work_id: StrId<Work>,
    pub title: String,
    pub has_store: bool,
    pub has_local: bool,
    pub local_source: Option<String>,
    pub install_path: Option<String>,
}

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait WorkRepository {
    /// 実際に表示状態が変わった作品のみを返す。
    async fn set_hidden(
        &mut self,
        work_ids: Vec<StrId<Work>>,
        hidden: bool,
    ) -> Result<Vec<StrId<Work>>>;
    async fn find_work_id_by_local_source(&mut self, source: &str) -> Result<Option<StrId<Work>>>;
    async fn insert_local_source(&mut self, work_id: StrId<Work>, source: &str) -> Result<()>;
    async fn update_title(&mut self, work_id: StrId<Work>, title: &str) -> Result<()>;
    async fn list_local_registrations(&mut self) -> Result<Vec<LocalWorkRegistration>>;
    async fn find_registration_candidates(
        &mut self,
        erogamescape_id: i32,
    ) -> Result<Vec<WorkRegistrationCandidate>>;
    async fn upsert(&mut self, new_work: &NewWork) -> Result<StrId<Work>>;
    async fn find_by_title(&mut self, title: &str) -> Result<Option<Work>>;
    async fn list_unlinked_purchases(&mut self) -> Result<Vec<Work>>;
    /// 照合中に別の連携・改名・削除が行われた作品には書き込まない。
    async fn link_unmapped_purchases(&mut self, matches: Vec<(Work, i32)>) -> Result<usize>;
    async fn list_entries(&mut self) -> Result<Vec<crate::works::WorkListEntry>>;
    async fn list_all_details(&mut self) -> Result<Vec<WorkDetails>>;
    async fn find_details_by_work_id(
        &mut self,
        work_id: StrId<Work>,
    ) -> Result<Option<WorkDetails>>;
    async fn delete(&mut self, id: StrId<Work>) -> Result<()>;
    async fn find_work_ids_by_erogamescape_ids(
        &mut self,
        erogamescape_ids: &[i32],
    ) -> Result<Vec<(i32, StrId<Work>)>>;
    async fn upsert_erogamescape_map(
        &mut self,
        work_id: StrId<Work>,
        erogamescape_id: i32,
    ) -> Result<()>;
    /// 作品IDとカタログの画像URLのみを返す。カタログが共通でも保存先は作品ごとに異なる。
    async fn list_catalog_thumbnail_sources(&mut self) -> Result<Vec<(String, String)>>;
    async fn fill_missing_thumbnail_sizes(
        &mut self,
        sizes: Vec<(String, i32, i32)>,
    ) -> Result<usize>;
    async fn list_work_ids_missing_thumbnail_size(&mut self) -> Result<Vec<StrId<Work>>>;
    async fn upsert_work_thumbnail_size(
        &mut self,
        work_id: StrId<Work>,
        width: i32,
        height: i32,
    ) -> Result<()>;
    async fn update_last_play_at_by_work_id(
        &mut self,
        work_id: StrId<Work>,
        last_play_at: DateTime<Local>,
    ) -> Result<()>;
    async fn update_install_by_work_id(
        &mut self,
        work_id: StrId<Work>,
        install_at: DateTime<Local>,
        original_path: String,
    ) -> Result<()>;
}

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait DmmWorkRepository {
    async fn list_unlinked_works(&mut self) -> Result<Vec<Work>>;
    async fn upsert(&mut self, new_work: &NewDmmWork) -> Result<Id<DmmWork>>;
    async fn find_by_store_key(
        &mut self,
        store_id: &str,
        category: &str,
        subcategory: &str,
    ) -> Result<Option<DmmWork>>;
    async fn find_by_store_id(&mut self, store_id: &str) -> Result<Option<DmmWork>>;
    async fn find_by_store_keys(
        &mut self,
        keys: &[(String, String, String)],
    ) -> Result<Vec<DmmWork>>;
    async fn find_by_work_id(&mut self, work_id: StrId<Work>) -> Result<Option<DmmWork>>;
}

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait DlsiteWorkRepository {
    async fn list_unlinked_works(&mut self) -> Result<Vec<Work>>;
    async fn upsert(&mut self, new_work: &NewDlsiteWork) -> Result<Id<DlsiteWork>>;
    async fn find_by_store_key(
        &mut self,
        store_id: &str,
        category: &str,
    ) -> Result<Option<DlsiteWork>>;
    async fn find_by_store_id(&mut self, store_id: &str) -> Result<Option<DlsiteWork>>;
}
