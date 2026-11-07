use std::sync::Arc;

use crate::{
    domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver},
    domain::windows::WindowsExt,
    domain::{pubsub::PubSubService, repository::RepositoriesExt},
    infrastructure::{
        heuristic_duplicate_resolver::HeuristicDuplicateResolver,
        heuristic_metadata_extractor::HeuristicMetadataExtractor,
        image_queue_worker::handler::ImageQueuePubSubHandler,
        image_queue_worker::ImageQueueRunnerImpl,
        local_file_system::LocalFileSystem,
        native_messaging::NativeMessagingHostClientFactoryImpl,
        pubsubimpl::pubsub::{PubSub, PubSubExt},
        save_path_resolver::{DbSavePathResolver, StoragePathSettingsStore},
        sqliterepository::{
            driver::Db,
            sqliterepository::{SqliteRepositories, SqliteRepositoryManager},
        },
        windowsimpl::windows::Windows,
        work_linker::WorkLinkerImpl,
        work_registration::WorkRegistrationServiceImpl,
    },
    usecase::{
        all_game_cache::AllGameCacheUseCase, app_settings::AppSettingsUseCase,
        erogamescape::ErogamescapeUseCase, extension_manager::ExtensionManagerUseCase,
        file::FileUseCase, host_log::HostLogUseCase, image_queue::ImageQueueUseCase,
        process::ProcessUseCase, work::WorkUseCase,
        work_link_pending_exe::WorkLinkPendingExeUseCase, work_pipeline::WorkPipelineUseCase,
        work_thumbnail::WorkThumbnailUseCase,
    },
};
use domain::game_matcher::{GameMatcher, Matcher as GameMatcherImpl};
use domain::repository::all_game_cache::AllGameCacheRepository as _;
use domain::repository::manager::RepositoryManager as _;
use tauri::AppHandle;

pub struct Modules {
    extension_manager_use_case:
        ExtensionManagerUseCase<PubSub, NativeMessagingHostClientFactoryImpl>,
    file_use_case: FileUseCase,
    all_game_cache_use_case: AllGameCacheUseCase<SqliteRepositoryManager, SqliteRepositories>,
    process_use_case: ProcessUseCase<Windows>,
    host_log_use_case: HostLogUseCase<SqliteRepositoryManager, SqliteRepositories>,
    work_use_case: WorkUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        Windows,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >,
    work_pipeline_use_case: WorkPipelineUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        PubSub,
        LocalFileSystem,
        HeuristicMetadataExtractor,
        HeuristicDuplicateResolver,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >,
    image_queue_use_case: ImageQueueUseCase<SqliteRepositoryManager, SqliteRepositories>,
    erogamescape_use_case: ErogamescapeUseCase<SqliteRepositoryManager, SqliteRepositories>,
    work_link_pending_exe_use_case: WorkLinkPendingExeUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >,
    pubsub: PubSub,
    game_matcher: std::sync::Arc<dyn GameMatcher + Send + Sync>,
    image_queue_runner:
        std::sync::Arc<ImageQueueRunnerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>>,
    work_thumbnail_use_case: WorkThumbnailUseCase<SqliteRepositoryManager, SqliteRepositories>,
    save_path_resolver: Arc<dyn domain::service::save_path_resolver::SavePathResolver>,
    app_settings_use_case: AppSettingsUseCase<SqliteRepositoryManager, SqliteRepositories>,
    storage_path_settings: Arc<StoragePathSettingsStore>,
}
pub trait ModulesExt {
    type Repositories: RepositoriesExt;
    type Windows: WindowsExt;
    type PubSub: PubSubExt + PubSubService + Clone;

