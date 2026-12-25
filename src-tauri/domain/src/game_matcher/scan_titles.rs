use super::normalize;
use crate::all_game_cache::{AllGameCache, AllGameCacheOne};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub type TitleCandidates = Vec<(AllGameCacheOne, f32)>;

pub struct RankedTitles {
    pub catalog: Vec<AllGameCacheOne>,
    pub agreeing_ids: usize,
    pub max_score: f32,
}

impl RankedTitles {
    pub fn unique_match(&self) -> Option<&AllGameCacheOne> {
        if self.agreeing_ids == 1 {
            self.catalog.first()
        } else {
            None
        }
    }
}

/// 複数の手掛かりで最も強い一致を求める。購入一覧の正式名は一つの手掛かりとして渡す。
pub fn rank_scan_titles(
    found: &[(u8, TitleCandidates)],
    prefer: impl Fn(i32) -> bool,
) -> RankedTitles {
    let max_score = found
        .iter()
        .flat_map(|(_, matches)| matches.iter().map(|(_, score)| *score))
        .fold(0.0f32, f32::max);
    // 完全一致を優先し、版の省略候補があるだけでは通常版の一致を拒否しない。
    let threshold = max_score;
    let mut intersection: Option<HashSet<i32>> = None;
    let mut games = HashMap::new();
    for (source, matches) in found {
        // 弱い候補しかない情報源は対抗票にしない。
        let mut ids = HashSet::new();
        for (game, score) in matches {
            if *score >= threshold {
                ids.insert(game.id);
                let entry = games.entry(game.id).or_insert((game, 0u8));
                entry.0 = game;
                entry.1 |= source;
            }
        }
        if ids.is_empty() {
            continue;
        }
        if let Some(common) = &mut intersection {
            common.retain(|id| ids.contains(id));
        } else {
            intersection = Some(ids);
        }
    }
    let ids = intersection.unwrap_or_default();
    let mut catalog: Vec<_> = games
        .into_values()
        .filter(|(game, _)| ids.is_empty() || ids.contains(&game.id))
        .collect();
    // 比較のたびに全候補を走査せず、集計済みの情報源を使う。
    let rank = |bits: u8| {
        (
            bits.count_ones(),
            bits & 16 != 0,
            bits & 4 != 0,
            bits & 2 != 0,
            bits & 8 != 0,
        )
    };
    catalog.sort_unstable_by(|(a, a_sources), (b, b_sources)| {
        prefer(b.id)
            .cmp(&prefer(a.id))
            .then_with(|| rank(*b_sources).cmp(&rank(*a_sources)))
            .then_with(|| a.id.cmp(&b.id))
    });
    RankedTitles {
        catalog: catalog.into_iter().map(|(game, _)| game.clone()).collect(),
        agreeing_ids: ids.len(),
        max_score,
    }
}

pub fn resolve_purchase_title(matches: TitleCandidates) -> Option<i32> {
    // 入力元が購入タイトル1つなら、最高得点の作品IDが一意かを見るだけでよい。
    let best = matches
        .iter()
        .map(|(_, score)| *score)
        .fold(0.0f32, f32::max);
    let mut ids = matches
        .iter()
        .filter(|(_, score)| *score >= best)
        .map(|(game, _)| game.id);
    let first = ids.next()?;
    ids.all(|id| id == first).then_some(first)
}

/// 記号や空白の表記差だけを吸収する。数字・追加の語は削らない。
fn key(value: &str) -> String {
    comparison_key(value, false)
}

fn masked_key(value: &str) -> String {
    comparison_key(value, true)
}

fn comparison_key(value: &str, keep_masks: bool) -> String {
    let mut result = normalize(strip_annotations(value, |_| {}));
    result.retain(|c| {
        c.is_alphanumeric()
            || matches!(c, '+' | '&' | '#' | '%')
            || (keep_masks && matches!(c, '●' | '○'))
    });
    result
}

