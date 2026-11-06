//! スナップショットのコピーだけを更新し、実ファイルの取り込みと再取り込みを検証する。
use domain::{
    all_game_cache::AllGameCacheOne,
    game_matcher::Matcher,
    pubsub::{PubSubEvent, PubSubService},
    scan::{CandidateKind, MockFileSystem, WorkCandidate},
    service::save_path_resolver::SavePathResolver,
};
use infrastructure::{
    heuristic_duplicate_resolver::HeuristicDuplicateResolver,
    heuristic_metadata_extractor::HeuristicMetadataExtractor,
    sqliterepository::sqliterepository::SqliteRepositoryManager, windowsimpl::windows::Windows,
    work_linker::WorkLinkerImpl, work_registration::WorkRegistrationServiceImpl,
};
use sqlx::{sqlite::SqliteConnectOptions, SqlitePool};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use usecase::work_pipeline::WorkPipelineUseCase;

mod embedded {
    refinery::embed_migrations!("./src/migrations");
}
struct Paths(String);
impl SavePathResolver for Paths {
    fn root_dir(&self) -> String {
        self.0.clone()
    }
}
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<serde_json::Value>>>);
impl PubSubService for Events {
    fn notify(&self, event: PubSubEvent) -> anyhow::Result<()> {
        if let PubSubEvent::ScanEnrichResult(payload) = event {
            if matches!(payload.status.as_str(), "imported" | "existing") {
                self.0.lock().unwrap().push(serde_json::to_value(payload)?);
            }
        }
        Ok(())
    }
}
async fn snapshot(pool: &SqlitePool) -> anyhow::Result<BTreeMap<String, Vec<String>>> {
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type='table' AND (name='works' OR name LIKE 'work_%') ORDER BY name").fetch_all(pool).await?;
    let mut result = BTreeMap::new();
    for name in names {
        let columns: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_info(?) ORDER BY cid")
                .bind(&name)
                .fetch_all(pool)
                .await?;
        let columns = columns
            .iter()
            .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(",");
        let query = format!(
            "SELECT json_array({columns}) FROM \"{}\" ORDER BY 1",
            name.replace('"', "\"\"")
        );
        result.insert(name, sqlx::query_scalar(&query).fetch_all(pool).await?);
    }
    Ok(result)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    anyhow::ensure!(
        args.len() == 2,
        "usage: verify_local_import <closed snapshot database> <paths.json>"
    );
    let paths: Vec<PathBuf> = serde_json::from_slice(&std::fs::read(&args[1])?)?;
    let mut output = Vec::new();
    for fresh in [true, false] {
        let temp = tempfile::tempdir()?;
        let database = temp.path().join("isolated.db3");
        std::fs::copy(&args[0], &database)?;
        let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
            .set_db_path(database.to_str().unwrap());
        // 配布済みDBの旧マイグレーション差分は、隔離した検証用コピーに限り許可する。
        embedded::migrations::runner()
            .set_abort_divergent(false)
            .run(&mut config)?;
        let pool = SqlitePool::connect_with(
            SqliteConnectOptions::new()
                .filename(&database)
                .foreign_keys(true),
        )
        .await?;
        if fresh {
            sqlx::query("DELETE FROM works").execute(&pool).await?;
        }
        let before = snapshot(&pool).await?;
        let catalog: Vec<(i32, String)> =
            sqlx::query_as("SELECT id, gamename FROM all_game_caches")
                .fetch_all(&pool)
                .await?;
        let extractor = Arc::new(HeuristicMetadataExtractor::new(Arc::new(
            Matcher::with_default_config(
                catalog
                    .into_iter()
                    .map(|(id, name)| AllGameCacheOne::new(id, name))
                    .collect(),
            ),
        )));
        let candidates: Vec<_> = paths
            .iter()
            .map(|p| {
                WorkCandidate::new(
                    p.clone(),
                    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                        CandidateKind::Shortcut
                    } else {
                        CandidateKind::Exe
                    },
                )
            })
            .collect();
        let mut fs = MockFileSystem::new();
        fs.expect_walk_dir()
            .returning(move |_, _| Ok(Box::new(candidates.clone().into_iter())));
        let manager = Arc::new(SqliteRepositoryManager::new(Arc::new(pool.clone())));
        let resolver: Arc<dyn SavePathResolver> =
            Arc::new(Paths(temp.path().join("output").display().to_string()));
        let windows = Arc::new(Windows::new());
        let events = Events::default();
        let pipeline = WorkPipelineUseCase::new(
            manager.clone(),
            events.clone(),
            Arc::new(fs),
            extractor,
            Arc::new(HeuristicDuplicateResolver),
            resolver.clone(),
            Arc::new(WorkLinkerImpl::new(
                manager.clone(),
                resolver.clone(),
                windows.clone(),
            )),
            Arc::new(WorkRegistrationServiceImpl::new(manager, resolver, windows)),
        );
        pipeline.start(vec![], false).await?;
        let once = snapshot(&pool).await?;
        let first_events = events.0.lock().unwrap().clone();
        events.0.lock().unwrap().clear();
        pipeline.start(vec![], false).await?;
        let twice = snapshot(&pool).await?;
        anyhow::ensure!(once == twice, "再取り込みで登録データが変化しました");
        if !fresh {
            anyhow::ensure!(before == once, "既存登録が変更されました");
        }
        let rows: Vec<(String, String, Option<i32>, Option<String>)> = sqlx::query_as("SELECT w.id, w.title, m.erogamescape_id, l.lnk_path FROM works w LEFT JOIN work_erogamescape_map m ON m.work_id=w.id LEFT JOIN work_lnks l ON l.work_id=w.id ORDER BY w.title").fetch_all(&pool).await?;
        output.push(serde_json::json!({"fresh":fresh,"beforeCount":before["works"].len(),"afterCount":once["works"].len(),"unchanged":before==once,"repeatUnchanged":once==twice,"events":first_events,"rows":if fresh {rows} else {vec![]}}));
        pool.close().await;
    }
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
