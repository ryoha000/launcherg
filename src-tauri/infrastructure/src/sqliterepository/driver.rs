use std::{path::Path, str::FromStr, sync::Arc};

use refinery::config::{Config, ConfigDbType};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Pool, Sqlite,
};
use tauri::AppHandle;

use domain::service::save_path_resolver::{DirsSavePathResolver, SavePathResolver};

#[derive(Clone)]
pub struct Db(pub(crate) Arc<Pool<Sqlite>>);

mod embedded {
    use refinery::embed_migrations;
    embed_migrations!("./src/migrations");
}

// V6 was distributed with both LF and CRLF line endings. Choose the identical
// SQL representation that was recorded when this particular database applied it.
fn migration_runner(v6_checksum: Option<&str>) -> refinery::Runner {
    let runner = embedded::migrations::runner();
    let mut migrations = runner.get_migrations().clone();
    if let Some(migration) = migrations.iter_mut().find(|m| m.version() == 6) {
        if let (Some(checksum), Some(sql)) = (v6_checksum, migration.sql()) {
            let crlf_sql = sql.replace("\r\n", "\n").replace('\n', "\r\n");
            let alternate = refinery::Migration::unapplied(&migration.to_string(), &crlf_sql)
                .expect("embedded V6 migration has an invalid name");
            if alternate.checksum().to_string() == checksum {
                *migration = alternate;
            }
        }
    }
    refinery::Runner::new(&migrations)
}

impl Db {
    pub async fn new(_handle: &AppHandle) -> Db {
        let db_filename = DirsSavePathResolver::default().db_file_path();
        Self::from_path(&db_filename).await
    }

    pub async fn from_path(db_file_path: &str) -> Db {
        let db_filename = Path::new(db_file_path).to_str().unwrap().to_string();
        // The app, heartbeat port and one-shot hosts may start together. Refinery
        // checks history before its transaction, so SQLite's busy timeout alone
        // cannot prevent the same schema migration from being applied twice.
        let lock_path = Path::new(&db_filename).with_extension("migration.lock");
        let _migration_lock = crate::file_lock::lock_exclusive(lock_path)
            .await
            .expect("database initialization lock failed");
        let pool = SqlitePoolOptions::new()
            // SQLite は接続ごとにワーカースレッドとページキャッシュを持つ。
            // 一覧の結合時に同じページを何度も読み直さず、接続数で総使用量を抑える。
            .max_connections(8)
            .connect_with(
                SqliteConnectOptions::from_str(&format!("sqlite://{}?mode=rwc", db_filename))
                    .unwrap()
                    .foreign_keys(true)
                    // 大きな一覧では DB スレッドが行の受け渡しで停止する回数を減らす。
                    .row_buffer_size(256)
                    .pragma("cache_size", "-8192")
                    // 大きな一覧の読み取りは OS のファイルキャッシュを共用する。
                    // mmap_size はマッピングの上限で、接続時に全領域を確保するものではない。
                    .pragma("mmap_size", "134217728")
                    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                    .busy_timeout(std::time::Duration::from_millis(5000)),
            )
            .await
            .map_err(|err| format!("{err}\nfile: {db_filename}"))
            .unwrap();

        // A new database has no history table until Refinery creates it.
        let has_history: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'refinery_schema_history')",
        )
        .fetch_one(&pool)
        .await
        .expect("failed to inspect migration history");
        let v6_checksum: Option<String> = if has_history {
            sqlx::query_scalar("SELECT checksum FROM refinery_schema_history WHERE version = 6 AND name = 'remove_remote_share_settings'")
                .fetch_optional(&pool)
                .await
                .expect("failed to read V6 migration history")
        } else {
            None
        };

        // migrate
        let mut conf = Config::new(ConfigDbType::Sqlite).set_db_path(&db_filename);
        migration_runner(v6_checksum.as_deref())
            .set_abort_divergent(false)
            .run(&mut conf)
            .unwrap();

        let data_root = Path::new(&db_filename).parent().unwrap_or(Path::new("."));
        if let Err(error) = super::registration_repair::repair(&pool, data_root).await {
            log::error!("作品登録の修復を次回起動時に再試行します: {error:#}");
        }

        log::info!("finish setup database. file: {:?}", db_filename);

        Db(Arc::new(pool))
    }

    pub fn pool_arc(&self) -> Arc<Pool<Sqlite>> {
        self.0.clone()
    }
}

#[cfg(test)]
#[path = "tests/migration_line_endings_test.rs"]
mod migration_line_endings_test;
