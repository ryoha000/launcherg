use super::normalize;
use crate::all_game_cache::{AllGameCache, AllGameCacheOne};
use std::collections::HashMap;

/// 記号や空白の表記差だけを吸収する。数字・追加の語は削らない。
fn key(value: &str) -> String {
    normalize(value)
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '+' | '×' | '&' | '#' | '%'))
        .collect()
}

/// カタログ未収録の続編・追加版らしい表記を、他の根拠で上書きしない。
pub fn has_conflicting_title_variant(observed: &str, title: &str) -> bool {
    let observed = key(observed);
    let title = key(title);
    if title.chars().count() < 4 || observed == title {
        return false;
    }
    if observed
        .strip_prefix(&title)
        .is_some_and(|suffix| !suffix.is_empty())
    {
        return true;
    }
    let without_numbers = |value: &str| {
        value
            .chars()
            .filter(|ch| !ch.is_ascii_digit())
            .collect::<String>()
    };
    without_numbers(&observed) == without_numbers(&title)
}

pub(super) struct ScanTitleIndex(HashMap<String, Vec<(AllGameCacheOne, f32)>>);

impl ScanTitleIndex {
    pub(super) fn new(catalog: &AllGameCache, ignored: &[i32]) -> Self {
        let mut index: HashMap<String, Vec<(AllGameCacheOne, f32)>> = HashMap::new();
        for game in catalog.iter().filter(|game| !ignored.contains(&game.id)) {
            let full = key(&game.gamename);
            if full.is_empty() {
                continue;
            }
            index
                .entry(full.clone())
                .or_default()
                .push((game.clone(), 1.0));
            // 明示的な副題だけを省略可能とする。同じ主題の別作品も全件保持。
            if let Some((main, _)) = game
                .gamename
                .split_once(['～', '〜', '―', '—', '/'])
                .or_else(|| game.gamename.split_once(" -"))
            {
                let main = key(main);
                if main != full && main.chars().count() >= 4 {
                    index.entry(main).or_default().push((game.clone(), 0.95));
                }
            }
        }
        Self(index)
    }

    pub(super) fn find(&self, query: &str) -> Vec<(AllGameCacheOne, f32)> {
        self.0.get(&key(query)).cloned().unwrap_or_default()
    }
}
