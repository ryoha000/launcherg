use super::*;
use Focus::*;

#[test]
fn recorded_端末での中断と日付の境界を扱う() {
    let t = Local
        .with_ymd_and_hms(2026, 1, 2, 0, 0, 0)
        .unwrap()
        .timestamp();
    for (intervals, expected) in [
        (vec![(t - 10, t + 19)], Some(vec![])),
        (vec![(t - 10, t + 20)], Some(vec![10, 20])),
        (vec![(t - 50, t - 10), (t + 30, t + 40)], Some(vec![40, 10])),
        (vec![(t - 10, t + 30), (t + 20, t + 60)], None),
        (vec![(t, t + 301)], None),
        (vec![(t + 10, t)], None),
    ] {
        let result = PlayClock::recorded(intervals, t).map(|clock| {
            clock
                .days()
                .into_iter()
                .map(|d| d.seconds)
                .collect::<Vec<_>>()
        });
        assert_eq!(result, expected);
    }
}

#[test]
fn observe_離席とスリープと短い起動を区別する() {
    struct Case {
        samples: Vec<(i64, Focus)>,
        expected: i64,
    }
    let start = Local
        .with_ymd_and_hms(2026, 1, 2, 10, 0, 0)
        .unwrap()
        .timestamp();
    for case in [
        Case {
            samples: vec![(29, Playing)],
            expected: 0,
        },
        Case {
            samples: vec![(30, Playing), (120, Away), (30, Playing)],
            expected: 180,
        },
        Case {
            samples: vec![(30, Playing), (121, Away), (30, Playing)],
            expected: 60,
        },
        Case {
            samples: vec![(30, Playing), (30, Paused), (30, Playing)],
            expected: 60,
        },
        Case {
            samples: vec![(30, Playing), (60, Away)],
            expected: 30,
        },
    ] {
        let mut clock = PlayClock::default();
        let mut t = start;
        for (seconds, state) in case.samples {
            for _ in 0..seconds {
                clock.observe(t, state, false);
                t += 1;
            }
        }
        clock.observe(t, Paused, false);
        clock.observe(t + 3600, Playing, true);
        assert_eq!(
            clock.days().iter().map(|d| d.seconds).sum::<i64>(),
            case.expected
        );
    }
}

#[test]
fn days_月境界で分けても起動全体の長さで判定する() {
    let mut clock = PlayClock::default();
    let start = Local
        .with_ymd_and_hms(2026, 12, 31, 23, 59, 40)
        .unwrap()
        .timestamp();
    for n in 0..=40 {
        clock.observe(start + n, Playing, false)
    }
    let days = clock.days();
    assert_eq!(days[0].seconds, 20);
    assert_eq!(days[1].seconds, 20);
    assert_eq!(days[1].date, "2027-01-01");
}
