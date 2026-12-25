use std::sync::Arc;
use tauri::async_runtime::Mutex;

#[derive(Clone)]
pub struct TestRepositories {
    pub explored_cache: Arc<Mutex<crate::repository::explored_cache::MockExploredCacheRepository>>,
    pub all_game_cache: Arc<Mutex<crate::repository::all_game_cache::MockAllGameCacheRepository>>,
    pub app_settings: Arc<Mutex<crate::repository::app_settings::MockAppSettingsRepository>>,
    pub image_queue: Arc<Mutex<crate::repository::save_image_queue::MockImageSaveQueueRepository>>,
    pub host_log: Arc<Mutex<crate::repository::native_host_log::MockNativeHostLogRepository>>,
    pub dmm_work: Arc<Mutex<crate::repository::works::MockDmmWorkRepository>>,
    pub dlsite_work: Arc<Mutex<crate::repository::works::MockDlsiteWorkRepository>>,
    pub work: Arc<Mutex<crate::repository::works::MockWorkRepository>>,
    pub work_parent_packs:
        Arc<Mutex<crate::repository::work_parent_packs::MockWorkParentPacksRepository>>,
    pub work_download_path:
        Arc<Mutex<crate::repository::work_download_path::MockWorkDownloadPathRepository>>,
    pub work_lnk: Arc<Mutex<crate::repository::work_lnk::MockWorkLnkRepository>>,
    pub work_like: Arc<Mutex<crate::repository::work_like::MockWorkLikeRepository>>,
    pub work_link_pending_exe:
        Arc<Mutex<crate::work_link_pending_exe::MockWorkLinkPendingExeRepository>>,
    pub erogamescape: Arc<Mutex<crate::repository::erogamescape::MockErogamescapeRepository>>,
}

impl Default for TestRepositories {
    fn default() -> Self {
        Self {
            explored_cache: Arc::new(Mutex::new(Default::default())),
            all_game_cache: Arc::new(Mutex::new(Default::default())),
            app_settings: Arc::new(Mutex::new(Default::default())),
            image_queue: Arc::new(Mutex::new(Default::default())),
            host_log: Arc::new(Mutex::new(Default::default())),
            dmm_work: Arc::new(Mutex::new(Default::default())),
            dlsite_work: Arc::new(Mutex::new(Default::default())),
            work: Arc::new(Mutex::new(Default::default())),
            work_parent_packs: Arc::new(Mutex::new(Default::default())),
            work_download_path: Arc::new(Mutex::new(Default::default())),
            work_lnk: Arc::new(Mutex::new(Default::default())),
            work_like: Arc::new(Mutex::new(Default::default())),
            work_link_pending_exe: Arc::new(Mutex::new(Default::default())),
            erogamescape: Arc::new(Mutex::new(Default::default())),
        }
    }
}

impl crate::repository::RepositoriesExt for TestRepositories {
    type WorkRepo = TestRepositories;
    type DmmWorkRepo = TestRepositories;
    type DlsiteWorkRepo = TestRepositories;
    type AllGameCacheRepo = TestRepositories;
    type AppSettingsRepo = TestRepositories;
    type ExploredCacheRepo = TestRepositories;
    type ImageQueueRepo = TestRepositories;
    type HostLogRepo = TestRepositories;
    type WorkParentPacksRepo = TestRepositories;
    type ErogamescapeRepo = TestRepositories;
    type WorkDownloadPathRepo = TestRepositories;
    type WorkLnkRepo = TestRepositories;
    type WorkLikeRepo = TestRepositories;
    type WorkLinkPendingExeRepo = TestRepositories;
    fn work(&self) -> Self::WorkRepo {
        self.clone()
    }
    fn dmm_work(&self) -> Self::DmmWorkRepo {
        self.clone()
    }
    fn dlsite_work(&self) -> Self::DlsiteWorkRepo {
        self.clone()
    }
    fn all_game_cache(&self) -> Self::AllGameCacheRepo {
        self.clone()
    }
    fn app_settings(&self) -> Self::AppSettingsRepo {
        self.clone()
    }
    fn explored_cache(&self) -> Self::ExploredCacheRepo {
        self.clone()
    }
    fn image_queue(&self) -> Self::ImageQueueRepo {
        self.clone()
    }
    fn host_log(&self) -> Self::HostLogRepo {
        self.clone()
    }
    fn work_parent_packs(&self) -> Self::WorkParentPacksRepo {
        self.clone()
    }
    fn erogamescape(&self) -> Self::ErogamescapeRepo {
        self.clone()
    }
    fn work_download_path(&self) -> Self::WorkDownloadPathRepo {
        self.clone()
    }
    fn work_lnk(&self) -> Self::WorkLnkRepo {
        self.clone()
    }
    fn work_like(&self) -> Self::WorkLikeRepo {
        self.clone()
    }
    fn work_link_pending_exe(&self) -> Self::WorkLinkPendingExeRepo {
        self.clone()
    }
}

