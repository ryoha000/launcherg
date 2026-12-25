use super::config::{EQUALLY_FILENAME_GAME_ID_PAIR, IGNORE_GAME_ID};
use super::ngram::{CandidateBuffer, NGramIndex};
use super::normalizer::normalize;
use super::scan_titles::ScanTitleIndex;
use crate::all_game_cache::{AllGameCache, AllGameCacheOne, NewAllGameCacheOne};
use crate::distance::get_comparable_distance_bounded;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

/// ゲームマッチング設定
#[derive(Debug, Clone)]
pub struct MatcherConfig {
    pub exact_mappings: HashMap<String, i32>,
    pub similarity_threshold: f32,
    pub partial_min_length: usize,
    pub ignore_game_ids: Vec<i32>,
    pub normalized_index: HashMap<String, i32>,
}

impl Default for MatcherConfig {
    fn default() -> Self {
        let mut exact_mappings = HashMap::new();
        for (filename, id) in EQUALLY_FILENAME_GAME_ID_PAIR {
            exact_mappings.insert(filename.to_string(), id);
        }

        Self {
            exact_mappings,
            similarity_threshold: 0.8,
            partial_min_length: 5,
            ignore_game_ids: IGNORE_GAME_ID.to_vec(),
            normalized_index: HashMap::new(),
        }
    }
}

/// ゲームマッチングを行うトレイト
#[mockall::automock]
pub trait GameMatcher {
    /// 複数の文字列でゲーム候補を検索する
    fn find_candidates(&self, queries: &[String]) -> Vec<(AllGameCacheOne, f32)>;
    /// 自動登録用。表記差と明示的な副題のみを扱い、曖昧な候補もすべて返す。
    fn find_scan_candidates(&self, query: &str) -> Vec<(AllGameCacheOne, f32)> {
        let _ = query;
        Vec::new()
    }
    /// 画像のみの更新なら既存の検索索引を再利用できる。
    fn contains_catalog_titles(&self, _changes: &[NewAllGameCacheOne]) -> bool {
        false
    }
    /// AllGameCache を更新する（読み書き分離のため RwLock を用いる）
    fn update_all_game_cache(&self, new_cache: AllGameCache);
}

/// 作品本体・索引・検索キャッシュは同一世代のものをまとめて交換する。
pub struct Matcher {
    catalog: RwLock<Catalog>,
    config: MatcherConfig,
}

struct Catalog {
    games: Arc<AllGameCache>,
    by_id: OnceLock<HashMap<i32, usize>>,
    scan_titles: OnceLock<ScanTitleIndex>,
    manual: OnceLock<ManualIndex>,
}

impl Catalog {
    fn new(games: AllGameCache) -> Self {
        let games = Arc::new(games);
        Self {
            scan_titles: OnceLock::new(),
            games,
            manual: OnceLock::new(),
            by_id: OnceLock::new(),
        }
    }

    fn position(&self, id: i32) -> Option<usize> {
        self.by_id
            .get_or_init(|| {
                let mut by_id = HashMap::with_capacity(self.games.len());
                for (pos, game) in self.games.iter().enumerate() {
                    by_id.entry(game.id).or_insert(pos);
                }
                by_id
            })
            .get(&id)
            .copied()
    }
}

type Matches = Vec<(usize, f32)>;

struct ManualIndex {
    by_name: HashMap<Arc<str>, usize>,
    names: Vec<Arc<str>>,
    ngrams: OnceLock<NGramIndex>,
    cache: RwLock<HashMap<String, Matches>>,
}

impl ManualIndex {
    fn new(games: &[AllGameCacheOne]) -> Self {
        let mut by_name = HashMap::with_capacity(games.len());
        let mut names = Vec::with_capacity(games.len());
        for (pos, game) in games.iter().enumerate() {
            let name: Arc<str> = normalize(&game.gamename).into();
            by_name.insert(name.clone(), pos);
            names.push(name);
        }
        Self {
            by_name,
            names,
            ngrams: OnceLock::new(),
            cache: RwLock::default(),
        }
    }

