use super::normalize;
use crate::all_game_cache::{AllGameCache, AllGameCacheOne};
use std::collections::HashMap;

/// 記号や空白の表記差だけを吸収する。数字・追加の語は削らない。
fn key(value: &str) -> String {
    normalize(&split_installation_annotations(value).0)
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '+' | '&' | '#' | '%'))
        .collect()
}

fn explicit_subtitle(value: &str) -> Option<(&str, &str)> {
    value
        .split_once(['～', '〜', '―', '—', '/'])
        .or_else(|| value.split_once(" -"))
}

fn is_edition_subtitle(subtitle: &str) -> bool {
    let subtitle = subtitle.to_lowercase();
    [
        "edition",
        "完全版",
        "普及版",
        "リマスター",
        "remaster",
        "リメイク",
    ]
    .iter()
    .any(|word| subtitle.contains(word))
}

/// 正式名の一致を優先し、明示的な副題の省略も同一候補として扱う。
pub fn registration_title_score(left: &str, right: &str) -> u8 {
    let left_key = key(left);
    let right_key = key(right);
    if left_key.is_empty() || right_key.is_empty() {
        return 0;
    }
    if left_key == right_key {
        return 2;
    }
    let matches_main = |full_title: &str, other_key: &str| {
        explicit_subtitle(full_title).is_some_and(|(main, subtitle)| {
            other_key.chars().count() >= 4
                && key(main) == other_key
                && !is_edition_subtitle(subtitle)
                && subtitle.trim_start().starts_with(|c: char| !c.is_numeric())
        })
    };
    u8::from(matches_main(left, &right_key) || matches_main(right, &left_key))
}

/// インストール状態・配布媒体だけを分離する。続編番号や未知の付記は残す。
pub fn split_installation_annotations(value: &str) -> (String, Vec<String>) {
    let mut title = value.trim().to_owned();
    let mut attributes = Vec::new();
    loop {
        let patch = title
            .strip_suffix(')')
            .and_then(|s| s.rsplit_once('('))
            .or_else(|| title.strip_suffix('）').and_then(|s| s.rsplit_once('（')));
        if let Some((base, note)) = patch {
            if note.starts_with("修正パッチ") && note.ends_with("適用済み") {
                attributes.push(note.to_owned());
                title = base.trim().to_owned();
                continue;
            }
        }
        let mut changed = false;
        for suffix in [
            "アペンド適用済み",
            "ダウンロード版",
            "DL版データ",
            "DL版",
            "PC版",
        ] {
            if let Some(base) = title.strip_suffix(suffix) {
                attributes.push(suffix.to_owned());
                title = base.trim().to_owned();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    let lower = title.to_lowercase();
    if let Some(pos) = lower.rfind(" ver") {
        let version = &lower[pos + 4..];
        if version.chars().any(|c| c.is_ascii_digit())
            && version.chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            attributes.push(title[pos + 1..].to_owned());
            title.truncate(pos);
        }
    }
    (title.trim().to_owned(), attributes)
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
            // カタログに明記された英語別名だけを採用。翻訳・略称は生成しない。
            if let Some((_, alias)) = game.gamename.split_once(['(', '（']) {
                if let Some(alias) = alias.strip_suffix([')', '）']) {
                    if alias.chars().any(|c| c.is_ascii_alphabetic())
                        && alias.chars().all(|c| c.is_ascii())
                        && ![
                            "steam", "dmm", "dlsite", "windows", "pc", "android", "ios", "mac",
                            "switch", "ps4", "ps5", "vita", "dvd", "cd",
                        ]
                        .contains(&alias.trim().to_lowercase().as_str())
                        && !["edition", "ver", "version", "patch"]
                            .iter()
                            .any(|word| alias.to_lowercase().contains(word))
                    {
                        index
                            .entry(key(alias))
                            .or_default()
                            .push((game.clone(), 1.0));
                    }
                }
            }
            // 区切りの弱い副題は候補提示だけに使い、正式名とは数えない。
            if let Some((main, _)) = game.gamename.split_once([' ', '　']) {
                let main = key(main);
                if main != full && main.chars().count() >= 8 {
                    index.entry(main).or_default().push((game.clone(), 0.9));
                }
            }
            // 明示的な副題だけを省略可能とする。同じ主題の別作品も全件保持。
            if let Some((main, subtitle)) = explicit_subtitle(&game.gamename) {
                let main = key(main);
                if main != full && main.chars().count() >= 4 {
                    let edition = is_edition_subtitle(subtitle);
                    index
                        .entry(main)
                        .or_default()
                        .push((game.clone(), if edition { 0.99 } else { 0.95 }));
                }
            }
        }
        Self(index)
    }

    pub(super) fn find(&self, query: &str) -> Vec<(AllGameCacheOne, f32)> {
        let mut matches = self.0.get(&key(query)).cloned().unwrap_or_default();
        matches.sort_by(|a, b| a.0.id.cmp(&b.0.id).then_with(|| b.1.total_cmp(&a.1)));
        matches.dedup_by_key(|(game, _)| game.id);
        matches
    }
}

#[cfg(test)]
#[path = "scan_titles_test.rs"]
mod tests;