impl crate::repository::works::WorkRepository for TestRepositories {
    async fn set_hidden(
        &mut self,
        work_ids: Vec<crate::StrId<crate::works::Work>>,
        hidden: bool,
    ) -> anyhow::Result<Vec<crate::StrId<crate::works::Work>>> {
        self.work.lock().await.set_hidden(work_ids, hidden).await
    }
    async fn update_title(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        title: &str,
    ) -> anyhow::Result<()> {
        self.work.lock().await.update_title(work_id, title).await
    }
    async fn local_registration_snapshot(
        &mut self,
        keys: &[(String, Option<i32>)],
    ) -> anyhow::Result<crate::repository::works::LocalRegistrationSnapshot> {
        self.work
            .lock()
            .await
            .local_registration_snapshot(keys)
            .await
    }
    async fn insert_local_registrations(
        &mut self,
        rows: Vec<crate::repository::works::NewLocalRegistration>,
    ) -> anyhow::Result<()> {
        self.work
            .lock()
            .await
            .insert_local_registrations(rows)
            .await
    }
    async fn list_local_registrations(
        &mut self,
    ) -> anyhow::Result<Vec<crate::repository::works::LocalWorkRegistration>> {
        self.work.lock().await.list_local_registrations().await
    }
    async fn find_store_registrations(
        &mut self,
        dmm_ids: Vec<String>,
        dlsite_ids: Vec<String>,
    ) -> anyhow::Result<Vec<crate::repository::works::StoreRegistration>> {
        self.work
            .lock()
            .await
            .find_store_registrations(dmm_ids, dlsite_ids)
            .await
    }
    async fn insert_store_works(
        &mut self,
        rows: Vec<crate::repository::works::NewStoreWork>,
    ) -> anyhow::Result<()> {
        self.work.lock().await.insert_store_works(rows).await
    }
    async fn find_registration_candidates(
        &mut self,
        erogamescape_id: i32,
    ) -> anyhow::Result<Vec<crate::repository::works::WorkRegistrationCandidate>> {
        self.work
            .lock()
            .await
            .find_registration_candidates(erogamescape_id)
            .await
    }
    async fn upsert(
        &mut self,
        new_work: &crate::works::NewWork,
    ) -> anyhow::Result<crate::StrId<crate::works::Work>> {
        self.work.lock().await.upsert(new_work).await
    }
    async fn find_by_title(&mut self, title: &str) -> anyhow::Result<Option<crate::works::Work>> {
        self.work.lock().await.find_by_title(title).await
    }
    async fn list_unlinked_purchases(&mut self) -> anyhow::Result<Vec<crate::works::Work>> {
        self.work.lock().await.list_unlinked_purchases().await
    }
    async fn link_unmapped_purchases(
        &mut self,
        matches: Vec<(crate::works::Work, i32)>,
    ) -> anyhow::Result<usize> {
        self.work
            .lock()
            .await
            .link_unmapped_purchases(matches)
            .await
    }
    async fn list_entries(&mut self) -> anyhow::Result<Vec<crate::works::WorkListEntry>> {
        self.work.lock().await.list_entries().await
    }
    async fn list_all_details(&mut self) -> anyhow::Result<Vec<crate::works::WorkDetails>> {
        self.work.lock().await.list_all_details().await
    }
    async fn find_details_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Option<crate::works::WorkDetails>> {
        self.work
            .lock()
            .await
            .find_details_by_work_id(work_id)
            .await
    }
    async fn find_work_ids_by_erogamescape_ids(
        &mut self,
        erogamescape_ids: &[i32],
    ) -> anyhow::Result<Vec<(i32, crate::StrId<crate::works::Work>)>> {
        self.work
            .lock()
            .await
            .find_work_ids_by_erogamescape_ids(erogamescape_ids)
            .await
    }
    async fn upsert_erogamescape_map(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        erogamescape_id: i32,
    ) -> anyhow::Result<()> {
        self.work
            .lock()
            .await
            .upsert_erogamescape_map(work_id, erogamescape_id)
            .await
    }

