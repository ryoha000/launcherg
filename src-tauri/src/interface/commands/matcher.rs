use std::sync::Arc;
use tauri::State;

use crate::interface::error::CommandError;
use crate::interface::module::{Modules, ModulesExt};

#[tauri::command]
pub async fn get_game_candidates(
    modules: State<'_, Arc<Modules>>,
    filepath: String,
) -> anyhow::Result<Vec<(i32, String)>, CommandError> {
    let info = domain::game_matcher::extract_file_info(&filepath)
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let mut queries: Vec<String> = Vec::new();
    if !info.skip_filename {
        queries.push(info.filename);
    }
    queries.push(info.parent_dir);
    find_candidates(modules.game_matcher().clone(), queries, usize::MAX).await
}

#[tauri::command]
pub async fn get_game_candidates_by_name(
    modules: State<'_, Arc<Modules>>,
    game_name: String,
) -> anyhow::Result<Vec<(i32, String)>, CommandError> {
    let normalized_name = domain::game_matcher::normalize(&game_name);
    find_candidates(modules.game_matcher().clone(), vec![normalized_name], 20).await
}

async fn find_candidates(
    matcher: Arc<dyn domain::game_matcher::GameMatcher + Send + Sync>,
    queries: Vec<String>,
    limit: usize,
) -> anyhow::Result<Vec<(i32, String)>, CommandError> {
    // 初回検索時の索引構築も含め、非同期ランタイムのスレッドを占有しない。
    tokio::task::spawn_blocking(move || {
        matcher
            .find_candidates(&queries)
            .into_iter()
            .take(limit)
            .map(|(game, _)| (game.id, game.gamename))
            .collect()
    })
    .await
    .map_err(|error| CommandError::Anyhow(error.into()))
}