fn masked_key_matches(left: &str, right: &str) -> bool {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    if left_chars.len() != right_chars.len() || left_chars.len() < 4 {
        return false;
    }
    let mut has_mask = false;
    for (l, r) in left_chars.iter().zip(right_chars.iter()) {
        if *l == *r {
            continue;
        }
        if matches!(l, '●' | '○') || matches!(r, '●' | '○') {
            has_mask = true;
            continue;
        }
        return false;
    }
    has_mask
}

fn explicit_subtitle(value: &str) -> Option<(&str, &str)> {
    value
        .split_once(['～', '〜', '―', '—', '−', '/'])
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
        "体験版",
        "パッチ",
        "アペンド",
        "追加コンテンツ",
    ]
    .iter()
    .any(|word| subtitle.contains(word))
}

fn starts_with_installment(subtitle: &str) -> bool {
    let first = subtitle
        .trim_start()
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("");
    first.starts_with(char::is_numeric)
        || matches!(
            first.to_ascii_uppercase().as_str(),
            "II" | "III" | "IV" | "V" | "VI" | "VII" | "VIII" | "IX" | "X"
        )
}

/// 正式名の一致を優先し、伏字や明示的な副題の省略・短縮も同一候補として扱う。
pub fn registration_title_score(left: &str, right: &str) -> u8 {
    let left_key = key(left);
    let right_key = key(right);
    if left_key.is_empty() || right_key.is_empty() {
        return 0;
    }
    if left_key == right_key
        || ((left.contains(['●', '○']) || right.contains(['●', '○']))
            && masked_key_matches(&masked_key(left), &masked_key(right)))
    {
        return 2;
    }
    let valid_subtitle = |subtitle: &str| {
        !is_edition_subtitle(subtitle)
            && !subtitle.trim().is_empty()
            && !starts_with_installment(subtitle)
    };
    let matches_main = |full_title: &str, other_key: &str| {
        explicit_subtitle(full_title).is_some_and(|(main, subtitle)| {
            other_key.chars().count() >= 4 && key(main) == other_key && valid_subtitle(subtitle)
        })
    };
    let matches_both_mains = || {
        explicit_subtitle(left)
            .zip(explicit_subtitle(right))
            .is_some_and(|((left_main, left_sub), (right_main, right_sub))| {
                let left_main_key = key(left_main);
                let right_main_key = key(right_main);
                if left_main_key.chars().count() < 4
                    || left_main_key != right_main_key
                    || !valid_subtitle(left_sub)
                    || !valid_subtitle(right_sub)
                {
                    return false;
                }
                let left_sub_key = key(left_sub);
                let right_sub_key = key(right_sub);
                let (shorter, longer) = if left_sub_key.len() <= right_sub_key.len() {
                    (&left_sub_key, &right_sub_key)
                } else {
                    (&right_sub_key, &left_sub_key)
                };
                shorter.chars().count() >= 4 && longer.contains(shorter.as_str())
            })
    };
    u8::from(
        matches_main(left, &right_key) || matches_main(right, &left_key) || matches_both_mains(),
    )
}

/// インストール状態・配布媒体だけを分離する。続編番号や未知の付記は残す。
pub fn split_installation_annotations(value: &str) -> (String, Vec<String>) {
    let mut attributes = Vec::new();
    let title = strip_annotations(value, |note| attributes.push(note.to_owned()));
    (title.to_owned(), attributes)
}

