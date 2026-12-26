mod models;

use chrono::Utc;
use serde_json;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;
use tokio::io::{self as tokio_io, AsyncReadExt, AsyncWriteExt};

use domain::native_host_log::{HostLogLevel, HostLogType, NewNativeHostLog};
use domain::repository::{
    manager::RepositoryManager, native_host_log::NativeHostLogRepository, RepositoriesExt,
};
use domain::service::app_signal_router::{
    AppSignal, AppSignalEvent, AppSignalRouter, AppSignalSource,
};
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};
use infrastructure::{
    app_signal_router::interprocess::client::InterprocessAppSignalRouter,
    image_queue_worker::ImageQueueWorker,
    local_file_system::LocalFileSystem,
    save_path_resolver::{DbSavePathResolver, StoragePathSettingsStore},
    sqliterepository::{
        driver::Db as RepoDb, sqliterepository::SqliteRepositories,
        sqliterepository::SqliteRepositoryManager,
    },
    windowsimpl::windows::Windows,
    work_linker::WorkLinkerImpl,
    work_registration::WorkRegistrationServiceImpl,
};
use models::{
    common::{
        HealthCheckRequestTs, HealthCheckResultTs, NativeMessageCase, NativeMessageTs,
        NativeResponseCase, NativeResponseTs,
    },
    downloads::DownloadsCompletedRequestTs,
    sync::{DlsiteSyncGamesRequestTs, DmmSyncGamesRequestTs, SyncBatchResultTs},
};
use usecase::app_settings::AppSettingsUseCase;
use usecase::native_host_sync::downloads::DownloadsUseCase;
use usecase::native_host_sync::{
    DlsiteSyncGameParam, DmmSyncGameParam, EgsInfo, NativeHostSyncUseCase,
};
use usecase::work_thumbnail::WorkThumbnailUseCase;

struct AppCtx {
    manager: Arc<SqliteRepositoryManager>,
    app_settings_use_case: AppSettingsUseCase<SqliteRepositoryManager, SqliteRepositories>,
    sync_usecase: NativeHostSyncUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    >,
    resolver: Arc<dyn SavePathResolver>,
    storage_path_settings: Arc<StoragePathSettingsStore>,
    fs: Arc<LocalFileSystem>,
    work_linker: Arc<WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>>,
    app_signal_router: Arc<InterprocessAppSignalRouter>,
}

type HostResult<T> = Result<T, HostError>;

#[derive(Debug, Error)]
enum HostError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::str::Utf8Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Message too large: {0} bytes (limit 1048576)")]
    TooLarge(usize),
}

fn anyhow_chain_to_string(err: &anyhow::Error) -> String {
    err.chain()
        .map(|e| e.to_string())
        .collect::<Vec<_>>()
        .join(": ")
}

async fn log_app_signal_dispatch_failure(
    ctx: &AppCtx,
    action: impl Into<String>,
    err: anyhow::Error,
) {
    let action = action.into();
    let log_message = format!("{action}: {}", anyhow_chain_to_string(&err));
    log::warn!("app signal dispatch failed: {log_message}");

    let _ = ctx
        .manager
        .run(|repos| {
            let log_message = log_message.clone();
            Box::pin(async move {
                repos
                    .host_log()
                    .insert_log(
                        HostLogLevel::Warn,
                        HostLogType::AppSignalDispatchFailed,
                        log_message.as_str(),
                    )
                    .await?;
                Ok::<(), anyhow::Error>(())
            })
        })
        .await;
}

async fn read_framed() -> HostResult<Option<Vec<u8>>> {
    let mut stdin = tokio_io::stdin();

    let mut length_bytes = [0u8; 4];
    if let Err(e) = stdin.read_exact(&mut length_bytes).await {
        if e.kind() == ErrorKind::UnexpectedEof {
            return Ok(None);
        }
        return Err(HostError::Io(e));
    }

    let length = u32::from_le_bytes(length_bytes) as usize;
    if length > 1024 * 1024 {
        return Err(HostError::TooLarge(length));
    }

    let mut message_bytes = vec![0u8; length];
    stdin.read_exact(&mut message_bytes).await?;
    Ok(Some(message_bytes))
}

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(env_logger::Target::Stderr)
        .init();

    let fixed_root = DirsSavePathResolver::default().root_dir();
    let mut context = None;
    log::info!("Native Messaging Host started");

    loop {
        match handle_message(&mut context, &fixed_root).await {
            Ok(true) => continue,
            Ok(false) => break,
            Err(e) => {
                log::error!("Error handling message: {}", e);
                break;
            }
        }
    }

    log::info!("Native Messaging Host stopped");
}

async fn create_context(fixed_root: String) -> AppCtx {
    // ensure sidecar (extract-icon.exe) is present next to host executable
    let _ = ensure_extract_icon_sidecar();
    let db_path = DirsSavePathResolver::default().db_file_path();
    let repo_db = RepoDb::from_path(&db_path).await;
    let repo_manager = Arc::new(SqliteRepositoryManager::new(repo_db.pool_arc()));
    let windows = Arc::new(Windows::new());
    let app_settings_use_case = AppSettingsUseCase::new(repo_manager.clone());
    let initial_storage_settings = app_settings_use_case
        .get_storage_settings()
        .await
        .unwrap_or_default();
    let storage_path_settings = Arc::new(StoragePathSettingsStore::new(
        initial_storage_settings.into(),
    ));
    let resolver: Arc<dyn SavePathResolver> = Arc::new(DbSavePathResolver::new(
        fixed_root,
        storage_path_settings.clone(),
    ));
    let work_registration_service: Arc<
        WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    > = Arc::new(WorkRegistrationServiceImpl::new(
        repo_manager.clone(),
        resolver.clone(),
        windows.clone(),
    ));
    let sync_usecase = NativeHostSyncUseCase::new(repo_manager.clone(), work_registration_service);
    let fs = Arc::new(LocalFileSystem::default());
    let work_linker = Arc::new(WorkLinkerImpl::new(
        repo_manager.clone(),
        resolver.clone(),
        windows.clone(),
    ));
    AppCtx {
        manager: repo_manager,
        app_settings_use_case,
        sync_usecase,
        resolver,
        storage_path_settings,
        fs,
        work_linker,
        app_signal_router: Arc::new(InterprocessAppSignalRouter::new()),
    }
}

