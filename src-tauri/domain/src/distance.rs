pub struct Distance {
    a: Vec<char>,
    b: Vec<char>,
    m: usize,
    n: usize, // m <= n, m is a length, n is b length
}

impl Distance {
    pub fn new(a: &str, b: &str) -> Self {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let (m, n) = (a.len(), b.len());

        if m > n {
            return Distance {
                a: b,
                b: a,
                m: n,
                n: m,
            };
        }

        Distance { a, b, m, n }
    }

    pub fn onp(&self) -> usize {
        let offset: isize = (self.m as isize) + 1;
        let delta: isize = (self.n as isize) - (self.m as isize);
        let mut fp = vec![-1; self.m + self.n + 3];

        let mut p: isize = 0;
        loop {
            // -p <= k <= delta - 1
            for k in (-p)..=(delta - 1) {
                fp[(k + offset) as usize] = self.snake(
                    k,
                    (fp[(k - 1 + offset) as usize] + 1).max(fp[(k + 1 + offset) as usize]),
                );
            }
            // delta + 1 <= k <= delta + p
            for k in ((delta + 1)..=(delta + p)).rev() {
                fp[(k + offset) as usize] = self.snake(
                    k,
                    (fp[(k - 1 + offset) as usize] + 1).max(fp[(k + 1 + offset) as usize]),
                );
            }
            // delta == k
            fp[(delta + offset) as usize] = self.snake(
                delta,
                (fp[(delta - 1 + offset) as usize] + 1).max(fp[(delta + 1 + offset) as usize]),
            );
            if fp[(delta + offset) as usize] == (self.n as isize) {
                return (delta + 2 * p) as usize;
            }
            p += 1;
        }
    }

    fn snake(&self, k: isize, y: isize) -> isize {
        let mut x = y - k;
        let mut y = y;
        while x < self.m as isize && y < self.n as isize && self.a[x as usize] == self.b[y as usize]
        {
            x += 1;
            y += 1;
        }
        y
    }

    /// 上限距離を与えて早期終了する ONP。
    /// 最小編集距離が `max_distance` を超えることが確定したら None を返す。
    pub fn onp_bounded(&self, max_distance: usize) -> Option<usize> {
        let offset: isize = (self.m as isize) + 1;
        let delta: isize = (self.n as isize) - (self.m as isize);
        // 事前に長さ差で到達不能を判定
        if (delta as usize) > max_distance {
            return None;
        }
        let mut fp = vec![-1; self.m + self.n + 3];

        let mut p: isize = 0;
        loop {
            let d_now = (delta + 2 * p) as isize;
            if d_now as usize > max_distance {
                return None;
            }

            for k in (-p)..=(delta - 1) {
                fp[(k + offset) as usize] = self.snake(
                    k,
                    (fp[(k - 1 + offset) as usize] + 1).max(fp[(k + 1 + offset) as usize]),
                );
            }
            for k in ((delta + 1)..=(delta + p)).rev() {
                fp[(k + offset) as usize] = self.snake(
                    k,
                    (fp[(k - 1 + offset) as usize] + 1).max(fp[(k + 1 + offset) as usize]),
                );
            }
            fp[(delta + offset) as usize] = self.snake(
                delta,
                (fp[(delta - 1 + offset) as usize] + 1).max(fp[(delta + 1 + offset) as usize]),
            );
            if fp[(delta + offset) as usize] == (self.n as isize) {
                return Some(d_now as usize);
            }
            p += 1;
        }
    }
}

pub fn get_comparable_distance(a: &str, b: &str) -> f32 {
    let distance = Distance::new(a, b);
    // 編集距離と同じ文字単位で正規化する（UTF-8 のバイト数ではない）。
    let max_len = distance.n;
    if max_len == 0 {
        return 1.0;
    }
    let distance_value = distance.onp();

    1.0 - (distance_value as f32 / max_len as f32)
}

/// 閾値を用いた上限付きスコア。到達不可能なら None。
pub fn get_comparable_distance_bounded(a: &str, b: &str, min_similarity: f32) -> Option<f32> {
    let distance = Distance::new(a, b);
    let max_len = distance.n;
    if max_len == 0 {
        return Some(1.0);
    }

    let d = distance.onp_bounded(distance_limit(max_len, min_similarity))?;
    let score = 1.0 - (d as f32 / max_len as f32);
    Some(score)
}

/// 同じ検索語と多数の作品名を比較する。正のスコアが同じときは先頭の候補を返す。
pub fn nearest_index<'a>(
    query: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<(usize, f32)> {
    let length = query.chars().count();
    let mut positions = std::collections::HashMap::<char, u128>::new();
    if length <= u128::BITS as usize {
        for (pos, ch) in query.chars().enumerate() {
            *positions.entry(ch).or_default() |= 1u128 << pos;
        }
    }

    let mut best = 0.0f32;
    let mut winner = None;
    for (index, name) in candidates.into_iter().enumerate() {
        if query == name {
            return Some((index, 1.0));
        }
        let size = name.chars().count();
        let max_len = length.max(size);
        // 浮動小数点の丸めによる境界の取りこぼしを避け、最後は実際のスコアを比較する。
        let limit = ((1.0 - best) * max_len as f32).ceil() as usize;
        if length.abs_diff(size) > limit {
            continue;
        }
        let distance = if length <= u128::BITS as usize {
            // ビット並列 LCS。各行で最長共通部分列の長さが増える位置だけを記録する。
            // 挿入・削除の距離は両文字数の合計から共通部分の文字数を2回引いた値。
            let mut row = 0u128;
            for ch in name.chars() {
                let matches = row | positions.get(&ch).copied().unwrap_or(0);
                row = matches & !matches.wrapping_sub((row << 1) | 1);
            }
            length + size - 2 * row.count_ones() as usize
        } else {
            let Some(d) = Distance::new(query, name).onp_bounded(limit) else {
                continue;
            };
            d
        };
        let score = 1.0 - distance as f32 / max_len as f32;
        if score > best {
            best = score;
            winner = Some((index, score));
        }
    }
    winner
}

/// s = 1 - d/max_len > min_similarity を満たす整数 d の最大値。
pub(crate) fn distance_limit(max_len: usize, min_similarity: f32) -> usize {
    let raw = (1.0 - min_similarity) * max_len as f32;
    let d = raw.floor() as usize;
    if (raw - d as f32).abs() < 1e-6 {
        d.saturating_sub(1)
    } else {
        d
    }
}

#[cfg(test)]
#[path = "distance_test.rs"]
mod distance_test;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_onp() {
        let cases = vec![("abc", "abcdef", 3), ("abc", "ab", 1), ("abc", "abc", 0)];

        for (a, b, expected) in cases {
            let distance = Distance::new(a, b);
            let result = distance.onp();
            assert_eq!(result, expected, "Failed on values a:{}, b:{}", a, b);
        }
    }
}
