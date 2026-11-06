use super::TestDatabase;

#[tokio::test]
async fn migrate_収録作品を維持して未使用のセット本体だけ整理する() {
    struct Case {
        name: &'static str,
        extra_sql: Option<&'static str>,
        remove_parent: bool,
    }
    let cases = [
        Case { name: "余分なセット本体", extra_sql: None, remove_parent: true },
        Case { name: "子作品未登録", extra_sql: Some("DELETE FROM work_parent_packs"), remove_parent: false },
        Case { name: "カテゴリ不一致", extra_sql: Some("UPDATE work_parent_packs SET parent_pack_category = 'mono'"), remove_parent: false },
        Case { name: "サブカテゴリ不一致", extra_sql: Some("UPDATE work_parent_packs SET parent_pack_subcategory = 'doujin'"), remove_parent: false },
        Case { name: "親自身を参照", extra_sql: Some("UPDATE work_parent_packs SET work_id = 'parent'"), remove_parent: false },
        Case { name: "更新済み作品", extra_sql: Some("UPDATE works SET updated_at = '2000-01-01' WHERE id = 'parent'"), remove_parent: false },
        Case { name: "プレイ履歴", extra_sql: Some("INSERT INTO work_plays (work_id, last_play_at) VALUES ('parent', CURRENT_TIMESTAMP)"), remove_parent: false },
        Case { name: "お気に入り", extra_sql: Some("INSERT INTO work_likes (work_id, like_at) VALUES ('parent', CURRENT_TIMESTAMP)"), remove_parent: false },
        Case { name: "インストール履歴", extra_sql: Some("INSERT INTO work_installs (work_id, install_at, original_path) VALUES ('parent', CURRENT_TIMESTAMP, 'C:/game')"), remove_parent: false },
        Case { name: "ダウンロード先", extra_sql: Some("INSERT INTO work_download_paths (work_id, download_path) VALUES ('parent', 'C:/download')"), remove_parent: false },
        Case { name: "起動リンク", extra_sql: Some("INSERT INTO work_lnks (work_id, lnk_path) VALUES ('parent', 'C:/game.lnk')"), remove_parent: false },
        Case { name: "起動候補", extra_sql: Some("INSERT INTO work_link_pending_exe (work_id, exe_path) VALUES ('parent', 'C:/game.exe')"), remove_parent: false },
        Case { name: "EGS連携", extra_sql: Some("INSERT INTO work_erogamescape_map (work_id, erogamescape_id) VALUES ('parent', 1)"), remove_parent: false },
        Case { name: "DLsite連携", extra_sql: Some("INSERT INTO dlsite_works (store_id, category, work_id) VALUES ('RJ1', 'maniax', 'parent')"), remove_parent: false },
        Case { name: "別のDMM作品とも連携", extra_sql: Some("INSERT INTO dmm_works (store_id, category, subcategory, work_id) VALUES ('another', 'digital', 'pcgame', 'parent')"), remove_parent: false },
        Case { name: "別セットの子作品", extra_sql: Some("INSERT INTO work_parent_packs (work_id, parent_pack_store_id, parent_pack_category, parent_pack_subcategory) VALUES ('parent', 'another-pack', 'digital', 'pcgame')"), remove_parent: false },
    ];

    for case in cases {
        // Arrange: 修正前のスキーマに親・子の両方が登録された状態。
        let db = TestDatabase::new_with_target(refinery::Target::Version(6))
            .await
            .unwrap();
        for sql in [
            "INSERT INTO works (id, title) VALUES ('parent', 'セット本体'), ('child', '収録作品')",
            "INSERT INTO dmm_works (store_id, category, subcategory, work_id) VALUES ('cveaa_0113pack', 'digital', 'pcgame', 'parent'), ('cveaa_0041', 'digital', 'pcgame', 'child')",
            "INSERT INTO work_parent_packs (work_id, parent_pack_store_id, parent_pack_category, parent_pack_subcategory) VALUES ('child', 'cveaa_0113pack', 'digital', 'pcgame')",
            "INSERT INTO work_thumbnails (work_id, thumbnail_width, thumbnail_height) VALUES ('parent', 100, 100), ('child', 100, 100)",
            "INSERT INTO work_plays (work_id, last_play_at) VALUES ('child', CURRENT_TIMESTAMP)",
        ] {
            sqlx::query(sql).execute(&db.pool).await.unwrap();
        }
        if let Some(sql) = case.extra_sql {
            sqlx::query(sql).execute(&db.pool).await.unwrap();
        }
        let child_links_before: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM work_parent_packs WHERE work_id = 'child'")
                .fetch_one(&db.pool)
                .await
                .unwrap();

        // Act: 本番と同じ別接続のマイグレーションを実行。再起動相当の再実行も確認。
        let mut config = refinery::config::Config::new(refinery::config::ConfigDbType::Sqlite)
            .set_db_path(db._temp_file.path().to_str().unwrap());
        for _ in 0..2 {
            super::embedded::migrations::runner()
                .run(&mut config)
                .unwrap();
        }

        // Assert
        let parent_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM works WHERE id = 'parent'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            parent_count,
            if case.remove_parent { 0 } else { 1 },
            "{}",
            case.name
        );
        for table in ["works", "dmm_works", "work_thumbnails", "work_plays"] {
            let column = if table == "works" { "id" } else { "work_id" };
            let count: i64 = sqlx::query_scalar(&format!(
                "SELECT COUNT(*) FROM {table} WHERE {column} = 'child'"
            ))
            .fetch_one(&db.pool)
            .await
            .unwrap();
            assert_eq!(count, 1, "{}: {}", case.name, table);
        }
        let child_links_after: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM work_parent_packs WHERE work_id = 'child'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(child_links_after, child_links_before, "{}", case.name);
        if case.remove_parent {
            for table in ["dmm_works", "work_thumbnails"] {
                let count: i64 = sqlx::query_scalar(&format!(
                    "SELECT COUNT(*) FROM {table} WHERE work_id = 'parent'"
                ))
                .fetch_one(&db.pool)
                .await
                .unwrap();
                assert_eq!(count, 0, "{}: {}", case.name, table);
            }
        }
        assert!(
            sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&db.pool)
                .await
                .unwrap()
                .is_empty(),
            "{}",
            case.name
        );
    }
}
