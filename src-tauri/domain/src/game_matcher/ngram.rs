use crate::distance::distance_limit;
use std::collections::HashMap;

pub type BigramKey = u64;

#[inline]
pub fn encode_bigram(a: char, b: char) -> BigramKey {
    ((a as u64) << 32) | (b as u64)
}

fn bigrams(text: &str) -> impl Iterator<Item = BigramKey> + '_ {
    text.chars()
        .zip(text.chars().skip(1))
        .map(|(a, b)| encode_bigram(a, b))
}

/// カタログ上の位置を使い、候補ごとの ID 検索を省く。
pub(super) struct NGramIndex {
    postings: HashMap<BigramKey, Vec<usize>>,
    lengths: Vec<usize>,
}

/// 検索バッチ内でカウンタを再利用する。触れた位置だけを毎回リセットする。
#[derive(Default)]
pub(super) struct CandidateBuffer {
    grams: Vec<BigramKey>,
    counts: Vec<usize>,
    touched: Vec<usize>,
}

impl NGramIndex {
    pub(super) fn build(names: &[impl AsRef<str>]) -> Self {
        let mut postings: HashMap<BigramKey, Vec<usize>> = HashMap::new();
        let mut lengths = Vec::with_capacity(names.len());
        for (position, name) in names.iter().enumerate() {
            let name = name.as_ref();
            lengths.push(name.chars().count());
            for key in bigrams(name) {
                // 位置の昇順で構築するため、同一作品内の重複は末尾だけで判別できる。
                let entries = postings.entry(key).or_default();
                if entries.last() != Some(&position) {
                    entries.push(position);
                }
            }
        }
        Self { postings, lengths }
    }

    pub(super) fn filter_candidates<'a>(
        &self,
        query: &str,
        min_similarity: f32,
        buffer: &'a mut CandidateBuffer,
    ) -> &'a [usize] {
        let CandidateBuffer {
            grams,
            counts,
            touched,
        } = buffer;
        grams.clear();
        grams.extend(bigrams(query));
        grams.sort_unstable();
        grams.dedup();

        counts.resize(self.lengths.len(), 0);
        touched.clear();
        for gram in grams.iter() {
            if let Some(positions) = self.postings.get(gram) {
                for &position in positions {
                    let count = &mut counts[position];
                    if *count == 0 {
                        touched.push(position);
                    }
                    *count += 1;
                }
            }
        }

        let query_len = query.chars().count();
        touched.retain(|&position| {
            let overlap = std::mem::take(&mut counts[position]);
            let length = self.lengths[position];
            let limit = distance_limit(query_len.max(length), min_similarity);
            let threshold = grams
                .len()
                .min(length.saturating_sub(1))
                .saturating_sub(limit.saturating_mul(2));
            overlap >= threshold
        });
        touched
    }
}

#[cfg(test)]
#[path = "ngram_test.rs"]
mod tests;