    async fn delete(&mut self, id: crate::StrId<crate::works::Work>) -> anyhow::Result<()> {
        self.work.lock().await.delete(id).await
    }

    async fn list_catalog_thumbnail_sources(&mut self) -> anyhow::Result<Vec<(String, String)>> {
        self.work
            .lock()
            .await
            .list_catalog_thumbnail_sources()
            .await
    }
    async fn fill_missing_thumbnail_sizes(
        &mut self,
        sizes: Vec<(String, i32, i32)>,
    ) -> anyhow::Result<usize> {
        self.work
            .lock()
            .await
            .fill_missing_thumbnail_sizes(sizes)
            .await
    }
    async fn list_work_ids_missing_thumbnail_size(
        &mut self,
    ) -> anyhow::Result<Vec<crate::StrId<crate::works::Work>>> {
        self.work
            .lock()
            .await
            .list_work_ids_missing_thumbnail_size()
            .await
    }

    async fn upsert_work_thumbnail_size(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        width: i32,
        height: i32,
    ) -> anyhow::Result<()> {
        self.work
            .lock()
            .await
            .upsert_work_thumbnail_size(work_id, width, height)
            .await
    }
    async fn update_last_play_at_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        last_play_at: chrono::DateTime<chrono::Local>,
    ) -> anyhow::Result<()> {
        self.work
            .lock()
            .await
            .update_last_play_at_by_work_id(work_id, last_play_at)
            .await
    }
    async fn update_install_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        install_at: chrono::DateTime<chrono::Local>,
        original_path: String,
    ) -> anyhow::Result<()> {
        self.work
            .lock()
            .await
            .update_install_by_work_id(work_id, install_at, original_path)
            .await
    }
}

impl crate::repository::erogamescape::ErogamescapeRepository for TestRepositories {
    async fn upsert_information(
        &mut self,
        info: &crate::erogamescape::NewErogamescapeInformation,
    ) -> anyhow::Result<()> {
        self.erogamescape
            .lock()
            .await
            .upsert_information(info)
            .await
    }
    async fn upsert_information_batch(
        &mut self,
        infos: Vec<crate::erogamescape::NewErogamescapeInformation>,
    ) -> anyhow::Result<()> {
        self.erogamescape
            .lock()
            .await
            .upsert_information_batch(infos)
            .await
    }
    async fn find_missing_information_ids(&mut self) -> anyhow::Result<Vec<i32>> {
        self.erogamescape
            .lock()
            .await
            .find_missing_information_ids()
            .await
    }
}

impl crate::repository::works::DmmWorkRepository for TestRepositories {
    async fn list_unlinked_works(&mut self) -> anyhow::Result<Vec<crate::works::Work>> {
        self.dmm_work.lock().await.list_unlinked_works().await
    }
    async fn upsert(
        &mut self,
        new_work: &crate::works::NewDmmWork,
    ) -> anyhow::Result<crate::Id<crate::works::DmmWork>> {
        self.dmm_work.lock().await.upsert(new_work).await
    }
    async fn find_by_store_key(
        &mut self,
        store_id: &str,
        category: &str,
        subcategory: &str,
    ) -> anyhow::Result<Option<crate::works::DmmWork>> {
        self.dmm_work
            .lock()
            .await
            .find_by_store_key(store_id, category, subcategory)
            .await
    }
    async fn find_by_store_id(
        &mut self,
        store_id: &str,
    ) -> anyhow::Result<Option<crate::works::DmmWork>> {
        self.dmm_work.lock().await.find_by_store_id(store_id).await
    }
    async fn find_by_store_keys(
        &mut self,
        keys: &[(String, String, String)],
    ) -> anyhow::Result<Vec<crate::works::DmmWork>> {
        self.dmm_work.lock().await.find_by_store_keys(keys).await
    }
    async fn find_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Option<crate::works::DmmWork>> {
        self.dmm_work.lock().await.find_by_work_id(work_id).await
    }
}