async fn handle_message(context: &mut Option<AppCtx>, fixed_root: &str) -> HostResult<bool> {
    let message_bytes = match read_framed().await {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Ok(false),
        Err(HostError::TooLarge(length)) => {
            let error_msg = HostError::TooLarge(length).to_string();
            send_error_response("", error_msg).await?;
            return Ok(true);
        }
        Err(e) => return Err(e),
    };

    let message = match parse_message(&message_bytes) {
        Ok(v) => v,
        Err(err) => {
            let mut request_id = String::new();
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&message_bytes) {
                if let Some(id) = v.get("request_id").and_then(|x| x.as_str()) {
                    request_id = id.to_string();
                }
            }

            send_error_response(&request_id, err.to_string()).await?;
            return Ok(true);
        }
    };

    // The control channel uses its own lightweight state and never emits sync notifications.
    if let NativeMessageCase::ExchangeActivity(request) = message.message {
        use usecase::integration_activity::{InstallJob, StoreSync};
        let jobs = request
            .jobs
            .into_iter()
            .map(|j| InstallJob {
                id: j.id,
                client_id: request.client_id.clone(),
                store: j.store,
                store_id: j.store_id,
                phase: j.phase,
                hold_reason: j.hold_reason,
                completed: j.completed,
                expected: j.expected,
                received_bytes: j.received_bytes,
                total_bytes: j.total_bytes,
                error: j.error,
                updated_at: 0,
            })
            .collect();
        let syncs = request
            .syncs
            .into_iter()
            .map(|s| StoreSync {
                store: s.store,
                at: s.at,
                count: s.count,
                error: s.error,
            })
            .collect();
        let response = match usecase::integration_activity::exchange(
            std::path::Path::new(fixed_root),
            request.client_id,
            request.version,
            jobs,
            syncs,
            request.acknowledgements,
        ) {
            Ok(retries) => ok(
                &message.request_id,
                NativeResponseCase::ExchangeActivityResult(
                    models::activity::ExchangeActivityResultTs {
                        retries: retries
                            .into_iter()
                            .map(|r| models::activity::ActivityRetryTs {
                                id: r.id,
                                job_id: r.job_id,
                                store_id: r.store_id,
                            })
                            .collect(),
                    },
                ),
            ),
            Err(error) => err(&message.request_id, anyhow_chain_to_string(&error)),
        };
        send_response_json(&response).await?;
        return Ok(true);
    }

    // Diagnostics must not notify the app or run normal sync side effects.
    if let NativeMessageCase::RecordDiagnostics(request) = message.message {
        let events = request
            .events
            .into_iter()
            .map(
                |event| usecase::integration_diagnostics::IntegrationDiagnosticEvent {
                    timestamp: event.timestamp,
                    store: event.store,
                    stage: event.stage,
                    trigger: event.trigger,
                    page_kind: event.page_kind,
                    count: event.count,
                    detail: event.detail,
                },
            )
            .collect::<Vec<_>>();
        let response = match usecase::integration_diagnostics::record_diagnostics(
            std::path::Path::new(fixed_root),
            &events,
        ) {
            Ok(()) => ok(
                &message.request_id,
                NativeResponseCase::RecordDiagnosticsResult(
                    models::diagnostics::RecordDiagnosticsResultTs {
                        recorded: events.len() as u32,
                    },
                ),
            ),
            Err(error) => err(&message.request_id, anyhow_chain_to_string(&error)),
        };
        send_response_json(&response).await?;
        return Ok(true);
    }

    // 定期的な接続確認と診断イベントだけのポートでは、SQLite も抽出プログラムも使わない。
    // 通常メッセージは受信時点の設定を使う。接続が長時間待機しても保存先が古くならない。
    let ctx = match context {
        Some(ctx) => {
            if let Err(err) = reload_storage_settings(ctx).await {
                log::warn!("failed to reload storage settings: {err}");
            }
            ctx
        }
        None => context.insert(create_context(fixed_root.to_owned()).await),
    };

    if let Err(err) = notify_app_signal(&ctx, &message.message).await {
        log_app_signal_dispatch_failure(&ctx, "notify_app_signal", err).await;
    }

    let _ = ctx
        .manager
        .run(|repos| {
            let log_message = format!(
                "id: {}, request: {:?}",
                &message.request_id, &message.message
            );
            Box::pin(async move {
                repos
                    .host_log()
                    .insert_log(
                        HostLogLevel::Info,
                        HostLogType::ReceiveRequest,
                        log_message.as_str(),
                    )
                    .await?;
                Ok::<(), anyhow::Error>(())
            })
        })
        .await;

    let response = match message.message {
        NativeMessageCase::SyncDmmGames(req) => {
            handle_sync_dmm_games(ctx, req, &message.request_id).await
        }
        NativeMessageCase::SyncDlsiteGames(req) => {
            handle_sync_dlsite_games(ctx, req, &message.request_id).await
        }
        NativeMessageCase::DownloadsCompleted(req) => {
            handle_downloads_completed(ctx, &req, &message.request_id).await
        }
        NativeMessageCase::GetStatus(_) => NativeResponseTs {
            success: false,
            error: "GetStatus is not supported".to_string(),
            request_id: message.request_id.clone(),
            response: None,
        },
        NativeMessageCase::SetConfig(_) => NativeResponseTs {
            success: false,
            error: "SetConfig is not supported".to_string(),
            request_id: message.request_id.clone(),
            response: None,
        },
        NativeMessageCase::HealthCheck(_) => {
            handle_health_check(&HealthCheckRequestTs {}, &message.request_id)
        }
        NativeMessageCase::RecordDiagnostics(_) => unreachable!("handled before sync dispatch"),
        NativeMessageCase::ExchangeActivity(_) => unreachable!("handled before sync dispatch"),
    };

    send_response_json(&response).await?;

    // 本文は受信ログに一度だけ残し、応答と完了を同時に記録する。
    let logs = vec![
        NewNativeHostLog {
            level: HostLogLevel::Info,
            r#type: HostLogType::Response,
            message: format!("id: {}, response: {:?}", message.request_id, response),
            created_at: Utc::now(),
        },
        NewNativeHostLog {
            level: HostLogLevel::Info,
            r#type: HostLogType::EndProcessImageQueue,
            message: format!("end process image queue. id: {}", message.request_id),
            created_at: Utc::now(),
        },
    ];
    let _ = ctx
        .manager
        .run(move |repos| Box::pin(async move { repos.host_log().insert_logs(logs).await }))
        .await;
    Ok(true)
}

