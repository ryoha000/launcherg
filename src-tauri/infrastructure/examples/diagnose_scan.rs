use std::{path::PathBuf, sync::Arc};

use domain::{
    all_game_cache::AllGameCacheOne,
    game_matcher::Matcher,
    scan::{CandidateKind, FileSystem, WorkCandidate, WorkCandidateOrResolvedWork},
};
use futures::{stream, StreamExt};
use infrastructure::{
    heuristic_metadata_extractor::HeuristicMetadataExtractor, local_file_system::LocalFileSystem,
};
use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};

/// DB の更新・マイグレーション・作品登録を行わず、実際のカタログで判定だけを確認する。
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let database = args.next().ok_or_else(|| {
        anyhow::anyhow!("usage: diagnose_scan <database> [--registered] <scan root>...")
    })?;
    let args: Vec<_> = args.collect();
    let registered = args.iter().any(|arg| arg == "--registered");
    let roots: Vec<PathBuf> = args
        .into_iter()
        .filter(|arg| arg != "--registered")
        .map(PathBuf::from)
        .collect();
    anyhow::ensure!(
        registered || !roots.is_empty(),
        "a scan root or --registered is required"
    );
    let options = SqliteConnectOptions::new()
        .filename(database)
        .read_only(true);
    let mut connection = SqliteConnection::connect_with(&options).await?;
    let catalog: Vec<(i32, String)> =
        sqlx::query_as("SELECT id, gamename FROM all_game_caches ORDER BY id")
            .fetch_all(&mut connection)
            .await?;
    let matcher = Matcher::with_default_config(
        catalog
            .into_iter()
            .map(|(id, name)| AllGameCacheOne::new(id, name))
            .collect(),
    );
    let extractor = Arc::new(HeuristicMetadataExtractor::new(Arc::new(matcher)));
    let mut inputs = Vec::new();
    if registered {
        let rows: Vec<(String, String, Option<i32>, String)> = sqlx::query_as(
            "SELECT w.id, w.title, m.erogamescape_id, p.path
             FROM works w
             JOIN (
                 SELECT work_id, original_path AS path FROM work_installs
                 UNION SELECT work_id, lnk_path AS path FROM work_lnks
             ) p ON p.work_id = w.id
             LEFT JOIN work_erogamescape_map m ON m.work_id = w.id
             ORDER BY w.id, p.path",
        )
        .fetch_all(&mut connection)
        .await?;
        for (id, title, egs_id, path) in rows {
            let path = PathBuf::from(path);
            let kind = match path.extension().and_then(|ext| ext.to_str()) {
                Some(ext) if ext.eq_ignore_ascii_case("lnk") => CandidateKind::Shortcut,
                Some(ext) if ext.eq_ignore_ascii_case("exe") => CandidateKind::Exe,
                _ => continue,
            };
            inputs.push((
                WorkCandidate::new(path, kind),
                Some(serde_json::json!({"id": id, "title": title, "egsId": egs_id})),
            ));
        }
    }
    for candidate in LocalFileSystem.walk_dir(&roots, None)? {
        inputs.push((candidate, None));
    }
    // 本番同様 blocking プールで読む。診断では I/O を8件に制限し、出力順は維持。
    let mut results = stream::iter(inputs)
        .map(|(candidate, registered_work)| {
            let extractor = extractor.clone();
            tokio::task::spawn_blocking(move || -> anyhow::Result<serde_json::Value> {
                let mut result = diagnose(&extractor, candidate)?;
                if let Some(work) = registered_work {
                    result["registeredWork"] = work;
                }
                Ok(result)
            })
        })
        .buffered(8);
    while let Some(result) = results.next().await {
        println!("{}", result??);
    }
    Ok(())
}

fn diagnose(
    extractor: &HeuristicMetadataExtractor,
    candidate: WorkCandidate,
) -> anyhow::Result<serde_json::Value> {
    let exists = candidate.path.exists();
    let (recognition, diagnostic) = extractor.diagnose(candidate);
    let mut result = match recognition {
        WorkCandidateOrResolvedWork::Candidate(candidate) => serde_json::json!({
            "path": candidate.path, "matched": false,
        }),
        WorkCandidateOrResolvedWork::Resolved(work) => serde_json::json!({
            "path": work.candidate.path, "matched": true,
            "egsId": work.egs_id, "title": work.title, "score": work.distance,
        }),
    };
    result["pathExists"] = exists.into();
    result["diagnostic"] = serde_json::to_value(diagnostic)?;
    Ok(result)
}
