//! ゲーム起動時だけ、画面を持たない同じ実行ファイルに追跡を引き継ぐ。
mod store;
mod tracker;
mod windows;

use crate::windowsimpl::screenshot::capture::process_tree;
use anyhow::Result;
use chrono::Utc;
use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};
use fs2::FileExt;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};
pub use store::records;
use usecase::{play::descendants, work::LaunchedWork};
use uuid::Uuid;

fn root() -> PathBuf {
    PathBuf::from(DirsSavePathResolver.root_dir()).join("play-records")
}

fn generation() -> Option<String> {
    let token = fs::read_to_string(root().join("enabled")).ok()?;
    Uuid::parse_str(&token).ok()?;
    Some(token)
}

pub fn enabled() -> bool {
    generation().is_some()
}

pub fn set_enabled(on: bool) -> Result<bool> {
    fs::create_dir_all(root())?;
    let _gate = gate()?;
    let path = root().join("enabled");
    if on && !enabled() {
        fs::write(path, Uuid::new_v4().to_string())?;
    } else if !on && path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(enabled())
}

pub struct Start {
    token: String,
    before: HashSet<u32>,
    at: i64,
}
pub fn prepare() -> Option<Start> {
    let token = generation()?;
    let before = process_tree().unwrap_or_default().into_keys().collect();
    Some(Start {
        token,
        before,
        at: Utc::now().timestamp_millis(),
    })
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Job {
    token: String,
    at: i64,
    id: String,
    link: String,
    pid: Option<u32>,
    related: HashMap<u32, Option<u64>>,
}

fn lock_file(name: &str) -> Result<File> {
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root().join(name))?)
}
fn gate() -> Result<File> {
    let file = lock_file("queue.lock")?;
    file.lock_exclusive()?;
    Ok(file)
}

pub fn enqueue(start: Start, launch: LaunchedWork) -> Result<()> {
    let mut known = launch.pid.into_iter().collect();
    descendants(
        &mut known,
        &process_tree().unwrap_or_default(),
        &start.before,
    );
    let job = Job {
        token: start.token,
        at: start.at,
        id: launch.work_id,
        link: launch.shortcut,
        pid: launch.pid,
        related: known
            .into_iter()
            .map(|p| (p, windows::process_info(p).0))
            .collect(),
    };
    let _gate = gate()?;
    if generation().as_ref() != Some(&job.token) {
        return Ok(());
    }
    let path = root().join(format!("queue-{}.json", Uuid::new_v4()));
    fs::write(&path, serde_json::to_vec(&job)?)?;
    let owner = lock_file("worker.lock")?;
    if owner.try_lock_exclusive().is_ok() {
        let result = Command::new(std::env::current_exe()?)
            .arg("--play-tracker")
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Err(err) = result {
            let _ = fs::remove_file(path);
            return Err(err.into());
        }
    }
    Ok(())
}

fn take_jobs(token: Option<&str>) -> Result<Vec<Job>> {
    let mut jobs = vec![];
    for file in fs::read_dir(root())? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("queue-") || !name.ends_with(".json") {
            continue;
        }
        let data = fs::read(file.path())?;
        fs::remove_file(file.path())?;
        if let Ok(job) = serde_json::from_slice::<Job>(&data) {
            if Some(job.token.as_str()) == token
                && (0..=30_000).contains(&(Utc::now().timestamp_millis() - job.at))
            {
                jobs.push(job)
            }
        }
    }
    jobs.sort_by_key(|j| j.at);
    Ok(jobs)
}

pub fn run_worker() -> Result<()> {
    if !root().is_dir() {
        return Ok(());
    }
    let owner = lock_file("worker.lock")?;
    {
        let _gate = gate()?;
        if owner.try_lock_exclusive().is_err() {
            return Ok(());
        }
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async move {
            let mut tracks = Vec::new();
            let mut conn = store::connect().await?;
            loop {
                // 空判定と所有権の解放を投入側と直列化して終了直前の起動も取りこぼさない。
                let (token, jobs) = {
                    let _gate = gate()?;
                    let token = generation();
                    let jobs = take_jobs(token.as_deref())?;
                    if tracks.is_empty() && jobs.is_empty() {
                        drop(owner);
                        return Ok(());
                    }
                    (token, jobs)
                };
                tracker::tick(&mut conn, &mut tracks, token.as_deref(), jobs).await?;
                if !tracks.is_empty() {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
        })
}