impl crate::repository::works::DlsiteWorkRepository for TestRepositories {
    async fn list_unlinked_works(&mut self) -> anyhow::Result<Vec<crate::works::Work>> {
        self.dlsite_work.lock().await.list_unlinked_works().await
    }
    async fn upsert(
        &mut self,
        new_work: &crate::works::NewDlsiteWork,
    ) -> anyhow::Result<crate::Id<crate::works::DlsiteWork>> {
        self.dlsite_work.lock().await.upsert(new_work).await
    }
    async fn find_by_store_key(
        &mut self,
        store_id: &str,
        category: &str,
    ) -> anyhow::Result<Option<crate::works::DlsiteWork>> {
        self.dlsite_work
            .lock()
            .await
            .find_by_store_key(store_id, category)
            .await
    }
    async fn find_by_store_id(
        &mut self,
        store_id: &str,
    ) -> anyhow::Result<Option<crate::works::DlsiteWork>> {
        self.dlsite_work
            .lock()
            .await
            .find_by_store_id(store_id)
            .await
    }
}

impl crate::repository::all_game_cache::AllGameCacheRepository for TestRepositories {
    async fn get_by_ids(
        &mut self,
        ids: Vec<i32>,
    ) -> anyhow::Result<Vec<crate::all_game_cache::AllGameCacheOneWithThumbnailUrl>> {
        self.all_game_cache.lock().await.get_by_ids(ids).await
    }
    async fn list_invalid_thumbnail_ids(&mut self) -> anyhow::Result<Vec<i32>> {
        self.all_game_cache
            .lock()
            .await
            .list_invalid_thumbnail_ids()
            .await
    }
    async fn get_all(&mut self) -> anyhow::Result<crate::all_game_cache::AllGameCache> {
        self.all_game_cache.lock().await.get_all().await
    }
    async fn get_last_updated(&mut self) -> anyhow::Result<(i32, chrono::DateTime<chrono::Local>)> {
        self.all_game_cache.lock().await.get_last_updated().await
    }
    async fn delete_by_ids(&mut self, ids: Vec<i32>) -> anyhow::Result<()> {
        self.all_game_cache.lock().await.delete_by_ids(ids).await
    }
    async fn update(
        &mut self,
        cache: Vec<crate::all_game_cache::NewAllGameCacheOne>,
    ) -> anyhow::Result<()> {
        self.all_game_cache.lock().await.update(cache).await
    }
    async fn search_by_name(
        &mut self,
        name: &str,
    ) -> anyhow::Result<Vec<crate::all_game_cache::AllGameCacheOneWithThumbnailUrl>> {
        self.all_game_cache.lock().await.search_by_name(name).await
    }
}

impl crate::repository::app_settings::AppSettingsRepository for TestRepositories {
    async fn get_storage_settings(
        &mut self,
    ) -> anyhow::Result<crate::repository::app_settings::AppStorageSettings> {
        self.app_settings.lock().await.get_storage_settings().await
    }
    async fn set_storage_settings(
        &mut self,
        settings: &crate::repository::app_settings::AppStorageSettings,
    ) -> anyhow::Result<()> {
        self.app_settings
            .lock()
            .await
            .set_storage_settings(settings)
            .await
    }
}

impl crate::repository::explored_cache::ExploredCacheRepository for TestRepositories {
    async fn get_all(&mut self) -> anyhow::Result<crate::explored_cache::ExploredCache> {
        self.explored_cache.lock().await.get_all().await
    }
    async fn add(&mut self, adding: crate::explored_cache::ExploredCache) -> anyhow::Result<()> {
        self.explored_cache.lock().await.add(adding).await
    }
}

