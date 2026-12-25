use super::TestDatabase;
use sqlx::Row;

#[tokio::test]
async fn migrate_v14_作品の関連データと一意制約と検索用の索引を維持する() -> anyhow::Result<()> {
    struct Case {
        table: &'static str,
        index: &'static str,
        columns: &'static str,
        values: &'static str,
    }
    let cases = [
        Case {
            table: "work_erogamescape_map",
            index: "idx_work_egs_map_work_id",
            columns: "erogamescape_id",
            values: "105",
        },
        Case {
            table: "work_thumbnails",
            index: "idx_work_thumbnails_work_id",
            columns: "thumbnail_width, thumbnail_height",
            values: "400, 240",
        },
        Case {
            table: "work_installs",
            index: "idx_work_installs_work_id",
            columns: "install_at, original_path",
            values: "'2025-01-01', 'games/game.exe'",
        },
        Case {
            table: "work_plays",
            index: "idx_work_plays_work_id",
            columns: "last_play_at",
            values: "'2025-02-01'",
        },
        Case {
            table: "work_likes",
            index: "idx_work_likes_work_id",
            columns: "like_at",
            values: "'2025-03-01'",
        },
        Case {
            table: "work_parent_packs",
            index: "idx_work_parent_packs_work_id",
            columns: "parent_pack_store_id, parent_pack_category, parent_pack_subcategory",
            values: "'pack', 'digital', 'pcgame'",
        },
    ];
    let db = TestDatabase::new_with_target(refinery::Target::Version(13)).await?;
    sqlx::query("INSERT INTO works(id, title) VALUES('work-1', '作品')")
        .execute(&db.pool)
        .await?;
    for case in &cases {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?)")
                .bind(case.index)
                .fetch_one(&db.pool)
                .await?;
        assert!(exists, "{}", case.index);
        sqlx::query(&format!(
            "INSERT INTO {}(work_id, {}) VALUES('work-1', {})",
            case.table, case.columns, case.values
        ))
        .execute(&db.pool)
        .await?;
    }

    let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
        .set_db_path(db._temp_file.path().to_str().unwrap());
    super::embedded::migrations::runner().run(&mut config)?;

    for case in &cases {
        let table = case.table;
        let query = format!("SELECT * FROM {table} WHERE work_id = 'work-1'");
        let present: bool = sqlx::query_scalar(&format!(
            "SELECT EXISTS({query} AND ({}) = ({}))",
            case.columns, case.values
        ))
        .fetch_one(&db.pool)
        .await?;
        assert!(present, "{table}");
        let plan = sqlx::query(&format!("EXPLAIN QUERY PLAN {query}"))
            .fetch_one(&db.pool)
            .await?;
        let text: &str = plan.get(3);
        assert!(
            text.contains("sqlite_autoindex_") && text.contains("work_id=?"),
            "{text}"
        );
        let dropped: bool =
            sqlx::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?)")
                .bind(case.index)
                .fetch_one(&db.pool)
                .await?;
        assert!(dropped, "{}", case.index);
        let duplicate = sqlx::query(&format!(
            "INSERT OR IGNORE INTO {table}(work_id, {}) VALUES('work-1', {})",
            case.columns, case.values
        ))
        .execute(&db.pool)
        .await?;
        assert_eq!(duplicate.rows_affected(), 0, "{table}");
    }
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&db.pool)
        .await?
        .is_empty());
    Ok(())
}