    fn extension_manager_use_case(
        &self,
    ) -> &ExtensionManagerUseCase<Self::PubSub, NativeMessagingHostClientFactoryImpl>;
    fn all_game_cache_use_case(
        &self,
    ) -> &AllGameCacheUseCase<SqliteRepositoryManager, SqliteRepositories>;
    fn file_use_case(&self) -> &FileUseCase;
    fn process_use_case(&self) -> &ProcessUseCase<Self::Windows>;
    fn host_log_use_case(&self) -> &HostLogUseCase<SqliteRepositoryManager, SqliteRepositories>;
    fn work_use_case(
        &self,
    ) -> &WorkUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        Windows,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >;
    fn work_pipeline_use_case(
        &self,
    ) -> &WorkPipelineUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        Self::PubSub,
        LocalFileSystem,
        HeuristicMetadataExtractor,
        HeuristicDuplicateResolver,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >;
    fn pubsub(&self) -> &Self::PubSub;
    fn game_matcher(&self) -> &std::sync::Arc<dyn GameMatcher + Send + Sync>;
    fn image_queue_runner(
        &self,
    ) -> &std::sync::Arc<ImageQueueRunnerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>>;
    fn image_queue_use_case(
        &self,
    ) -> &ImageQueueUseCase<SqliteRepositoryManager, SqliteRepositories>;
    fn erogamescape_use_case(
        &self,
    ) -> &ErogamescapeUseCase<SqliteRepositoryManager, SqliteRepositories>;
    fn work_link_pending_exe_use_case(
        &self,
    ) -> &WorkLinkPendingExeUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >;
    fn work_thumbnail_use_case(
        &self,
    ) -> &WorkThumbnailUseCase<SqliteRepositoryManager, SqliteRepositories>;
    fn save_path_resolver(&self)
        -> &Arc<dyn domain::service::save_path_resolver::SavePathResolver>;
    fn app_settings_use_case(
        &self,
    ) -> &AppSettingsUseCase<SqliteRepositoryManager, SqliteRepositories>;
    fn storage_path_settings(&self) -> &Arc<StoragePathSettingsStore>;
}

impl ModulesExt for Modules {
    type Repositories = SqliteRepositories;
    type Windows = Windows;
    type PubSub = PubSub;

    fn extension_manager_use_case(
        &self,
    ) -> &ExtensionManagerUseCase<Self::PubSub, NativeMessagingHostClientFactoryImpl> {
        &self.extension_manager_use_case
    }
    fn all_game_cache_use_case(
        &self,
    ) -> &AllGameCacheUseCase<SqliteRepositoryManager, SqliteRepositories> {
        &self.all_game_cache_use_case
    }
    fn file_use_case(&self) -> &FileUseCase {
        &self.file_use_case
    }
    fn process_use_case(&self) -> &ProcessUseCase<Self::Windows> {
        &self.process_use_case
    }
    fn host_log_use_case(&self) -> &HostLogUseCase<SqliteRepositoryManager, SqliteRepositories> {
        &self.host_log_use_case
    }
    fn work_use_case(
        &self,
    ) -> &WorkUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        Windows,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    > {
        &self.work_use_case
    }
    fn work_pipeline_use_case(
        &self,
    ) -> &WorkPipelineUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        Self::PubSub,
        LocalFileSystem,
        HeuristicMetadataExtractor,
        HeuristicDuplicateResolver,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    > {
        &self.work_pipeline_use_case
    }
    fn pubsub(&self) -> &Self::PubSub {
        &self.pubsub
    }
    fn game_matcher(&self) -> &std::sync::Arc<dyn GameMatcher + Send + Sync> {
        &self.game_matcher
    }
    fn image_queue_runner(
        &self,
    ) -> &std::sync::Arc<ImageQueueRunnerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>>
    {
        &self.image_queue_runner
    }
    fn image_queue_use_case(
        &self,
    ) -> &ImageQueueUseCase<SqliteRepositoryManager, SqliteRepositories> {
        &self.image_queue_use_case
    }
    fn erogamescape_use_case(
        &self,
    ) -> &ErogamescapeUseCase<SqliteRepositoryManager, SqliteRepositories> {
        &self.erogamescape_use_case
    }
    fn work_link_pending_exe_use_case(
        &self,
    ) -> &WorkLinkPendingExeUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    > {
        &self.work_link_pending_exe_use_case
    }
    fn work_thumbnail_use_case(
        &self,
    ) -> &WorkThumbnailUseCase<SqliteRepositoryManager, SqliteRepositories> {
        &self.work_thumbnail_use_case
    }
    fn save_path_resolver(
        &self,
    ) -> &Arc<dyn domain::service::save_path_resolver::SavePathResolver> {
        &self.save_path_resolver
    }
    fn app_settings_use_case(
        &self,
    ) -> &AppSettingsUseCase<SqliteRepositoryManager, SqliteRepositories> {
        &self.app_settings_use_case
    }
    fn storage_path_settings(&self) -> &Arc<StoragePathSettingsStore> {
        &self.storage_path_settings
    }
}