impl crate::repository::save_image_queue::ImageSaveQueueRepository for TestRepositories {
    async fn ensure_catalog_thumbnails(
        &mut self,
        images: Vec<(String, String)>,
    ) -> anyhow::Result<()> {
        self.image_queue
            .lock()
            .await
            .ensure_catalog_thumbnails(images)
            .await
    }
    async fn enqueue_batch(
        &mut self,
        jobs: Vec<crate::save_image_queue::NewImageSave>,
    ) -> anyhow::Result<()> {
        self.image_queue.lock().await.enqueue_batch(jobs).await
    }
    async fn enqueue(
        &mut self,
        image_url: &str,
        src_type: crate::save_image_queue::ImageSrcType,
        dst_path: &str,
        preprocess: crate::save_image_queue::ImagePreprocess,
    ) -> anyhow::Result<crate::Id<crate::save_image_queue::ImageSaveQueueRow>> {
        self.image_queue
            .lock()
            .await
            .enqueue(image_url, src_type, dst_path, preprocess)
            .await
    }
    async fn latest_thumbnail_url(&mut self, work_id: &str) -> anyhow::Result<Option<String>> {
        self.image_queue
            .lock()
            .await
            .latest_thumbnail_url(work_id)
            .await
    }
    async fn list(
        &mut self,
        unfinished: bool,
        limit: i64,
    ) -> anyhow::Result<Vec<crate::save_image_queue::ImageSaveQueueRow>> {
        self.image_queue.lock().await.list(unfinished, limit).await
    }
    async fn count(&mut self, unfinished: bool) -> anyhow::Result<i64> {
        self.image_queue.lock().await.count(unfinished).await
    }
    async fn mark_results(
        &mut self,
        rows: &[(crate::save_image_queue::ImageSaveQueueRow, Option<String>)],
    ) -> anyhow::Result<()> {
        // ワーカーのバッチ境界は完了時刻次第なので、モックでは個々の成否を検証する。
        for (item, error) in rows {
            match error {
                Some(message) => self.mark_failed(item.id.clone(), message).await?,
                None => self.mark_finished(item.id.clone()).await?,
            }
        }
        Ok(())
    }
    async fn mark_finished(
        &mut self,
        id: crate::Id<crate::save_image_queue::ImageSaveQueueRow>,
    ) -> anyhow::Result<()> {
        self.image_queue.lock().await.mark_finished(id).await
    }
    async fn mark_failed(
        &mut self,
        id: crate::Id<crate::save_image_queue::ImageSaveQueueRow>,
        error: &str,
    ) -> anyhow::Result<()> {
        self.image_queue.lock().await.mark_failed(id, error).await
    }
}

impl crate::repository::native_host_log::NativeHostLogRepository for TestRepositories {
    async fn insert_logs(
        &mut self,
        logs: Vec<crate::native_host_log::NewNativeHostLog>,
    ) -> anyhow::Result<()> {
        self.host_log.lock().await.insert_logs(logs).await
    }
    async fn insert_log(
        &mut self,
        level: crate::native_host_log::HostLogLevel,
        typ: crate::native_host_log::HostLogType,
        message: &str,
    ) -> anyhow::Result<()> {
        self.host_log
            .lock()
            .await
            .insert_log(level, typ, message)
            .await
    }
    async fn list_logs(
        &mut self,
        limit: i64,
        offset: i64,
        level: Option<crate::native_host_log::HostLogLevel>,
        typ: Option<crate::native_host_log::HostLogType>,
        preview_chars: Option<u32>,
    ) -> anyhow::Result<Vec<crate::native_host_log::NativeHostLogRow>> {
        self.host_log
            .lock()
            .await
            .list_logs(limit, offset, level, typ, preview_chars)
            .await
    }
    async fn find_message(&mut self, id: i32) -> anyhow::Result<Option<String>> {
        self.host_log.lock().await.find_message(id).await
    }
    async fn count_logs(
        &mut self,
        level: Option<crate::native_host_log::HostLogLevel>,
        typ: Option<crate::native_host_log::HostLogType>,
    ) -> anyhow::Result<i64> {
        self.host_log.lock().await.count_logs(level, typ).await
    }
}