async fn reload_storage_settings(ctx: &AppCtx) -> anyhow::Result<()> {
    let settings = ctx.app_settings_use_case.get_storage_settings().await?;
    ctx.storage_path_settings.set(settings.into());
    Ok(())
}
async fn handle_downloads_completed(
    ctx: &AppCtx,
    request: &DownloadsCompletedRequestTs,
    request_id: &str,
) -> NativeResponseTs {
    let usecase: DownloadsUseCase<
        SqliteRepositoryManager,
        SqliteRepositories,
        LocalFileSystem,
        WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
    > = DownloadsUseCase::new(
        ctx.manager.clone(),
        ctx.resolver.clone(),
        ctx.fs.clone(),
        ctx.work_linker.clone(),
    );

    // helper: resolve work_id from intent (DMM / DLsite)
    let work_id = match &request.intent {
        models::downloads::DownloadIntentTs::Dmm { game_store_id, .. } => {
            match usecase.resolve_dmm_work_id(game_store_id).await {
                Ok(v) => v,
                Err(e) => {
                    let msg = e.to_string();
                    if let Err(dispatch_err) =
                        dispatch_show_error_message(&ctx.app_signal_router, msg.clone()).await
                    {
                        log_app_signal_dispatch_failure(
                            &ctx,
                            format!("dispatch_show_error_message request_id={}", request_id),
                            dispatch_err,
                        )
                        .await;
                    }
                    return err(request_id, msg);
                }
            }
        }
        models::downloads::DownloadIntentTs::Dlsite { game_store_id, .. } => {
            match usecase.resolve_dlsite_work_id(game_store_id).await {
                Ok(v) => v,
                Err(e) => {
                    let msg = e.to_string();
                    if let Err(dispatch_err) =
                        dispatch_show_error_message(&ctx.app_signal_router, msg.clone()).await
                    {
                        log_app_signal_dispatch_failure(
                            &ctx,
                            format!("dispatch_show_error_message request_id={}", request_id),
                            dispatch_err,
                        )
                        .await;
                    }
                    return err(request_id, msg);
                }
            }
        }
    };

    let paths = request
        .items
        .iter()
        .map(|item| item.filename.clone())
        .collect::<Vec<_>>();
    if let Err(error) = usecase
        .handle_completed(request_id, &paths, work_id.clone())
        .await
    {
        let message = format!("{error:#}");
        if let Err(error) =
            dispatch_show_error_message(&ctx.app_signal_router, message.clone()).await
        {
            log_app_signal_dispatch_failure(ctx, "download error notification", error).await;
        }
        return err(request_id, message);
    }
    if let Err(error) = dispatch_refetch_work(&ctx.app_signal_router, work_id.value).await {
        log_app_signal_dispatch_failure(ctx, "download completion notification", error).await;
    }
    ok(
        request_id,
        NativeResponseCase::HealthCheckResult(HealthCheckResultTs {
            message: "OK".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        }),
    )
}

async fn notify_app_signal(ctx: &AppCtx, message: &NativeMessageCase) -> anyhow::Result<()> {
    let message = match message {
        NativeMessageCase::SyncDmmGames(req) => Some(format!(
            "DMM GAMES との連携リクエストを受信しました（対象 {} 件）。処理が完了すると画面が自動で更新されます。",
            req.games.len()
        )),
        NativeMessageCase::SyncDlsiteGames(req) => Some(format!(
            "DLsite との連携リクエストを受信しました（対象 {} 件）。処理が完了すると画面が自動で更新されます。",
            req.games.len()
        )),
        _ => None,
    };

    if let Some(message) = message {
        dispatch_show_message(&ctx.app_signal_router, message).await?;
    }

    Ok(())
}

async fn dispatch_show_message(
    router: &Arc<InterprocessAppSignalRouter>,
    message: String,
) -> anyhow::Result<()> {
    let signal = AppSignal {
        source: AppSignalSource::NativeMessagingHost,
        event: AppSignalEvent::ShowMessage { message },
        issued_at: Utc::now(),
    };
    router.dispatch(signal).await
}

async fn dispatch_show_error_message(
    router: &Arc<InterprocessAppSignalRouter>,
    message: String,
) -> anyhow::Result<()> {
    let signal = AppSignal {
        source: AppSignalSource::NativeMessagingHost,
        event: AppSignalEvent::ShowErrorMessage { message },
        issued_at: Utc::now(),
    };
    router.dispatch(signal).await
}

async fn dispatch_refetch_work(
    router: &Arc<InterprocessAppSignalRouter>,
    work_id: String,
) -> anyhow::Result<()> {
    let signal = AppSignal {
        source: AppSignalSource::NativeMessagingHost,
        event: AppSignalEvent::RefetchWork { work_id },
        issued_at: Utc::now(),
    };
    router.dispatch(signal).await
}

async fn dispatch_refetch_works(router: &Arc<InterprocessAppSignalRouter>) -> anyhow::Result<()> {
    let signal = AppSignal {
        source: AppSignalSource::NativeMessagingHost,
        event: AppSignalEvent::RefetchWorks,
        issued_at: Utc::now(),
    };
    router.dispatch(signal).await
}

async fn finalize_sync_and_notify(ctx: &AppCtx) -> anyhow::Result<()> {
    // Native Messaging Host 側では HostLog を使用
    let handler = std::sync::Arc::new(
        infrastructure::image_queue_worker::handler::ImageQueueHostLogHandler::new(
            ctx.manager.clone(),
        ),
    );
    let worker = ImageQueueWorker::new_with_event_handler(
        ctx.manager.clone(),
        ctx.resolver.clone(),
        Arc::new(Windows::new()),
        handler,
    );
    worker.drain_until_empty().await?;

    // drain 完了後に thumbnail_size を backfill
    let work_thumbnail_use_case =
        WorkThumbnailUseCase::new(ctx.manager.clone(), ctx.resolver.clone());
    work_thumbnail_use_case.backfill_thumbnail_sizes().await?;

    if let Err(err) = dispatch_refetch_works(&ctx.app_signal_router).await {
        log_app_signal_dispatch_failure(ctx, "dispatch_refetch_works", err).await;
    }
    Ok(())
}

