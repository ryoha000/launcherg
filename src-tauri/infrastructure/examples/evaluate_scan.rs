use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use domain::{
    all_game_cache::AllGameCacheOne,
    game_matcher::Matcher,
    scan::{
        CandidateKind, LaunchMetadata, LaunchMetadataReader, WorkCandidate,
        WorkCandidateOrResolvedWork,
    },
};
use futures::{stream, StreamExt};
use infrastructure::heuristic_metadata_extractor::{
    windows_metadata_reader, HeuristicMetadataExtractor, ScanExperimentOptions,
};
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};

struct CachedReader {
    inner: Arc<dyn LaunchMetadataReader>,
    cache: Mutex<HashMap<WorkCandidate, Option<LaunchMetadata>>>,
}

impl LaunchMetadataReader for CachedReader {
    fn read(&self, candidate: &WorkCandidate) -> anyhow::Result<Option<LaunchMetadata>> {
        if let Some(value) = self.cache.lock().unwrap().get(candidate).cloned() {
            return Ok(value);
        }
        let value = self.inner.read(candidate)?;
        self.cache
            .lock()
            .unwrap()
            .insert(candidate.clone(), value.clone());
        Ok(value)
    }
}

/// 64 通りを同じ入力・同じメタデータで比較する。DB と入力ファイルは読み取り専用。
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let database = args
        .next()
        .ok_or_else(|| anyhow::anyhow!("database required"))?;
    let paths_file = args
        .next()
        .ok_or_else(|| anyhow::anyhow!("paths JSON required"))?;
    let paths: Vec<PathBuf> = serde_json::from_slice(&std::fs::read(paths_file)?)?;
    let options = SqliteConnectOptions::new()
        .filename(database)
        .read_only(true);
    let mut connection = SqliteConnection::connect_with(&options).await?;
    let rows: Vec<(i32, String)> =
        sqlx::query_as("SELECT id, gamename FROM all_game_caches ORDER BY id")
            .fetch_all(&mut connection)
            .await?;
    let existing: Vec<(i32,)> =
        sqlx::query_as("SELECT DISTINCT erogamescape_id FROM work_erogamescape_map")
            .fetch_all(&mut connection)
            .await?;
    let matcher = Arc::new(Matcher::with_default_config(
        rows.into_iter()
            .map(|(id, name)| AllGameCacheOne::new(id, name))
            .collect(),
    ));
    let reader = Arc::new(CachedReader {
        inner: windows_metadata_reader(),
        cache: Mutex::new(HashMap::new()),
    });
    let extractor = Arc::new(
        HeuristicMetadataExtractor::with_metadata_reader(matcher, reader)
            .with_experiment_existing_ids(existing.into_iter().map(|row| row.0)),
    );
    let mut results = stream::iter(paths).map(|path| {
        let extractor = extractor.clone();
        tokio::task::spawn_blocking(move || -> anyhow::Result<serde_json::Value> {
            let kind = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) { CandidateKind::Shortcut } else { CandidateKind::Exe };
            let candidate = WorkCandidate::new(path.clone(), kind);
            let mut variants = Vec::with_capacity(64);
            for bits in 0..64 {
                let options = ScanExperimentOptions { fuzzy: bits & 1 != 0, single_source: bits & 2 != 0, allow_variant: bits & 4 != 0, choose_best: bits & 8 != 0, prefer_existing: bits & 16 != 0, filter_helpers: bits & 32 != 0 };
                let (result, diagnostic) = extractor.diagnose_experiment(candidate.clone(), options);
                let (selected, selected_path) = match result {
                    WorkCandidateOrResolvedWork::Resolved(work) => (work.egs_id, Some(work.candidate.path)),
                    _ => (None, None),
                };
                variants.push(serde_json::json!({"bits":bits, "egsId":selected, "selectedPath":selected_path, "diagnostic":diagnostic}));
            }
            Ok(serde_json::json!({"path":path, "variants":variants}))
        })
    }).buffered(8);
    while let Some(result) = results.next().await {
        println!("{}", result??);
    }
    Ok(())
}
