use super::*;
use std::collections::HashSet;

#[test]
fn filter_candidates_同じ作業領域で繰り返しても各作品の共通二文字を一度だけ数える() {
    struct Case {
        query: &'static str,
        threshold: f32,
    }
    let names = [
        "あいうえお",
        "あいあいあいう",
        "あい",
        "あいうえか",
        "",
        "あ",
        "😀🍇😀🍇",
        "あいうえお",
    ];
    let index = NGramIndex::build(&names);
    let mut buffer = CandidateBuffer::default();
    let cases = [
        Case {
            query: "あいうえお",
            threshold: 0.8,
        },
        Case {
            query: "あいあいあいう",
            threshold: 0.9,
        },
        Case {
            query: "😀🍇😀🍇",
            threshold: 0.1,
        },
        Case {
            query: "",
            threshold: 0.5,
        },
        Case {
            query: "あ",
            threshold: 0.1,
        },
        Case {
            query: "英数字",
            threshold: 0.8,
        },
        Case {
            query: "あいうえお",
            threshold: 0.1,
        },
    ];
    for case in cases {
        let pairs: HashSet<_> = bigrams(case.query).collect();
        let expected: Vec<_> = names
            .iter()
            .enumerate()
            .filter_map(|(pos, name)| {
                let other: HashSet<_> = bigrams(name).collect();
                let overlap = other.intersection(&pairs).count();
                let len = name.chars().count();
                let limit = distance_limit(case.query.chars().count().max(len), case.threshold);
                let required = pairs
                    .len()
                    .min(len.saturating_sub(1))
                    .saturating_sub(2 * limit);
                (overlap > 0 && overlap >= required).then_some(pos)
            })
            .collect();

        let mut actual = index
            .filter_candidates(case.query, case.threshold, &mut buffer)
            .to_vec();
        actual.sort_unstable();

        assert_eq!(actual, expected, "{}", case.query);
    }
}