impl Modules {
    pub async fn new(db: Db, handle: &AppHandle) -> Self {
        let repo_manager = Arc::new(SqliteRepositoryManager::new(db.pool_arc()));
        let windows = Arc::new(Windows::new());
        let pubsub = PubSub::new(Arc::new(handle.clone()));
        let fixed_root = DirsSavePathResolver::default().root_dir();
        let app_settings_use_case = AppSettingsUseCase::new(repo_manager.clone());
        let initial_storage_settings = app_settings_use_case
            .get_storage_settings()
            .await
            .unwrap_or_default();
        let storage_path_settings = Arc::new(StoragePathSettingsStore::new(
            initial_storage_settings.clone().into(),
        ));
        let resolver: Arc<dyn domain::service::save_path_resolver::SavePathResolver> = Arc::new(
            DbSavePathResolver::new(fixed_root, storage_path_settings.clone()),
        );

        let extension_manager_use_case = ExtensionManagerUseCase::new(
            pubsub.clone(),
            Arc::new(NativeMessagingHostClientFactoryImpl),
        );

        let file_use_case: FileUseCase = FileUseCase::new(resolver.clone());

        let process_use_case: ProcessUseCase<Windows> = ProcessUseCase::new(windows.clone());

        let host_log_use_case: HostLogUseCase<SqliteRepositoryManager, SqliteRepositories> =
            HostLogUseCase::new(repo_manager.clone());
        let erogamescape_use_case: ErogamescapeUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
        > = ErogamescapeUseCase::new(repo_manager.clone());
        let work_registration_service: Arc<
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = Arc::new(WorkRegistrationServiceImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let work_use_case: WorkUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
            Windows,
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = WorkUseCase::new(
            repo_manager.clone(),
            windows.clone(),
            work_registration_service.clone(),
        );
        let work_link_pending_exe_use_case: WorkLinkPendingExeUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
            WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = WorkLinkPendingExeUseCase::new(
            repo_manager.clone(),
            std::sync::Arc::new(WorkLinkerImpl::new(
                repo_manager.clone(),
                resolver.clone(),
                windows.clone(),
            )),
        );
        let image_queue_use_case: ImageQueueUseCase<SqliteRepositoryManager, SqliteRepositories> =
            ImageQueueUseCase::new(repo_manager.clone());

        // GameMatcher 構築
        let initial_cache = repo_manager
            .run(|repos| Box::pin(async move { repos.all_game_cache().get_all().await }))
            .await
            .unwrap_or_else(|_| vec![]);
        let game_matcher = std::sync::Arc::new(GameMatcherImpl::with_default_config(initial_cache));
        // AllGameCacheUseCase を生成（matcher を注入）
        let all_game_cache_use_case: AllGameCacheUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
        > = AllGameCacheUseCase::with_matcher(repo_manager.clone(), game_matcher.clone());

        // WorkPipelineUseCase 構築
        let fs = std::sync::Arc::new(LocalFileSystem::default());
        let extractor = std::sync::Arc::new(HeuristicMetadataExtractor::new(game_matcher.clone()));
        let dedup = std::sync::Arc::new(HeuristicDuplicateResolver);
        let work_pipeline_use_case: WorkPipelineUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
            PubSub,
            LocalFileSystem,
            HeuristicMetadataExtractor,
            HeuristicDuplicateResolver,
            WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = WorkPipelineUseCase::new(
            repo_manager.clone(),
            pubsub.clone(),
            fs,
            extractor,
            dedup,
            resolver.clone(),
            std::sync::Arc::new(WorkLinkerImpl::new(
                repo_manager.clone(),
                resolver.clone(),
                windows.clone(),
            )),
            work_registration_service.clone(),
        );

        // ImageQueue のイベントハンドラ: Tauri 側は PubSub を利用
        let pubsub_handler = std::sync::Arc::new(ImageQueuePubSubHandler::new(
            repo_manager.clone(),
            pubsub.clone(),
        ));

        let image_queue_runner: std::sync::Arc<
            ImageQueueRunnerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = std::sync::Arc::new(ImageQueueRunnerImpl::new_with_event_handler(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
            pubsub_handler,
        ));

        let work_thumbnail_use_case: WorkThumbnailUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
        > = WorkThumbnailUseCase::new(repo_manager.clone(), resolver.clone());

        Self {
            extension_manager_use_case,
            all_game_cache_use_case,
            file_use_case,
            process_use_case,
            host_log_use_case,
            erogamescape_use_case,
            work_use_case,
            work_link_pending_exe_use_case,
            work_pipeline_use_case,
            pubsub,
            game_matcher,
            image_queue_runner,
            image_queue_use_case,
            work_thumbnail_use_case,
            save_path_resolver: resolver,
            app_settings_use_case,
            storage_path_settings,
        }
    }
}