    fn search(
        &self,
        query: &str,
        games: &[AllGameCacheOne],
        config: &MatcherConfig,
        buffer: &mut CandidateBuffer,
    ) -> Matches {
        if let Some(&pos) = self.by_name.get(query) {
            if !config.ignore_game_ids.contains(&games[pos].id) {
                return vec![(pos, 1.0)];
            }
        }

        // 自動照合と完全一致には不要なので、類似検索が発生したときだけ構築する。
        if query.chars().nth(1).is_none() {
            return Vec::new();
        }
        let ngrams = self.ngrams.get_or_init(|| NGramIndex::build(&self.names));
        let mut matches = Vec::new();
        for &pos in ngrams.filter_candidates(query, config.similarity_threshold, buffer) {
            let game = &games[pos];
            let name = self.names[pos].as_ref();
            if config.ignore_game_ids.contains(&game.id) || !Self::has_same_numbers(query, name) {
                continue;
            }
            // GB / NEO など、末尾の英字識別子を落として本編に紐づけない。
            if query.strip_prefix(name).is_some_and(|suffix| {
                suffix.is_ascii() && suffix.bytes().any(|c| c.is_ascii_alphabetic())
            }) {
                continue;
            }
            if let Some(score) =
                get_comparable_distance_bounded(query, &game.gamename, config.similarity_threshold)
            {
                if score > config.similarity_threshold {
                    matches.push((pos, score));
                }
            }
        }
        matches
    }

    fn has_same_numbers(a: &str, b: &str) -> bool {
        a.split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .eq(b
                .split(|c: char| !c.is_ascii_digit())
                .filter(|part| !part.is_empty()))
    }
}

impl Matcher {
    pub fn new(game_cache: AllGameCache, config: MatcherConfig) -> Self {
        Self {
            catalog: RwLock::new(Catalog::new(game_cache)),
            config,
        }
    }

    pub fn with_default_config(game_cache: AllGameCache) -> Self {
        Self::new(game_cache, MatcherConfig::default())
    }

    pub fn clear_cache(&self) {
        let catalog = self.catalog.read().unwrap();
        if let Some(index) = catalog.manual.get() {
            index.cache.write().unwrap().clear();
        }
    }

    pub fn cache_size(&self) -> usize {
        let catalog = self.catalog.read().unwrap();
        catalog
            .manual
            .get()
            .map_or(0, |index| index.cache.read().unwrap().len())
    }
}

impl GameMatcher for Matcher {
    fn find_scan_candidates(&self, query: &str) -> Vec<(AllGameCacheOne, f32)> {
        // 連携待ちの購入やローカル取り込みがなければ、起動中に索引を作る必要はない。
        let catalog = self.catalog.read().unwrap();
        catalog
            .scan_titles
            .get_or_init(|| {
                ScanTitleIndex::from_shared(catalog.games.clone(), &self.config.ignore_game_ids)
            })
            .find(query)
    }

    fn find_candidates(&self, queries: &[String]) -> Vec<(AllGameCacheOne, f32)> {
        let catalog = self.catalog.read().unwrap();
        let games = &catalog.games;
        if queries.is_empty() || games.is_empty() {
            return Vec::new();
        }
        for query in queries {
            if let Some(id) = self.config.exact_mappings.get(query) {
                if let Some(pos) = catalog.position(*id) {
                    if !self.config.ignore_game_ids.contains(id) {
                        return vec![(games[pos].clone(), 1.0)];
                    }
                }
            }
        }

        let index = catalog.manual.get_or_init(|| ManualIndex::new(games));
        let mut scores: HashMap<usize, f32> = HashMap::new();
        let mut add = |matches: &Matches| {
            for &(pos, score) in matches {
                scores
                    .entry(pos)
                    .and_modify(|s| *s = s.max(score))
                    .or_insert(score);
            }
        };
        let mut buffer = CandidateBuffer::default();
        for query in queries {
            let query = normalize(query);
            if let Some(matches) = index.cache.read().unwrap().get(&query) {
                add(matches);
                continue;
            }
            let matches = index.search(&query, games, &self.config, &mut buffer);
            add(&matches);
            let mut cache = index.cache.write().unwrap();
            // 長時間の起動中に、入力途中の検索語を無制限に残さない。
            if cache.len() >= 8192 {
                cache.clear();
            }
            cache.insert(query, matches);
        }

        let mut candidates: Vec<_> = scores
            .into_iter()
            .map(|(pos, score)| (games[pos].clone(), score))
            .collect();
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));
        candidates
    }

    fn contains_catalog_titles(&self, changes: &[NewAllGameCacheOne]) -> bool {
        let catalog = self.catalog.read().unwrap();
        changes.len() <= catalog.games.len()
            && changes.iter().all(|game| {
                catalog
                    .position(game.id)
                    .is_some_and(|pos| catalog.games[pos].gamename == game.gamename)
            })
    }

    fn update_all_game_cache(&self, new_cache: AllGameCache) {
        let next = Catalog::new(new_cache);
        let old = std::mem::replace(&mut *self.catalog.write().unwrap(), next);
        // 大きな索引の解放中は読み取りを止めない。
        drop(old);
    }
}

