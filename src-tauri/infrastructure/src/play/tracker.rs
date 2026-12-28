use super::{
    process_tree, store,
    windows::{self, Foreground},
    Job,
};
use anyhow::Result;
use chrono::Utc;
use domain::play::{Focus, PlayClock};
use sqlx::SqliteConnection;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};
use usecase::play::{descendants, Candidate};
use uuid::Uuid;

pub(super) struct Track {
    job: Job,
    roots: HashSet<u32>,
    target: Option<PathBuf>,
    hint: Option<String>,
    key: String,
    session: String,
    clock: PlayClock,
    body: HashMap<u32, Option<u64>>,
    image: Option<PathBuf>,
    pending: Option<(u32, i64)>,
    last_observation: Option<i64>,
    missing: Option<i64>,
    last_save: i64,
    hwnd: Option<::windows::Win32::Foundation::HWND>,
    playing: bool,
    last_scan: i64,
}

impl Track {
    async fn new(conn: &mut SqliteConnection, job: Job) -> Result<Self> {
        let target = windows::shortcut_target(&job.link);
        let key = target
            .as_ref()
            .map(|p| p.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let hint = store::hint(conn, &job.id, &key).await?;
        Ok(Self {
            roots: job.pid.into_iter().collect(),
            job,
            target,
            hint,
            key,
            session: Uuid::new_v4().to_string(),
            clock: PlayClock::default(),
            body: HashMap::new(),
            image: None,
            pending: None,
            last_observation: None,
            missing: None,
            last_save: 0,
            hwnd: None,
            playing: false,
            last_scan: 0,
        })
    }
    fn refresh(&mut self, tree: &HashMap<u32, u32>, now: i64) {
        self.last_scan = now;
        // 終了済みの親も保持するが、同じPIDが別の生成時刻で現れたら系譜から外す。
        self.job.related.retain(|pid, stamp| {
            !tree.contains_key(pid) || stamp.is_none() || windows::process_info(*pid).0 == *stamp
        });
        self.roots.retain(|p| self.job.related.contains_key(p));
        let mut known = self.job.related.keys().copied().collect();
        descendants(&mut known, tree, &HashSet::new());
        for pid in known {
            self.job
                .related
                .entry(pid)
                .or_insert_with(|| windows::process_info(pid).0);
        }
        self.body.retain(|p, t| {
            tree.contains_key(p) && (t.is_none() || windows::process_info(*p).0 == *t)
        });
        let alive = if self.hwnd.is_some() {
            !self.body.is_empty()
        } else {
            self.job.related.keys().any(|pid| tree.contains_key(pid))
        };
        if alive {
            self.missing = None;
        } else {
            self.missing.get_or_insert(now);
        }
    }

    fn score(&self, f: &Foreground) -> Option<u8> {
        if let Some(t) = self.body.get(&f.pid) {
            return (t.is_none() || *t == f.created).then_some(100);
        }
        let root = self.roots.contains(&f.pid);
        let related = self
            .job
            .related
            .get(&f.pid)
            .is_some_and(|stamp| stamp.is_none() || *stamp == f.created);
        let new_process = f
            .created
            .is_some_and(|t| (t / 10000) as i64 - 11644473600000 >= self.job.at - 30);
        if f.created.is_some() && !new_process {
            return None;
        }
        let relative = self
            .target
            .as_ref()
            .zip(f.path.as_ref())
            .and_then(|(t, p)| windows::relative(t, p));
        let remembered = relative.is_some() && relative == self.hint;
        let same_image = self.image.is_some() && self.image == f.path;
        if self.hwnd.is_some() && !same_image {
            // 起動元から本体への移行以外は、確定済みの本体を乗り換えない。
            if root
                || !self.body.keys().all(|p| self.roots.contains(p))
                || !(related || remembered || (relative.is_some() && self.missing.is_some()))
            {
                return None;
            }
        }
        Candidate {
            path: f
                .path
                .as_deref()
                .or_else(|| if root { self.target.as_deref() } else { None }),
            root: root && related,
            related: related && !root,
            new_process,
            in_directory: relative.is_some(),
            remembered,
            has_main_window: f.normal,
        }
        .rank()
    }

    async fn observe(
        &mut self,
        conn: &mut SqliteConnection,
        now: i64,
        chosen: Option<&Foreground>,
        pause: bool,
        stop: bool,
    ) -> Result<()> {
        let mut focus =
            if pause || stop || self.missing.is_some() || self.hwnd.is_some_and(windows::minimized)
            {
                Focus::Paused
            } else {
                Focus::Away
            };
        if self
            .last_observation
            .replace(now)
            .is_some_and(|prev| !(0..=5).contains(&(now - prev)))
        {
            self.pending = None;
        }
        let mut changed = false;
        if let Some(f) = chosen {
            let current = self.body.contains_key(&f.pid);
            let since = match self.pending {
                Some((pid, t)) if pid == f.pid => t,
                _ => now,
            };
            self.pending = Some((f.pid, since));
            if current || now - since >= 3 {
                if !current {
                    if self.hwnd.is_some() && self.image != f.path {
                        // 放置された起動メニューの仮記録を、同じセッションの本体に置き換える。
                        self.clock = PlayClock::default();
                        self.body.clear();
                        changed = true;
                    }
                    if self.hwnd.is_none() || changed {
                        self.clock.observe(since, Focus::Playing, false);
                    }
                    self.body.insert(f.pid, f.created);
                    self.image = f.path.clone();
                }
                self.hwnd = Some(f.hwnd);
                self.missing = None;
                focus = Focus::Playing;
            }
        } else {
            self.pending = None
        }
        self.clock.observe(now, focus, false);
        let playing = focus == Focus::Playing;
        if stop || changed || self.playing != playing || now - self.last_save >= 30 {
            let days = self.clock.days();
            if changed || !days.is_empty() {
                store::save(conn, &self.job.id, &self.session, &days, playing).await?;
                if !days.is_empty() {
                    if let Some(path) = self
                        .target
                        .as_ref()
                        .zip(self.image.as_ref())
                        .and_then(|(t, p)| windows::relative(t, p))
                    {
                        if self.hint.as_ref() != Some(&path) {
                            store::remember(conn, &self.job.id, &self.key, &path).await?;
                            self.hint = Some(path);
                        }
                    }
                }
            }
            self.last_save = now;
        }
        self.playing = playing;
        Ok(())
    }
}

pub(super) async fn tick(
    conn: &mut SqliteConnection,
    tracks: &mut Vec<Track>,
    token: Option<&str>,
    jobs: Vec<Job>,
) -> Result<()> {
    let now = Utc::now().timestamp();
    for j in jobs {
        if let Some(t) = tracks
            .iter_mut()
            .find(|t| t.job.id == j.id && t.job.token == j.token)
        {
            t.roots.extend(j.pid);
            t.job.related.extend(j.related);
            t.missing = None;
            t.last_scan = 0;
        } else {
            tracks.push(Track::new(conn, j).await?);
        }
    }
    let foreground = token.and_then(|_| windows::foreground());
    let mut tree = None;
    for t in tracks.iter_mut() {
        if token != Some(t.job.token.as_str()) {
            continue;
        }
        if now - t.job.at / 1000 < 15 || now - t.last_scan >= 2 || now < t.last_scan {
            if tree.is_none() {
                tree = process_tree().ok()
            }
            if let Some(tree) = &tree {
                t.refresh(tree, now);
            }
        }
    }
    let best = foreground.as_ref().and_then(|f| {
        tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| Some(t.job.token.as_str()) == token)
            .filter_map(|(i, t)| t.score(f).map(|score| (score, t.job.at, i)))
            .max()
            .map(|(_, _, i)| i)
    });
    for i in (0..tracks.len()).rev() {
        let t = &mut tracks[i];
        let chosen = foreground.as_ref().filter(|_| best == Some(i));
        let stop = token != Some(t.job.token.as_str())
            || (chosen.is_none()
                && (t.missing.is_some_and(|from| now - from >= 15)
                    || (t.hwnd.is_none() && now - t.job.at / 1000 >= 600)));
        t.observe(
            conn,
            now,
            chosen,
            foreground.is_none() || best.is_some(),
            stop,
        )
        .await?;
        if stop {
            tracks.remove(i);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tracker_test.rs"]
mod tests;
