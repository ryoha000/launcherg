//! 1回の起動のうち、実際にプレイした区間だけを残す。
use chrono::{Local, TimeZone};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Playing,
    Away,
    Paused,
}

#[derive(Default)]
pub struct PlayClock {
    last: Option<(i64, Focus)>,
    away_since: Option<i64>,
    intervals: Vec<(i64, i64)>,
}

#[derive(Debug, PartialEq)]
pub struct PlayDay {
    pub date: String,
    pub first: i64,
    pub last: i64,
    pub seconds: i64,
}

impl PlayClock {
    /// Android reports foreground intervals in Unix seconds. Apply the same
    /// minimum duration and day boundary rules as the Windows tracker.
    pub fn recorded(intervals: Vec<(i64, i64)>, now: i64) -> Option<Self> {
        if intervals.is_empty() || intervals.len() > 2048 {
            return None;
        }
        let mut clock = Self::default();
        let mut previous = 1_000_000_000;
        for (start, end) in intervals {
            if start < previous || end <= start || end > now + 300 || end - start > 7 * 86400 {
                return None;
            }
            clock.add(start, end);
            previous = end;
        }
        Some(clock)
    }

    // 呼び出し間隔が開いた場合はスリープや時計変更をまたいで補完しない。
    pub fn observe(&mut self, now: i64, focus: Focus, interrupted: bool) {
        let Some((prev, old)) = self.last.replace((now, focus)) else {
            return;
        };
        if interrupted || !(0..=5).contains(&(now - prev)) {
            self.away_since = None;
            return;
        }
        if old == Focus::Playing {
            self.add(prev, now);
            if focus == Focus::Away {
                self.away_since = Some(now);
            }
        }
        match focus {
            Focus::Playing => {
                if let Some(from) = self.away_since.take() {
                    if (0..=120).contains(&(now - from)) {
                        self.add(from, now);
                    }
                }
            }
            Focus::Paused => self.away_since = None,
            Focus::Away => {}
        }
    }

    fn add(&mut self, from: i64, to: i64) {
        if to <= from {
            return;
        }
        if let Some((_, end)) = self.intervals.last_mut() {
            if *end == from {
                *end = to;
                return;
            }
        }
        self.intervals.push((from, to));
    }

    pub fn days(&self) -> Vec<PlayDay> {
        let mut days = BTreeMap::new();
        let mut total = 0;
        for &(mut start, end) in &self.intervals {
            while start < end {
                let dt = Local.timestamp_opt(start, 0).single().unwrap();
                let date = dt.date_naive();
                let midnight = date.succ_opt().unwrap().and_hms_opt(0, 0, 0).unwrap();
                let stop = Local
                    .from_local_datetime(&midnight)
                    .earliest()
                    .map(|t| t.timestamp())
                    .filter(|&t| t > start)
                    .unwrap_or(start + 1)
                    .min(end);
                let day = days.entry(date).or_insert_with(|| PlayDay {
                    date: date.to_string(),
                    first: start,
                    last: stop,
                    seconds: 0,
                });
                day.seconds += stop - start;
                day.last = stop;
                total += stop - start;
                start = stop;
            }
        }
        if total < 30 {
            return vec![];
        }
        days.into_values().collect()
    }
}

#[derive(Debug)]
pub struct PlayRecord {
    pub work_id: String,
    pub session: String,
    pub day: String,
    pub first: Option<String>,
    pub last: Option<String>,
    pub seconds: i64,
    pub active: bool,
    pub started: bool,
    pub legacy: bool,
}

#[cfg(test)]
#[path = "play_test.rs"]
mod tests;