async fn handle_sync_dmm_games(
    ctx: &AppCtx,
    request: DmmSyncGamesRequestTs,
    request_id: &str,
) -> NativeResponseTs {
    let (input_ids, params) = to_dmm_params(request);
    if input_ids.is_empty() {
        return ok(
            request_id,
            NativeResponseCase::SyncGamesResult(SyncBatchResultTs {
                success_count: 0,
                new_count: 0,
                error_count: 0,
                errors: vec![],
                synced_games: vec![],
            }),
        );
    }
    match ctx.sync_usecase.sync_dmm_games(params).await {
        Ok(summary) => {
            let result = SyncBatchResultTs {
                success_count: summary.success_count,
                new_count: summary.new_count,
                error_count: 0,
                errors: vec![],
                synced_games: input_ids,
            };
            if let Err(err) = finalize_sync_and_notify(ctx).await {
                let err_msg = anyhow_chain_to_string(&err);
                log::error!("failed to finalize sync dmm games: {}", err_msg);
                if let Err(dispatch_err) =
                    dispatch_show_error_message(&ctx.app_signal_router, err_msg.clone()).await
                {
                    log_app_signal_dispatch_failure(
                        &ctx,
                        format!("dispatch_show_error_message request_id={}", request_id),
                        dispatch_err,
                    )
                    .await;
                }
                return fail_with_body(
                    request_id,
                    err_msg,
                    NativeResponseCase::SyncGamesResult(result),
                );
            }
            ok(request_id, NativeResponseCase::SyncGamesResult(result))
        }
        Err(e) => {
            let err_msg = anyhow_chain_to_string(&e);
            let result = SyncBatchResultTs {
                success_count: 0,
                new_count: 0,
                error_count: input_ids.len() as u32,
                errors: vec![err_msg.clone()],
                synced_games: input_ids,
            };
            if let Err(dispatch_err) =
                dispatch_show_error_message(&ctx.app_signal_router, err_msg.clone()).await
            {
                log_app_signal_dispatch_failure(
                    &ctx,
                    format!("dispatch_show_error_message request_id={}", request_id),
                    dispatch_err,
                )
                .await;
            }
            fail_with_body(
                request_id,
                err_msg,
                NativeResponseCase::SyncGamesResult(result),
            )
        }
    }
}

async fn handle_sync_dlsite_games(
    ctx: &AppCtx,
    request: DlsiteSyncGamesRequestTs,
    request_id: &str,
) -> NativeResponseTs {
    let (input_ids, params) = to_dlsite_params(request);
    if input_ids.is_empty() {
        return ok(
            request_id,
            NativeResponseCase::SyncGamesResult(SyncBatchResultTs {
                success_count: 0,
                new_count: 0,
                error_count: 0,
                errors: vec![],
                synced_games: vec![],
            }),
        );
    }
    match ctx.sync_usecase.sync_dlsite_games(params).await {
        Ok(summary) => {
            let result = SyncBatchResultTs {
                success_count: summary.success_count,
                new_count: summary.new_count,
                error_count: 0,
                errors: vec![],
                synced_games: input_ids,
            };
            if let Err(err) = finalize_sync_and_notify(ctx).await {
                let err_msg = anyhow_chain_to_string(&err);
                log::error!("failed to finalize sync dlsite games: {}", err_msg);
                if let Err(dispatch_err) =
                    dispatch_show_error_message(&ctx.app_signal_router, err_msg.clone()).await
                {
                    log_app_signal_dispatch_failure(
                        &ctx,
                        format!("dispatch_show_error_message request_id={}", request_id),
                        dispatch_err,
                    )
                    .await;
                }
                return fail_with_body(
                    request_id,
                    err_msg,
                    NativeResponseCase::SyncGamesResult(result),
                );
            }
            ok(request_id, NativeResponseCase::SyncGamesResult(result))
        }
        Err(e) => {
            let err_msg = anyhow_chain_to_string(&e);
            let result = SyncBatchResultTs {
                success_count: 0,
                new_count: 0,
                error_count: input_ids.len() as u32,
                errors: vec![err_msg.clone()],
                synced_games: input_ids,
            };
            if let Err(dispatch_err) =
                dispatch_show_error_message(&ctx.app_signal_router, err_msg.clone()).await
            {
                log_app_signal_dispatch_failure(
                    &ctx,
                    format!("dispatch_show_error_message request_id={}", request_id),
                    dispatch_err,
                )
                .await;
            }
            fail_with_body(
                request_id,
                err_msg,
                NativeResponseCase::SyncGamesResult(result),
            )
        }
    }
}

fn handle_health_check(_request: &HealthCheckRequestTs, request_id: &str) -> NativeResponseTs {
    let result = HealthCheckResultTs {
        message: "OK".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    };
    ok(request_id, NativeResponseCase::HealthCheckResult(result))
}

fn parse_message(message_bytes: &[u8]) -> HostResult<NativeMessageTs> {
    let message: NativeMessageTs = serde_json::from_slice(message_bytes)?;
    Ok(message)
}

async fn send_response_json(response: &NativeResponseTs) -> HostResult<()> {
    let mut stdout = tokio_io::stdout();

    let mut frame = vec![0; 4];
    serde_json::to_writer(&mut frame, response)?;
    let length = (frame.len() - 4) as u32;
    frame[..4].copy_from_slice(&length.to_le_bytes());
    stdout.write_all(&frame).await?;
    stdout.flush().await?;
    Ok(())
}

async fn send_error_response(request_id: &str, message: String) -> HostResult<()> {
    let response = err(request_id, message);
    send_response_json(&response).await
}

fn ok<R: Into<NativeResponseCase>>(request_id: &str, body: R) -> NativeResponseTs {
    NativeResponseTs {
        success: true,
        error: String::new(),
        request_id: request_id.to_string(),
        response: Some(body.into()),
    }
}

fn err(request_id: &str, msg: impl Into<String>) -> NativeResponseTs {
    NativeResponseTs {
        success: false,
        error: msg.into(),
        request_id: request_id.to_string(),
        response: None,
    }
}

fn ensure_extract_icon_sidecar() -> anyhow::Result<PathBuf> {
    // resolve destination: same directory as current executable
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .ok_or_else(|| anyhow::anyhow!("failed to resolve current exe directory"))?;
    let dst = exe_dir.join("extract-icon.exe");
    if dst.exists() {
        return Ok(dst);
    }
    // embedded bytes from repository's prebuilt binary
    const BYTES: &[u8] = include_bytes!("../../bin/extract-icon-x86_64-pc-windows-msvc.exe");
    fs::write(&dst, BYTES)?;
    Ok(dst)
}

fn fail_with_body(
    request_id: &str,
    msg: impl Into<String>,
    body: NativeResponseCase,
) -> NativeResponseTs {
    NativeResponseTs {
        success: false,
        error: msg.into(),
        request_id: request_id.to_string(),
        response: Some(body),
    }
}

fn map_egs_ts(src: models::sync::EgsInfoTs) -> EgsInfo {
    EgsInfo {
        erogamescape_id: src.erogamescape_id,
        gamename: src.gamename,
        gamename_ruby: src.gamename_ruby,
        brandname: src.brandname,
        brandname_ruby: src.brandname_ruby,
        sellday: src.sellday,
        is_nukige: src.is_nukige,
    }
}