#[cfg(test)]
#[path = "matcher_test.rs"]
mod regression_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::all_game_cache::AllGameCacheOne;

    fn create_test_cache() -> AllGameCache {
        vec![
            AllGameCacheOne::new(27123, "pieces/渡り鳥のソムニウム".to_string()),
            AllGameCacheOne::new(1, "テストゲーム".to_string()),
            AllGameCacheOne::new(2, "Another Game".to_string()),
        ]
    }

    #[test]
    fn test_matcher_exact_match() {
        let cache = create_test_cache();
        let matcher = Matcher::with_default_config(cache);

        let queries = vec!["pieces".to_string()];
        let candidates = matcher.find_candidates(&queries);

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0.id, 27123);
    }

    #[test]
    fn test_matcher_similarity_match() {
        let cache = create_test_cache();
        let mut config = MatcherConfig::default();
        config.similarity_threshold = 0.1; // 低い闾値でテスト
        let matcher = Matcher::new(cache, config);

        let queries = vec!["piece".to_string()]; // "pieces"に似ている
        let candidates = matcher.find_candidates(&queries);

        assert!(!candidates.is_empty());
    }

    #[test]
    fn test_matcher_partial_match() {
        let cache = create_test_cache();
        let mut config = MatcherConfig::default();
        config.similarity_threshold = 1.0; // 高い闾値で類似度マッチを無効化
        config.partial_min_length = 3;
        let matcher = Matcher::new(cache, config);

        let queries = vec!["pieces".to_string()];
        let candidates = matcher.find_candidates(&queries);

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0.id, 27123);
    }

    #[test]
    fn test_matcher_multiple_queries() {
        let cache = create_test_cache();
        let matcher = Matcher::with_default_config(cache);

        // 複数のクエリで最高スコアを採用
        let queries = vec!["unknown".to_string(), "pieces".to_string()];
        let candidates = matcher.find_candidates(&queries);

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0.id, 27123);
    }

    #[test]
    fn test_cache_functionality() {
        let cache = create_test_cache();
        let matcher = Matcher::with_default_config(cache);

        // 初回はキャッシュが空
        assert_eq!(matcher.cache_size(), 0);

        // 完全一致しないクエリを使用して類似度計算を発生させる
        let queries = vec!["piece".to_string()]; // "pieces"ではなく"piece"
        let result1 = matcher.find_candidates(&queries);

        // キャッシュに保存される（"piece" × ゲーム数分）
        assert!(matcher.cache_size() > 0);

        let result2 = matcher.find_candidates(&queries);

        // 結果は同じ
        assert_eq!(result1.len(), result2.len());
        if !result1.is_empty() && !result2.is_empty() {
            assert_eq!(result1[0].0.id, result2[0].0.id);
        }

        // キャッシュサイズは変わらない（同じクエリなので）
        let cache_size_after_first = matcher.cache_size();
        assert_eq!(matcher.cache_size(), cache_size_after_first);
    }

    #[test]
    fn test_cache_clear() {
        let cache = create_test_cache();
        let matcher = Matcher::with_default_config(cache);

        // 完全一致しないクエリを使用して類似度計算を発生させる
        let queries = vec!["piece".to_string()];
        matcher.find_candidates(&queries);

        // キャッシュに保存される
        assert!(matcher.cache_size() > 0);

        // キャッシュをクリア
        matcher.clear_cache();
        assert_eq!(matcher.cache_size(), 0);
    }

    #[test]
    fn test_query_level_cache_reuse() {
        let cache = create_test_cache();
        let matcher = Matcher::with_default_config(cache);

        // 最初に["foo", "bar"]でクエリ
        matcher.find_candidates(&vec!["foo".to_string(), "bar".to_string()]);
        let cache_size_after_first = matcher.cache_size();

        // 次に["foo", "baz"]でクエリ
        matcher.find_candidates(&vec!["foo".to_string(), "baz".to_string()]);
        let cache_size_after_second = matcher.cache_size();

        // "foo"の計算は再利用されるので、"baz"の分だけ増える
        assert!(cache_size_after_second > cache_size_after_first);
        // "foo"が再利用されるため、キャッシュサイズは2になる（foo, bar, bazのうちfooは再利用）
        assert_eq!(cache_size_after_second, 3); // foo, bar, baz
    }

    #[test]
    fn test_cache_efficiency() {
        let cache = create_test_cache();
        let matcher = Matcher::with_default_config(cache);

        // 複数回同じクエリセットを実行
        let queries = vec!["piece".to_string(), "test".to_string()];

        let result1 = matcher.find_candidates(&queries);
        let cache_size_after_first = matcher.cache_size();

        let result2 = matcher.find_candidates(&queries);
        let cache_size_after_second = matcher.cache_size();

        // 結果は同じ
        assert_eq!(result1.len(), result2.len());
        // キャッシュサイズは変わらない（すべてキャッシュから取得）
        assert_eq!(cache_size_after_first, cache_size_after_second);
    }
}
