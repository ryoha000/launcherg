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
        anyhow::anyhow!(
            "usage: diagnose_scan <database> [--registered] [--paths-json <file>] <scan root>..."
        )
    })?;
    let mut registered = false;
    let mut roots = Vec::new();
    let mut explicit_paths: Vec<PathBuf> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--registered" {
            registered = true;
        } else if arg == "--paths-json" {
            let file = args
                .next()
                .ok_or_else(|| anyhow::anyhow!("--paths-json requires a JSON file"))?;
            explicit_paths.extend(serde_json::from_slice::<Vec<PathBuf>>(&std::fs::read(
                file,
            )?)?);
        } else {
            roots.push(PathBuf::from(arg));
        }
    }
    anyhow::ensure!(
        registered || !roots.is_empty() || !explicit_paths.is_empty(),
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
    for path in explicit_paths {
        let kind = if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            CandidateKind::Shortcut
        } else {
            CandidateKind::Exe
        };
        inputs.push((WorkCandidate::new(path, kind), None));
    }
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
    let input_path = candidate.path.clone();
    let (recognition, diagnostic) = extractor.diagnose(candidate);
    let mut result = match recognition {
        WorkCandidateOrResolvedWork::Candidate(candidate) => serde_json::json!({
            "path": candidate.path, "matched": false, "recognized": false,
        }),
        WorkCandidateOrResolvedWork::Recognized(work) => {
            let imported = work.clone().into_importable();
            serde_json::json!({
                "path": input_path, "matched": false, "recognized": true,
                "title": imported.title, "egsId": imported.egs_id, "provisional": imported.egs_id.is_some(), "catalogCandidates": work.catalog_candidates,
                "launchCandidates": work.launch_candidates, "installationRoot": work.root,
                "launchPath": work.launch_candidate.as_ref().map(|c| &c.path), "importable": true,
            })
        }
        WorkCandidateOrResolvedWork::Resolved(work) => serde_json::json!({
            "path": input_path, "launchPath": work.candidate.path, "matched": true, "recognized": true,
            "egsId": work.egs_id, "title": work.title, "score": work.distance,
            "installationRoot": work.installation_root, "importable": true,
        }),
    };
    result["pathExists"] = exists.into();
    result["diagnostic"] = serde_json::to_value(diagnostic)?;
    Ok(result)
}
