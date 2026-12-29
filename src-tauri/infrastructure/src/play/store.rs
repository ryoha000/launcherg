use super::root;
use anyhow::Result;
use chrono::{Local, NaiveDate, TimeZone};
use domain::{
    file::PlayHistory,
    play::{PlayDay, PlayRecord},
    service::save_path_resolver::{DirsSavePathResolver, SavePathResolver},
};
use sqlx::{sqlite::SqliteConnectOptions, Connection, Executor, Row, SqliteConnection};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    time::Duration,
};

// 旧バージョンとNative Hostのマイグレーション履歴を変えず、作品の登録削除をまたいで保持する。
pub(super) async fn open(dir: &Path, library: &Path) -> Result<SqliteConnection> {
    std::fs::create_dir_all(dir)?;
    let opts = SqliteConnectOptions::new()
        .filename(dir.join("records.sqlite3"))
        .create_if_missing(true)
        .busy_timeout(Duration::from_secs(4));
    let mut conn = SqliteConnection::connect_with(&opts).await?;
    conn.execute("
      CREATE TABLE IF NOT EXISTS subjects (id TEXT PRIMARY KEY, egs INTEGER, dmm TEXT, dlsite TEXT);
      CREATE TABLE IF NOT EXISTS records (
        session TEXT NOT NULL, subject TEXT NOT NULL, day TEXT NOT NULL, first TEXT, last TEXT,
        seconds INTEGER NOT NULL, started INTEGER NOT NULL, legacy INTEGER NOT NULL, heartbeat INTEGER,
        PRIMARY KEY(session, day));
      CREATE INDEX IF NOT EXISTS records_subject ON records(subject,day);
      CREATE TABLE IF NOT EXISTS hints (work TEXT NOT NULL, link TEXT NOT NULL, relative TEXT NOT NULL, PRIMARY KEY(work,link));
      CREATE TABLE IF NOT EXISTS legacy_files (id TEXT PRIMARY KEY, size INTEGER NOT NULL, modified INTEGER NOT NULL);
    ").await?;
    anyhow::ensure!(library.is_file(), "作品データベースが見つかりません");
    sqlx::query("ATTACH DATABASE ? AS library")
        .bind(library.to_string_lossy().as_ref())
        .execute(&mut conn)
        .await?;
    Ok(conn)
}

pub(super) async fn connect() -> Result<SqliteConnection> {
    open(&root(), Path::new(&DirsSavePathResolver.db_file_path())).await
}

async fn subject(conn: &mut SqliteConnection, id: &str) -> Result<()> {
    sqlx::query(
        "INSERT OR REPLACE INTO subjects SELECT ?1,
       (SELECT erogamescape_id FROM library.work_erogamescape_map WHERE work_id=?1),
       (SELECT store_id FROM library.dmm_works WHERE work_id=?1 ORDER BY id LIMIT 1),
       (SELECT store_id FROM library.dlsite_works WHERE work_id=?1 ORDER BY id LIMIT 1)
       WHERE EXISTS(SELECT 1 FROM library.works WHERE id=?1)",
    )
    .bind(id)
    .execute(&mut *conn)
    .await?;
    // 数値IDの旧ファイルはカタログIDとしても扱える。
    sqlx::query("INSERT OR IGNORE INTO subjects(id,egs) VALUES(?,?)")
        .bind(id)
        .bind(id.parse::<i32>().ok())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub(super) async fn save(
    conn: &mut SqliteConnection,
    id: &str,
    session: &str,
    days: &[PlayDay],
    active: bool,
) -> Result<()> {
    let mut tx = conn.begin().await?;
    if days.is_empty() {
        sqlx::query("DELETE FROM records WHERE session=?")
            .bind(session)
            .execute(&mut *tx)
            .await?;
    } else {
        subject(&mut tx, id).await?;
        for (i, day) in days.iter().enumerate() {
            let fmt = |t| {
                Local
                    .timestamp_opt(t, 0)
                    .unwrap()
                    .format("%H:%M:%S")
                    .to_string()
            };
            let last = if fmt(day.last) == "00:00:00"
                || (i + 1 < days.len() && days[i + 1].first == day.last)
            {
                "24:00:00".to_string()
            } else {
                fmt(day.last)
            };
            sqlx::query("INSERT OR REPLACE INTO records(session,subject,day,first,last,seconds,started,legacy,heartbeat)
              VALUES(?,?,?,?,?,?,?,0,?)")
              .bind(session).bind(id).bind(&day.date).bind(fmt(day.first)).bind(last).bind(day.seconds)
              .bind(i==0).bind((active && i+1==days.len()).then(||Local::now().timestamp()))
              .execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn hint(
    conn: &mut SqliteConnection,
    id: &str,
    link: &str,
) -> Result<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT relative FROM hints WHERE work=? AND link=?")
            .bind(id)
            .bind(link)
            .fetch_optional(conn)
            .await?,
    )
}

pub(super) async fn remember(
    conn: &mut SqliteConnection,
    id: &str,
    link: &str,
    relative: &str,
) -> Result<()> {
    sqlx::query("INSERT OR REPLACE INTO hints VALUES(?,?,?)")
        .bind(id)
        .bind(link)
        .bind(relative)
        .execute(conn)
        .await?;
    Ok(())
}

fn legacy_date(s: &str) -> String {
    if let Ok(d) = chrono::DateTime::parse_from_rfc3339(s) {
        return d.with_timezone(&Local).date_naive().to_string();
    }
    ["%Y-%m-%d", "%Y/%m/%d"]
        .iter()
        .find_map(|fmt| NaiveDate::parse_from_str(s.split([' ', 'T']).next()?, fmt).ok())
        .map(|d| d.to_string())
        .unwrap_or_default()
}

async fn import_file(conn: &mut SqliteConnection, path: &Path, id: &str) -> Result<()> {
    let metadata = path.metadata()?;
    let size = metadata.len() as i64;
    let modified = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as i64;
    if sqlx::query("SELECT 1 FROM legacy_files WHERE id=? AND size=? AND modified=?")
        .bind(id)
        .bind(size)
        .bind(modified)
        .fetch_optional(&mut *conn)
        .await?
        .is_some()
    {
        return Ok(());
    }
    let mut entries = vec![];
    for (n, line) in BufReader::new(std::fs::File::open(path)?)
        .split(b'\n')
        .enumerate()
    {
        let line = line?;
        let Ok(row) = serde_json::from_slice::<PlayHistory>(&line) else {
            continue;
        };
        let seconds = (row.minutes as f64 * 60.).round();
        if !seconds.is_finite() || seconds < 1. || seconds > i32::MAX as f64 {
            continue;
        }
        entries.push((
            format!("legacy:{id}:{n}"),
            legacy_date(&row.start_date),
            seconds as i64,
        ));
    }
    let mut tx = conn.begin().await?;
    subject(&mut tx, id).await?;
    for (key, day, seconds) in entries {
        sqlx::query("INSERT OR IGNORE INTO records(session,subject,day,seconds,started,legacy) VALUES(?,?,?,?,0,1)")
            .bind(key).bind(id).bind(day).bind(seconds).execute(&mut *tx).await?;
    }
    sqlx::query("INSERT OR REPLACE INTO legacy_files VALUES(?,?,?)")
        .bind(id)
        .bind(size)
        .bind(modified)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn load(
    conn: &mut SqliteConnection,
    work: Option<String>,
) -> Result<Vec<PlayRecord>> {
    // 元のIDが残っていれば常に優先。削除・統合後のみ購入IDやカタログで再接続する。
    let rows = sqlx::query(
        "WITH mapped AS (
       SELECT s.id, COALESCE(
          (SELECT id FROM library.works WHERE id=s.id),
          (SELECT work_id FROM library.dlsite_works WHERE store_id=s.dlsite),
          (SELECT work_id FROM library.dmm_works WHERE store_id=s.dmm),
          (SELECT work_id FROM library.work_erogamescape_map WHERE erogamescape_id=s.egs)
       ) AS current_id FROM subjects s
    )
    SELECT w.id AS work_id,r.* FROM mapped m JOIN library.works w ON w.id=m.current_id
    JOIN records r ON r.subject=m.id WHERE w.is_hidden=0 AND (?1 IS NULL OR w.id=?1)
    ORDER BY day DESC, first DESC,session",
    )
    .bind(work)
    .fetch_all(conn)
    .await?;
    let now = Local::now().timestamp();
    rows.into_iter()
        .map(|r| {
            Ok(PlayRecord {
                work_id: r.try_get("work_id")?,
                session: r.try_get("session")?,
                day: r.try_get("day")?,
                first: r.try_get("first")?,
                last: r.try_get("last")?,
                seconds: r.try_get("seconds")?,
                started: r.try_get("started")?,
                legacy: r.try_get("legacy")?,
                active: r
                    .try_get::<Option<i64>, _>("heartbeat")?
                    .is_some_and(|t| (0..=65).contains(&(now - t))),
            })
        })
        .collect()
}

#[derive(serde::Deserialize)]
struct TabletSession {
    token: String,
    id: String,
    session: String,
    intervals: Vec<(i64, i64)>,
}

async fn import_tablet(conn: &mut SqliteConnection, inbox: &Path) -> Result<()> {
    static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = SERIAL.lock().await;
    for file in std::fs::read_dir(inbox)?.flatten() {
        let path = file.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json")
            || !file.file_type()?.is_file()
            || file.metadata()?.len() > 256 * 1024
        {
            continue;
        }
        let Ok(entry) = serde_json::from_slice::<TabletSession>(&std::fs::read(&path)?) else {
            continue;
        };
        if uuid::Uuid::parse_str(&entry.session).is_err()
            || path.file_stem().and_then(|s| s.to_str()) != Some(&entry.session)
        {
            continue;
        }
        if super::generation().as_ref() == Some(&entry.token) {
            if let Some(clock) =
                domain::play::PlayClock::recorded(entry.intervals, Local::now().timestamp())
            {
                let session = format!("tablet-{}", entry.session);
                save(conn, &entry.id, &session, &clock.days(), false).await?;
            }
        }
        std::fs::remove_file(path)?;
    }
    Ok(())
}

pub async fn records(work: Option<String>) -> Result<Vec<PlayRecord>> {
    static IMPORT: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    let folder = std::path::PathBuf::from(DirsSavePathResolver.root_dir()).join("play-histories");
    let inbox = root().join("tablet");
    if !folder.exists() && !root().join("records.sqlite3").exists() && !inbox.exists() {
        return Ok(vec![]);
    }
    let mut conn = connect().await?;
    if inbox.is_dir() {
        if let Err(err) = import_tablet(&mut conn, &inbox).await {
            log::warn!("タブレットのプレイ時間の取り込みを保留しました: {err}");
        }
    }
    IMPORT
        .get_or_init(|| async {
            if let Ok(files) = std::fs::read_dir(folder) {
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                        continue;
                    }
                    if let Some(id) = path.file_stem().and_then(|s| s.to_str()) {
                        if let Err(err) = import_file(&mut conn, &path, id).await {
                            log::warn!("旧プレイ記録を読めませんでした: {err}")
                        }
                    }
                }
            }
        })
        .await;
    load(&mut conn, work).await
}

#[cfg(test)]
#[path = "store_test.rs"]
pub(super) mod tests;