impl crate::repository::work_parent_packs::WorkParentPacksRepository for TestRepositories {
    async fn add(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        parent_pack: crate::work_parent_pack::ParentPackKey,
    ) -> anyhow::Result<()> {
        self.work_parent_packs
            .lock()
            .await
            .add(work_id, parent_pack)
            .await
    }
    async fn exists(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        parent_pack: crate::work_parent_pack::ParentPackKey,
    ) -> anyhow::Result<bool> {
        self.work_parent_packs
            .lock()
            .await
            .exists(work_id, parent_pack)
            .await
    }
    async fn find_parent_key(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Option<crate::work_parent_pack::ParentPackKey>> {
        self.work_parent_packs
            .lock()
            .await
            .find_parent_key(work_id)
            .await
    }
}

impl crate::repository::work_download_path::WorkDownloadPathRepository for TestRepositories {
    async fn add(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        download_path: &str,
    ) -> anyhow::Result<()> {
        self.work_download_path
            .lock()
            .await
            .add(work_id, download_path)
            .await
    }
    async fn list_by_work(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Vec<crate::work_download_path::WorkDownloadPath>> {
        self.work_download_path
            .lock()
            .await
            .list_by_work(work_id)
            .await
    }
    async fn latest_by_work(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Option<crate::work_download_path::WorkDownloadPath>> {
        self.work_download_path
            .lock()
            .await
            .latest_by_work(work_id)
            .await
    }
}

impl crate::repository::work_lnk::WorkLnkRepository for TestRepositories {
    async fn find_by_id(
        &mut self,
        id: crate::Id<crate::repository::work_lnk::WorkLnk>,
    ) -> anyhow::Result<Option<crate::repository::work_lnk::WorkLnk>> {
        self.work_lnk.lock().await.find_by_id(id).await
    }
    async fn list_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Vec<crate::repository::work_lnk::WorkLnk>> {
        self.work_lnk.lock().await.list_by_work_id(work_id).await
    }
    async fn insert(
        &mut self,
        new_lnk: &crate::repository::work_lnk::NewWorkLnk,
    ) -> anyhow::Result<crate::Id<crate::repository::work_lnk::WorkLnk>> {
        self.work_lnk.lock().await.insert(new_lnk).await
    }
    async fn delete(
        &mut self,
        id: crate::Id<crate::repository::work_lnk::WorkLnk>,
    ) -> anyhow::Result<()> {
        self.work_lnk.lock().await.delete(id).await
    }
}

impl crate::repository::work_like::WorkLikeRepository for TestRepositories {
    async fn upsert(
        &mut self,
        like: &crate::works::NewWorkLike,
    ) -> anyhow::Result<crate::Id<crate::works::WorkLike>> {
        self.work_like.lock().await.upsert(like).await
    }
    async fn delete_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<()> {
        self.work_like.lock().await.delete_by_work_id(work_id).await
    }
    async fn get_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
    ) -> anyhow::Result<Option<crate::works::WorkLike>> {
        self.work_like.lock().await.get_by_work_id(work_id).await
    }
    async fn update_like_at_by_work_id(
        &mut self,
        work_id: crate::StrId<crate::works::Work>,
        like_at: Option<chrono::DateTime<chrono::Local>>,
    ) -> anyhow::Result<()> {
        self.work_like
            .lock()
            .await
            .update_like_at_by_work_id(work_id, like_at)
            .await
    }
}

impl crate::work_link_pending_exe::WorkLinkPendingExeRepository for TestRepositories {
    async fn list_all(
        &mut self,
    ) -> anyhow::Result<Vec<crate::work_link_pending_exe::WorkLinkPendingExe>> {
        self.work_link_pending_exe.lock().await.list_all().await
    }
    async fn complete_links(
        &mut self,
        links: Vec<crate::repository::work_lnk::NewWorkLnk>,
    ) -> anyhow::Result<()> {
        self.work_link_pending_exe
            .lock()
            .await
            .complete_links(links)
            .await
    }
}

// Test RepositoryManager

pub struct TestRepositoryManager {
    repos: TestRepositories,
}

impl TestRepositoryManager {
    pub fn new(repos: TestRepositories) -> Self {
        Self { repos }
    }
}

impl crate::repository::manager::RepositoryManager<TestRepositories> for TestRepositoryManager {
    fn run<'a, T>(
        &'a self,
        f: impl FnOnce(TestRepositories) -> futures::future::BoxFuture<'a, anyhow::Result<T>>
            + Send
            + 'a,
    ) -> futures::future::BoxFuture<'a, anyhow::Result<T>> {
        futures::FutureExt::boxed(async move { f(self.repos.clone()).await })
    }
    fn run_in_transaction<'a, T>(
        &'a self,
        f: impl FnOnce(TestRepositories) -> futures::future::BoxFuture<'a, anyhow::Result<T>>
            + Send
            + 'a,
    ) -> futures::future::BoxFuture<'a, anyhow::Result<T>> {
        futures::FutureExt::boxed(async move { f(self.repos.clone()).await })
    }
}
