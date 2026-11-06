use super::*;

#[test]
fn get_comparable_distance_文字数で類似度を計算する() {
    struct Case {
        a: &'static str,
        b: &'static str,
        expected: f32,
    }
    let cases = [
        Case {
            a: "abcde",
            b: "abcdef",
            expected: 5.0 / 6.0,
        },
        Case {
            a: "あいうえお",
            b: "あいうえおか",
            expected: 5.0 / 6.0,
        },
        Case {
            a: "gameあ",
            b: "gameあい",
            expected: 5.0 / 6.0,
        },
        Case {
            a: "みるくふぁくとりー",
            b: "みるくりーむ",
            expected: 4.0 / 9.0,
        },
        Case {
            a: "同じ作品",
            b: "同じ作品",
            expected: 1.0,
        },
        Case {
            a: "",
            b: "",
            expected: 1.0,
        },
        Case {
            a: "",
            b: "作品",
            expected: 0.0,
        },
    ];

    for case in cases {
        for (a, b) in [(case.a, case.b), (case.b, case.a)] {
            let actual = get_comparable_distance(a, b);
            assert!(
                (actual - case.expected).abs() < 1e-6,
                "{a:?}, {b:?}: {actual}"
            );
        }
    }
}

#[test]
fn get_comparable_distance_bounded_日本語にも同じ閾値を適用する() {
    struct Case {
        a: &'static str,
        b: &'static str,
        threshold: f32,
        expected: Option<f32>,
    }
    let cases = [
        Case {
            a: "abcde",
            b: "abcdef",
            threshold: 0.8,
            expected: Some(5.0 / 6.0),
        },
        Case {
            a: "あいうえお",
            b: "あいうえおか",
            threshold: 0.8,
            expected: Some(5.0 / 6.0),
        },
        Case {
            a: "みるくふぁくとりー",
            b: "みるくりーむ",
            threshold: 0.8,
            expected: None,
        },
        Case {
            a: "あいうえ",
            b: "あいうえお",
            threshold: 0.8,
            expected: None,
        },
        Case {
            a: "同じ作品",
            b: "同じ作品",
            threshold: 0.8,
            expected: Some(1.0),
        },
        Case {
            a: "",
            b: "",
            threshold: 0.8,
            expected: Some(1.0),
        },
        Case {
            a: "",
            b: "作品",
            threshold: 0.8,
            expected: None,
        },
    ];

    for case in cases {
        for (a, b) in [(case.a, case.b), (case.b, case.a)] {
            let actual = get_comparable_distance_bounded(a, b, case.threshold);
            match (actual, case.expected) {
                (Some(actual), Some(expected)) => {
                    assert!((actual - expected).abs() < 1e-6, "{a:?}, {b:?}: {actual}")
                }
                (None, None) => {}
                _ => panic!("{a:?}, {b:?}: {actual:?}, expected {:?}", case.expected),
            }
        }
    }
}
