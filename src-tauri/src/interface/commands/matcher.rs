use std::sync::Arc;
use tauri::State;

use crate::interface::error::CommandError;
use crate::interface::models::all_game_cache::AllGameCacheOne;
use crate::interface::module::{Modules, ModulesExt};

#[tauri::command]
pub async fn get_game_candidates(
    modules: State<'_, Arc<Modules>>,
    filepath: String,
) -> anyhow::Result<Vec<AllGameCacheOne>, CommandError> {
    let info = domain::game_matcher::extract_file_info(&filepath)
        .map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let mut queries: Vec<String> = Vec::new();
    if !info.skip_filename {
        queries.push(info.filename);
    }
    queries.push(info.parent_dir);
    let matcher = modules.game_matcher().clone();
    // 初回の索引構築で非同期ランタイムのスレッドを占有しない。
    let ids: Vec<_> = tokio::task::spawn_blocking(move || {
        matcher
            .find_candidates(&queries)
            .into_iter()
            .take(20)
            .map(|(game, _)| game.id)
            .collect()
    })
    .await
    .map_err(|error| CommandError::Anyhow(error.into()))?;
    let mut games = modules.all_game_cache_use_case().get_by_ids(ids.clone()).await?;
    // DB の取得順ではなくファイルの一致度順で表示する。
    games.sort_by_key(|game| ids.iter().position(|id| *id == game.id));
    Ok(games.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn get_game_candidates_by_name(
    modules: State<'_, Arc<Modules>>,
    game_name: String,
) -> anyhow::Result<Vec<AllGameCacheOne>, CommandError> {
    let name = game_name.trim();
    if name.is_empty() {
        return Ok(Vec::new());
    }
    Ok(modules
        .all_game_cache_use_case()
        .search_games_by_name(name)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}