fn to_dmm_params(request: DmmSyncGamesRequestTs) -> (Vec<String>, Vec<DmmSyncGameParam>) {
    let input_ids: Vec<String> = request.games.iter().map(|g| g.id.clone()).collect();
    let params: Vec<DmmSyncGameParam> = request
        .games
        .into_iter()
        .map(|g| DmmSyncGameParam {
            store_id: g.id,
            category: g.category,
            subcategory: g.subcategory,
            gamename: g.title,
            image_url: g.image_url,
            egs: g.egs_info.map(map_egs_ts),
            parent_pack: g
                .parent_pack
                .map(|parent| usecase::native_host_sync::DmmPackKey {
                    store_id: parent.store_id,
                    category: parent.category,
                    subcategory: parent.subcategory,
                }),
        })
        .collect();
    (input_ids, params)
}

fn to_dlsite_params(request: DlsiteSyncGamesRequestTs) -> (Vec<String>, Vec<DlsiteSyncGameParam>) {
    let input_ids: Vec<String> = request.games.iter().map(|g| g.id.clone()).collect();
    let params: Vec<DlsiteSyncGameParam> = request
        .games
        .into_iter()
        .map(|g| DlsiteSyncGameParam {
            store_id: g.id,
            category: g.category,
            gamename: g.title,
            image_url: g.image_url,
            egs: g.egs_info.map(map_egs_ts),
        })
        .collect();
    (input_ids, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::repository::manager::RepositoryManager;
    use domain::repository::works::{DmmWorkRepository, WorkRepository};
    use domain::repository::RepositoriesExt;
    use domain::works::{NewDmmWork, NewWork, WorkDetails};
    use rand::Rng;
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Arc as StdArc;

    async fn setup_db() -> RepoDb {
        let rng = rand::rng();
        let suffix: String = rng
            .sample_iter(rand::distr::Alphanumeric)
            .take(16)
            .map(char::from)
            .collect();
        let tmp = std::env::temp_dir().join(format!("launcherg-int-{}.db3", suffix));
        let tmp_str = tmp.to_string_lossy().to_string().replace("\\", "/");
        RepoDb::from_path(&tmp_str).await
    }

    async fn build_test_ctx(
        repo_manager: StdArc<SqliteRepositoryManager>,
        resolver: Arc<dyn SavePathResolver>,
        _windows: Arc<Windows>,
        _work_registration_service: Arc<
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        >,
        sync_usecase: NativeHostSyncUseCase<
            SqliteRepositoryManager,
            SqliteRepositories,
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        >,
        fs: Arc<LocalFileSystem>,
        work_linker: Arc<WorkLinkerImpl<SqliteRepositoryManager, SqliteRepositories, Windows>>,
    ) -> AppCtx {
        let app_settings_use_case = AppSettingsUseCase::new(repo_manager.clone());
        let storage_path_settings = Arc::new(StoragePathSettingsStore::new(
            app_settings_use_case
                .get_storage_settings()
                .await
                .unwrap_or_default()
                .into(),
        ));
        AppCtx {
            manager: repo_manager,
            app_settings_use_case,
            sync_usecase,
            resolver,
            storage_path_settings,
            fs,
            work_linker,
            app_signal_router: Arc::new(InterprocessAppSignalRouter::new()),
        }
    }

    #[tokio::test]
    #[ignore = "task bench:native-messaging-host で明示的に実行する"]
    async fn 統合_dmm_1000件_20秒以内_半数egs_10件parent() {
        for catalog_size in [0, 40000] {
            bench_sync_dmm(catalog_size).await;
        }
    }

    async fn bench_sync_dmm(catalog_size: i32) {
        use domain::all_game_cache::NewAllGameCacheOne;
        use domain::repository::all_game_cache::AllGameCacheRepository;

        let scratch = tempfile::tempdir().unwrap();
        let db = RepoDb::from_path(
            &scratch
                .path()
                .join("sync.db3")
                .to_string_lossy()
                .replace('\\', "/"),
        )
        .await;
        let repo_manager = StdArc::new(SqliteRepositoryManager::new(db.pool_arc()));
        repo_manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    let rows = (0..catalog_size)
                        .map(|i| {
                            NewAllGameCacheOne::new(
                                100000 + i,
                                format!("Game {i:04}"),
                                String::new(),
                            )
                        })
                        .collect();
                    repos.all_game_cache().update(rows).await
                })
            })
            .await
            .unwrap();
        let resolver = Arc::new(DirsSavePathResolver::default());
        let windows = Arc::new(Windows::new());
        let work_registration_service: Arc<
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = Arc::new(WorkRegistrationServiceImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let usecase =
            NativeHostSyncUseCase::new(repo_manager.clone(), work_registration_service.clone());

        // まず parent 用の work を1件作成し、その work_id を後続で参照
        let _parent_work_id: String = repo_manager
            .run(|repos| {
                Box::pin(async move {
                    // work を先に作成
                    let mut work_repo = repos.work();
                    let work_id = work_repo
                        .upsert(&NewWork {
                            title: "Parent Pack".into(),
                        })
                        .await?
                        .value;
                    // dmm_work を紐付け
                    let mut dmm = repos.dmm_work();
                    let _id = dmm
                        .upsert(&NewDmmWork {
                            store_id: "PARENT_SID".to_string(),
                            category: "game".to_string(),
                            subcategory: "pack".to_string(),
                            work_id: domain::StrId::new(work_id.clone()),
                        })
                        .await?;
                    Ok::<String, anyhow::Error>(work_id)
                })
            })
            .await
            .unwrap();

        let categories = ["game", "doujin"];
        let subcategories = ["pc", "rpg", "adv", "act"];

        // 入力生成: 半分はEGSあり、うち10件は parent_pack を設定
        let mut params: Vec<DmmSyncGameParam> = Vec::with_capacity(1000);
        for i in 0..1000 {
            let store_id = format!("SID{:04}", i);
            let category = categories[(i as usize) % categories.len()].to_string();
            let subcategory = subcategories[(i as usize) % subcategories.len()].to_string();
            let egs = if i % 2 == 0 {
                Some(EgsInfo {
                    erogamescape_id: 100000 + i,
                    gamename: format!("EGS Name {:04}", i),
                    gamename_ruby: "r".into(),
                    brandname: "b".into(),
                    brandname_ruby: "br".into(),
                    sellday: "2024".into(),
                    is_nukige: false,
                })
            } else {
                None
            };
            let parent = if i < 10 {
                Some(usecase::native_host_sync::DmmPackKey {
                    store_id: "PARENT_SID".to_string(),
                    category: "game".to_string(),
                    subcategory: "pack".to_string(),
                })
            } else {
                None
            };
            params.push(DmmSyncGameParam {
                store_id,
                category,
                subcategory,
                gamename: format!("Game {:04}", i),
                egs,
                image_url: String::new(),
                parent_pack: parent,
            });
        }

        // 同じ購入一覧を繰り返し受け取っても、新規追加は初回だけ。
        for run in 0..=5 {
            let input = params.clone();
            let start = std::time::Instant::now();
            let synced = usecase.sync_dmm_games(input).await.unwrap();
            let elapsed = start.elapsed();
            println!(
                "sync_dmm_1000 catalog={catalog_size} run={run} elapsed={elapsed:?} new={}",
                synced.new_count
            );
            assert_eq!(synced.success_count, 1000);
            assert_eq!(synced.new_count, if run == 0 { 1000 } else { 0 });
            assert!(
                elapsed.as_secs_f64() < 20.0,
                "1000件同期が20秒未満で終わること。実測: {elapsed:?}"
            );
        }

        let linked = repo_manager
            .run(|repos| {
                Box::pin(async move {
                    let ids: Vec<i32> = (100000..101000).collect();
                    repos.work().find_work_ids_by_erogamescape_ids(&ids).await
                })
            })
            .await
            .unwrap();
        assert_eq!(linked.len(), if catalog_size == 0 { 500 } else { 1000 });
        db.pool_arc().close().await;
    }

    #[tokio::test]
    async fn 統合_dmm_dlsite() {
        // 以下のケースについてテスト
        // 1. DMM でのみ管理
        // 2. DLsite でのみ管理
        // 3. DMM と DLsite で同じものが管理されている(DMM が既存)
        // 4. DMM と DLsite で同じものが管理されている(DLsite が既存)
        // 5. work に紐づいているときに DMM の登録(erogamescape_id が既存)
        // 6. work に紐づいているときに DLsite の登録(erogamescape_id が既存)

        enum SyncGameParam {
            Dmm(Vec<DmmSyncGameParam>),
            Dlsite(Vec<DlsiteSyncGameParam>),
        }

        struct TestCase {
            pub name: String,
            pub params: Vec<SyncGameParam>,
            pub setup: Box<
                dyn Fn(Arc<SqliteRepositoryManager>) -> Pin<Box<dyn Future<Output = ()> + Send>>
                    + Send
                    + Sync,
            >,
            pub assertions: Box<dyn Fn(Vec<WorkDetails>) -> bool + Send + Sync>,
        }

        let egs = EgsInfo {
            erogamescape_id: 1,
            gamename: "Game 1".to_string(),
            gamename_ruby: "ゲームイチ".to_string(),
            brandname: "りょはそふと".to_string(),
            brandname_ruby: "リョハソフト".to_string(),
            sellday: "2025-01-01".to_string(),
            is_nukige: false,
        };

        let dmm_param_egs = DmmSyncGameParam {
            store_id: "SID1".to_string(),
            category: "game".to_string(),
            subcategory: "pc".to_string(),
            gamename: "Game 1".to_string(),
            egs: Some(egs.clone()),
            image_url: "https://example.com/image1_ps.jpg".to_string(),
            parent_pack: None,
        };
        let dmm_param = DmmSyncGameParam {
            store_id: "SID2".to_string(),
            category: "game".to_string(),
            subcategory: "pc".to_string(),
            gamename: "Game 2".to_string(),
            egs: None,
            image_url: "https://example.com/image2_ps.jpg".to_string(),
            parent_pack: None,
        };

        let dlsite_param_egs = DlsiteSyncGameParam {
            store_id: "RJ1".to_string(),
            category: "doujin".to_string(),
            gamename: "Game 1".to_string(),
            egs: Some(egs.clone()),
            image_url: "https://example.com/resize/images2/image1.jpg".to_string(),
        };
        let dlsite_param = DlsiteSyncGameParam {
            store_id: "RJ2".to_string(),
            category: "doujin".to_string(),
            gamename: "Game 2".to_string(),
            egs: None,
            image_url: "https://example.com/resize/images2/image2.jpg".to_string(),
        };

        let test_cases = vec![
            TestCase {
                name: "DMM でのみ管理".to_string(),
                params: vec![SyncGameParam::Dmm(vec![
                    dmm_param_egs.clone(),
                    dmm_param.clone(),
                ])],
                setup: Box::new(|_| Box::pin(async move { () })),
                assertions: Box::new(|works| {
                    // 2件存在し、両方 dmm に紐づく、SID1 は EGS が紐づいている、SID2 は EGS が紐づいていない
                    assert_eq!(works.len(), 2);
                    for work in works {
                        assert!(work.dlsite.is_none());
                        assert!(work.dmm.is_some());
                        let dmm = work.dmm.unwrap();
                        if dmm.store_id == "SID1" {
                            assert!(work.erogamescape_id.is_some());
                        } else if dmm.store_id == "SID2" {
                            assert!(work.erogamescape_id.is_none());
                        } else {
                            assert!(false, "unexpected store_id: {}", dmm.store_id);
                        }
                    }
                    true
                }),
            },
            TestCase {
                name: "DLsite でのみ管理".to_string(),
                params: vec![SyncGameParam::Dlsite(vec![
                    dlsite_param_egs.clone(),
                    dlsite_param.clone(),
                ])],
                setup: Box::new(|_| Box::pin(async move { () })),
                assertions: Box::new(|works| {
                    // 2件存在し、両方 dlsite に紐づく、RJ1 は EGS が紐づいている、RJ2 は EGS が紐づいていない
                    assert_eq!(works.len(), 2);
                    for work in works {
                        assert!(work.dmm.is_none());
                        assert!(work.dlsite.is_some());
                        let dlsite = work.dlsite.unwrap();
                        if dlsite.store_id == "RJ1" {
                            assert!(work.erogamescape_id.is_some());
                        } else if dlsite.store_id == "RJ2" {
                            assert!(work.erogamescape_id.is_none());
                        } else {
                            assert!(false, "unexpected store_id: {}", dlsite.store_id);
                        }
                    }
                    true
                }),
            },
            TestCase {
                name: "DMM と DLsite で同じものが管理されている(DMM が既存)".to_string(),
                params: vec![
                    SyncGameParam::Dmm(vec![dmm_param_egs.clone()]),
                    SyncGameParam::Dlsite(vec![dlsite_param_egs.clone()]),
                ],
                setup: Box::new(|_| Box::pin(async move { () })),
                assertions: Box::new(|works| {
                    // 1件存在し、dmm, dlsite, egs が紐づく
                    assert_eq!(works.len(), 1);
                    for work in works {
                        assert!(work.dmm.is_some());
                        assert!(work.dlsite.is_some());
                        assert!(work.erogamescape_id.is_some());
                    }
                    true
                }),
            },
            TestCase {
                name: "DMM と DLsite で同じものが管理されている(DLsite が既存)".to_string(),
                params: vec![
                    SyncGameParam::Dlsite(vec![dlsite_param_egs.clone()]),
                    SyncGameParam::Dmm(vec![dmm_param_egs.clone()]),
                ],
                setup: Box::new(|_| Box::pin(async move { () })),
                assertions: Box::new(|works| {
                    // 1件存在し、dmm, dlsite, egs が紐づく
                    assert_eq!(works.len(), 1);
                    for work in works {
                        assert!(work.dmm.is_some());
                        assert!(work.dlsite.is_some());
                        assert!(work.erogamescape_id.is_some());
                    }
                    true
                }),
            },
            TestCase {
                name: "work に紐づいているときに DMM の登録(erogamescape_id が既存)".to_string(),
                params: vec![SyncGameParam::Dmm(vec![dmm_param_egs.clone()])],
                setup: Box::new(|manager| {
                    Box::pin(async move {
                        manager
                            .run(|repos| {
                                Box::pin(async move {
                                    let mut work = repos.work();
                                    let work_id = work
                                        .upsert(&NewWork {
                                            title: "Game 1".to_string(),
                                        })
                                        .await?;
                                    work.upsert_erogamescape_map(work_id.clone(), 1).await?;

                                    Ok(())
                                })
                            })
                            .await
                            .unwrap();
                    })
                }),
                assertions: Box::new(|works| {
                    // 1件存在し、dmm, egs が紐づく
                    assert_eq!(works.len(), 1);
                    for work in works {
                        assert!(work.dmm.is_some());
                        assert!(work.dlsite.is_none());
                        assert!(work.erogamescape_id.is_some());
                    }
                    true
                }),
            },
            TestCase {
                name: "work に紐づいているときに DLsite の登録(erogamescape_id が既存)".to_string(),
                params: vec![SyncGameParam::Dlsite(vec![dlsite_param_egs.clone()])],
                setup: Box::new(|manager| {
                    Box::pin(async move {
                        manager
                            .run(|repos| {
                                Box::pin(async move {
                                    let mut work = repos.work();
                                    let work_id = work
                                        .upsert(&NewWork {
                                            title: "Game 1".to_string(),
                                        })
                                        .await?;
                                    work.upsert_erogamescape_map(work_id.clone(), 1).await?;

                                    Ok(())
                                })
                            })
                            .await
                            .unwrap();
                    })
                }),
                assertions: Box::new(|works| {
                    // 1件存在し、dlsite, egs が紐づく
                    assert_eq!(works.len(), 1);
                    for work in works {
                        assert!(work.dlsite.is_some());
                        assert!(work.erogamescape_id.is_some());
                        assert!(work.dmm.is_none());
                    }
                    true
                }),
            },
        ];

        for test_case in test_cases {
            let db = setup_db().await;
            let repo_manager = StdArc::new(SqliteRepositoryManager::new(db.pool_arc()));
            let resolver = Arc::new(DirsSavePathResolver::default());
            let windows = Arc::new(Windows::new());
            let work_registration_service: Arc<
                WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
            > = Arc::new(WorkRegistrationServiceImpl::new(
                repo_manager.clone(),
                resolver.clone(),
                windows.clone(),
            ));
            let usecase =
                NativeHostSyncUseCase::new(repo_manager.clone(), work_registration_service.clone());

            // 同じDBを使いまわしていないか確認
            let works = repo_manager
                .run(|repos| {
                    Box::pin(async move {
                        let works = repos.work().list_all_details().await?;
                        Ok::<Vec<WorkDetails>, anyhow::Error>(works)
                    })
                })
                .await
                .unwrap();
            assert!(works.is_empty(), "{} {:?}", test_case.name, works);

            (test_case.setup)(repo_manager.clone()).await;

            for param in test_case.params {
                match param {
                    SyncGameParam::Dmm(params) => {
                        usecase.sync_dmm_games(params).await.unwrap();
                    }
                    SyncGameParam::Dlsite(params) => {
                        usecase.sync_dlsite_games(params).await.unwrap();
                    }
                }
            }
            let works = repo_manager
                .run(|repos| {
                    Box::pin(async move {
                        let mut work_repo = repos.work();
                        work_repo.list_all_details().await
                    })
                })
                .await
                .unwrap();
            assert!((test_case.assertions)(works), "{}", test_case.name);
        }
    }

    #[test]
    fn ヘルスチェック_okが返る() {
        let resp = handle_health_check(&HealthCheckRequestTs {}, "req1");
        assert!(resp.success);
        match resp.response {
            Some(NativeResponseCase::HealthCheckResult(body)) => {
                assert_eq!(body.message, "OK");
                assert!(!body.version.is_empty());
            }
            _ => panic!("unexpected response"),
        }
    }

    #[test]
    fn ステータス未対応_エラー() {
        let resp = NativeResponseTs {
            success: false,
            error: "GetStatus is not supported".into(),
            request_id: "x".into(),
            response: None,
        };
        assert!(!resp.success);
        assert!(resp.error.contains("not supported"));
    }

    #[test]
    fn セット未対応_エラー() {
        let resp = NativeResponseTs {
            success: false,
            error: "SetConfig is not supported".into(),
            request_id: "x".into(),
            response: None,
        };
        assert!(!resp.success);
        assert!(resp.error.contains("not supported"));
    }

    #[test]
    fn dmmパラメータ変換_フィールド一致() {
        let req = DmmSyncGamesRequestTs {
            games: vec![models::sync::DmmGameTs {
                id: "SID1".into(),
                category: "game".into(),
                subcategory: "pc".into(),
                title: "T".into(),
                image_url: "u".into(),
                egs_info: Some(models::sync::EgsInfoTs {
                    erogamescape_id: 1,
                    gamename: "G".into(),
                    gamename_ruby: "r".into(),
                    brandname: "b".into(),
                    brandname_ruby: "br".into(),
                    sellday: "s".into(),
                    is_nukige: false,
                }),
                parent_pack: Some(models::sync::DmmPackKeyTs {
                    store_id: "PARENT".to_string(),
                    category: "game".to_string(),
                    subcategory: "pack".to_string(),
                }),
            }],
            extension_id: "ext".into(),
        };
        let (ids, params) = to_dmm_params(req);
        assert_eq!(ids, vec!["SID1".to_string()]);
        assert_eq!(params[0].store_id, "SID1");
        assert_eq!(params[0].category, "game");
        assert_eq!(params[0].subcategory, "pc");
        assert_eq!(params[0].gamename, "T");
        assert!(params[0].egs.is_some());
        assert_eq!(
            params[0].parent_pack,
            Some(usecase::native_host_sync::DmmPackKey {
                store_id: "PARENT".to_string(),
                category: "game".to_string(),
                subcategory: "pack".to_string(),
            })
        );
    }

    #[test]
    fn dlsiteパラメータ変換_フィールド一致() {
        let req = DlsiteSyncGamesRequestTs {
            games: vec![models::sync::DlsiteGameTs {
                id: "RJ1".into(),
                category: "doujin".into(),
                title: "T".into(),
                image_url: "u".into(),
                egs_info: None,
            }],
            extension_id: "ext".into(),
        };
        let (ids, params) = to_dlsite_params(req);
        assert_eq!(ids, vec!["RJ1".to_string()]);
        assert_eq!(params[0].store_id, "RJ1");
        assert_eq!(params[0].category, "doujin");
        assert_eq!(params[0].gamename, "T");
        assert!(params[0].egs.is_none());
    }

    #[tokio::test]
    async fn 同期dmm_空入力_0件() {
        let tmp = std::env::temp_dir().join(format!(
            "launcherg-dmm-empty-{}.db3",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let tmp_str = tmp.to_string_lossy().to_string().replace("\\", "/");
        let db = RepoDb::from_path(&tmp_str).await;
        let repo_manager = StdArc::new(SqliteRepositoryManager::new(db.pool_arc()));
        let resolver = Arc::new(DirsSavePathResolver::default());
        let windows = Arc::new(Windows::new());
        let work_registration_service: Arc<
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = Arc::new(WorkRegistrationServiceImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let usecase =
            NativeHostSyncUseCase::new(repo_manager.clone(), work_registration_service.clone());
        let fs = Arc::new(LocalFileSystem::default());
        let work_linker = Arc::new(WorkLinkerImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let ctx = build_test_ctx(
            repo_manager,
            resolver,
            windows,
            work_registration_service,
            usecase,
            fs,
            work_linker,
        )
        .await;
        let req = DmmSyncGamesRequestTs {
            games: vec![],
            extension_id: "ext".into(),
        };
        let resp = handle_sync_dmm_games(&ctx, req, "r1").await;
        assert!(resp.success);
        if let Some(NativeResponseCase::SyncGamesResult(r)) = resp.response {
            assert_eq!(r.success_count, 0);
            assert_eq!(r.new_count, 0);
            assert!(r.synced_games.is_empty());
        } else {
            panic!("unexpected");
        }
    }

    #[tokio::test]
    async fn 同期dlsite_空入力_0件() {
        let tmp = std::env::temp_dir().join(format!(
            "launcherg-dl-empty-{}.db3",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let tmp_str = tmp.to_string_lossy().to_string().replace("\\", "/");
        let db = RepoDb::from_path(&tmp_str).await;
        let repo_manager = StdArc::new(SqliteRepositoryManager::new(db.pool_arc()));
        let resolver = Arc::new(DirsSavePathResolver::default());
        let windows = Arc::new(Windows::new());
        let work_registration_service: Arc<
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = Arc::new(WorkRegistrationServiceImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let usecase =
            NativeHostSyncUseCase::new(repo_manager.clone(), work_registration_service.clone());
        let fs = Arc::new(LocalFileSystem::default());
        let work_linker = Arc::new(WorkLinkerImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let ctx = build_test_ctx(
            repo_manager,
            resolver,
            windows,
            work_registration_service,
            usecase,
            fs,
            work_linker,
        )
        .await;
        let req = DlsiteSyncGamesRequestTs {
            games: vec![],
            extension_id: "ext".into(),
        };
        let resp = handle_sync_dlsite_games(&ctx, req, "r1").await;
        assert!(resp.success);
        if let Some(NativeResponseCase::SyncGamesResult(r)) = resp.response {
            assert_eq!(r.success_count, 0);
            assert_eq!(r.new_count, 0);
            assert!(r.synced_games.is_empty());
        } else {
            panic!("unexpected");
        }
    }

    #[tokio::test]
    async fn 同期dmm_アプリ未起動でも成功応答を返す() {
        let tmp = std::env::temp_dir().join(format!(
            "launcherg-dmm-no-app-{}.db3",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let tmp_str = tmp.to_string_lossy().to_string().replace("\\", "/");
        let db = RepoDb::from_path(&tmp_str).await;
        let repo_manager = StdArc::new(SqliteRepositoryManager::new(db.pool_arc()));
        let resolver = Arc::new(DirsSavePathResolver::default());
        let windows = Arc::new(Windows::new());
        let work_registration_service: Arc<
            WorkRegistrationServiceImpl<SqliteRepositoryManager, SqliteRepositories, Windows>,
        > = Arc::new(WorkRegistrationServiceImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let usecase =
            NativeHostSyncUseCase::new(repo_manager.clone(), work_registration_service.clone());
        let fs = Arc::new(LocalFileSystem::default());
        let work_linker = Arc::new(WorkLinkerImpl::new(
            repo_manager.clone(),
            resolver.clone(),
            windows.clone(),
        ));
        let ctx = build_test_ctx(
            repo_manager,
            resolver,
            windows,
            work_registration_service,
            usecase,
            fs,
            work_linker,
        )
        .await;
        let req = DmmSyncGamesRequestTs {
            games: vec![models::sync::DmmGameTs {
                id: "SID100".into(),
                category: "game".into(),
                subcategory: "pc".into(),
                title: "Test Game".into(),
                image_url: String::new(),
                egs_info: None,
                parent_pack: None,
            }],
            extension_id: "ext".into(),
        };

        let resp = handle_sync_dmm_games(&ctx, req, "r1").await;
        assert!(resp.success);
        if let Some(NativeResponseCase::SyncGamesResult(r)) = resp.response {
            assert_eq!(r.success_count, 1);
            assert_eq!(r.new_count, 1);
            assert_eq!(r.synced_games, vec!["SID100".to_string()]);
        } else {
            panic!("unexpected");
        }
    }
}