fn strip_annotations(value: &str, mut add: impl FnMut(&str)) -> &str {
    let mut title = value.trim();
    loop {
        let patch = title
            .strip_suffix(')')
            .and_then(|s| s.rsplit_once('('))
            .or_else(|| title.strip_suffix('）').and_then(|s| s.rsplit_once('（')));
        if let Some((base, note)) = patch {
            if note.starts_with("修正パッチ") && note.ends_with("適用済み") {
                add(note);
                title = base.trim();
                continue;
            }
        }
        // DMM の『ゲーム本編データ・サントラデータ』など、本編を含む配布内容の付記を分離する。
        if let Some((base, note)) = title.strip_suffix('』').and_then(|s| s.rsplit_once('『')) {
            if note.contains("ゲーム本編") && !base.trim().is_empty() {
                add(note);
                title = base.trim();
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
                add(suffix);
                title = base.trim();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    if let Some((base, suffix)) = title.rsplit_once(' ') {
        if suffix
            .get(..3)
            .is_some_and(|v| v.eq_ignore_ascii_case("ver"))
        {
            let version = &suffix[3..];
            if version.bytes().any(|c| c.is_ascii_digit())
                && version.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            {
                add(suffix);
                title = base.trim_end();
            }
        }
    }
    title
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

pub struct ScanTitleIndex {
    catalog: Arc<AllGameCache>,
    titles: HashMap<String, Vec<(usize, f32)>>,
}

impl ScanTitleIndex {
    pub fn new(catalog: &AllGameCache, ignored: &[i32]) -> Self {
        Self::from_shared(Arc::new(catalog.clone()), ignored)
    }

    pub fn from_shared(catalog: Arc<AllGameCache>, ignored: &[i32]) -> Self {
        let mut index: HashMap<String, Vec<(usize, f32)>> = HashMap::with_capacity(catalog.len());
        for (pos, game) in catalog
            .iter()
            .enumerate()
            .filter(|(_, game)| !ignored.contains(&game.id))
        {
            let full = key(&game.gamename);
            if full.is_empty() {
                continue;
            }
            // カタログに明記された英語別名だけを採用。翻訳・略称は生成しない。
            if let Some((_, alias)) = game.gamename.split_once(['(', '（']) {
                if let Some(alias) = alias.strip_suffix([')', '）']) {
                    let lower = alias.to_ascii_lowercase();
                    if alias.bytes().any(|c| c.is_ascii_alphabetic())
                        && alias.is_ascii()
                        && ![
                            "steam", "dmm", "dlsite", "windows", "pc", "android", "ios", "mac",
                            "switch", "ps4", "ps5", "vita", "dvd", "cd",
                        ]
                        .contains(&lower.trim())
                        && !["edition", "ver", "version", "patch"]
                            .iter()
                            .any(|word| lower.contains(word))
                    {
                        index.entry(key(alias)).or_default().push((pos, 1.0));
                    }
                }
            }
            // 区切りの弱い副題は候補提示だけに使い、正式名とは数えない。
            if let Some((main, rest)) = game.gamename.split_once([' ', '　']) {
                let main = key(main);
                if main != full
                    && main.chars().count() >= 8
                    && !starts_with_installment(rest.trim_start_matches([' ', '-', '～', '〜']))
                {
                    index.entry(main).or_default().push((pos, 0.9));
                }
            }
            // 明示的な副題だけを省略可能とする。同じ主題の別作品も全件保持。
            if let Some((main, subtitle)) = explicit_subtitle(&game.gamename) {
                let main = key(main);
                if main != full && main.chars().count() >= 4 && !starts_with_installment(subtitle) {
                    let edition = is_edition_subtitle(subtitle);
                    index
                        .entry(main)
                        .or_default()
                        .push((pos, if edition { 0.99 } else { 0.95 }));
                }
            }
            index.entry(full).or_default().push((pos, 1.0));
        }
        Self {
            catalog,
            titles: index,
        }
    }

    pub fn find(&self, query: &str) -> Vec<(AllGameCacheOne, f32)> {
        let mut matches = self.titles.get(&key(query)).cloned().unwrap_or_default();
        // 入力側だけに副題がある場合も、ローカル登録と同じ作品名判定で照合する。
        if let Some((main, _)) = explicit_subtitle(query) {
            if let Some(candidates) = self.titles.get(&key(main)) {
                for &(pos, _) in candidates {
                    if registration_title_score(query, &self.catalog[pos].gamename) == 1 {
                        matches.push((pos, 0.95));
                    }
                }
            }
        }
        matches.sort_by(|a, b| {
            self.catalog[a.0]
                .id
                .cmp(&self.catalog[b.0].id)
                .then_with(|| b.1.total_cmp(&a.1))
        });
        matches.dedup_by_key(|(pos, _)| self.catalog[*pos].id);
        matches
            .into_iter()
            .map(|(pos, score)| (self.catalog[pos].clone(), score))
            .collect()
    }
}

#[cfg(test)]
#[path = "scan_titles_test.rs"]
mod tests;
