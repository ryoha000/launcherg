use domain::{
    repository::works::{
        LocalRegistrationSnapshot, NewLocalRegistration, NewStoreWork, WorkRegistrationCandidate,
    },
    service::work_registration::UniqueWorkKey,
    StrId,
};
use sqlx::SqliteConnection;

pub(super) async fn local_snapshot(
    conn: &mut SqliteConnection,
    sources: String,
    count: usize,
    catalog: Vec<i32>,
) -> anyhow::Result<LocalRegistrationSnapshot> {
    let mut snapshot = LocalRegistrationSnapshot::default();
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT source_path, work_id FROM work_local_sources
         WHERE source_path IN (SELECT value FROM json_each(?))",
    )
    .bind(sources)
    .fetch_all(&mut *conn)
    .await?;
    for (source, id) in rows {
        snapshot.sources.insert(source, StrId::new(id));
    }
    if snapshot.sources.len() == count || catalog.is_empty() {
        return Ok(snapshot);
    }
    let rows = sqlx::query_as::<_, (i32, String, String, bool, bool, Option<String>, Option<String>)>(
        "SELECT erogamescape_id, work_id, title, has_store, has_local, local_source, install_path
         FROM work_registration_candidates WHERE erogamescape_id IN (SELECT value FROM json_each(?))",
    )
    .bind(serde_json::to_string(&catalog)?)
    .fetch_all(conn)
    .await?;
    for (egs_id, id, title, has_store, has_local, local_source, install_path) in rows {
        snapshot
            .candidates
            .entry(egs_id)
            .or_default()
            .push(WorkRegistrationCandidate {
                work_id: StrId::new(id),
                title,
                has_store,
                has_local,
                local_source,
                install_path,
            });
    }
    Ok(snapshot)
}

// 親の作品とカタログIDの追加はローカル、ストアとも同じSQLと順序を使う。
// 一意制約違反時には呼び出し側の登録トランザクションごとロールバックする。
async fn insert_works(
    conn: &mut SqliteConnection,
    works: Vec<(&String, &String)>,
    catalog: Vec<(&String, i32)>,
) -> anyhow::Result<()> {
    if !works.is_empty() {
        sqlx::query(
            "INSERT INTO works (id, title)
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?)",
        )
        .bind(serde_json::to_string(&works)?)
        .execute(&mut *conn)
        .await?;
    }
    if !catalog.is_empty() {
        sqlx::query(
            "INSERT INTO work_erogamescape_map (work_id, erogamescape_id)
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?)",
        )
        .bind(serde_json::to_string(&catalog)?)
        .execute(conn)
        .await?;
    }
    Ok(())
}

pub(super) async fn insert_local(
    conn: &mut SqliteConnection,
    rows: Vec<NewLocalRegistration>,
) -> anyhow::Result<()> {
    let mut works = Vec::new();
    let mut sources = Vec::with_capacity(rows.len());
    let mut catalog = Vec::new();
    let mut links = Vec::new();
    let mut installs = Vec::new();
    for row in &rows {
        let id = &row.work_id.value;
        sources.push((&row.source, id));
        if let Some((work, egs_id)) = &row.new_work {
            works.push((id, &work.title));
            if let Some(egs) = egs_id {
                catalog.push((id, *egs));
            }
        }
        if let Some(link) = &row.lnk_path {
            links.push((id, link));
        }
        if let Some((time, path)) = &row.install {
            installs.push((id, time.naive_utc().to_string(), path));
        }
    }
    insert_works(conn, works, catalog).await?;
    sqlx::query(
        "INSERT INTO work_local_sources (source_path, work_id)
         SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?)",
    )
    .bind(serde_json::to_string(&sources)?)
    .execute(&mut *conn)
    .await?;
    if !links.is_empty() {
        sqlx::query(
            "INSERT INTO work_lnks (work_id, lnk_path)
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?)",
        )
        .bind(serde_json::to_string(&links)?)
        .execute(&mut *conn)
        .await?;
    }
    if !installs.is_empty() {
        sqlx::query(
            "INSERT INTO work_installs (work_id, install_at, original_path)
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]'),
                    json_extract(value, '$[2]') FROM json_each(?)",
        )
        .bind(serde_json::to_string(&installs)?)
        .execute(conn)
        .await?;
    }
    Ok(())
}

pub(super) async fn insert_store(
    conn: &mut SqliteConnection,
    rows: Vec<NewStoreWork>,
) -> anyhow::Result<()> {
    let mut works = Vec::with_capacity(rows.len());
    let mut dmm = Vec::new();
    let mut dlsite = Vec::new();
    let mut catalog = Vec::new();
    for row in &rows {
        let id = &row.work.id.value;
        works.push((id, &row.work.title));
        match &row.key {
            UniqueWorkKey::Dmm {
                store_id,
                category,
                subcategory,
            } => dmm.push((id, store_id, category, subcategory)),
            UniqueWorkKey::Dlsite { store_id, category } => dlsite.push((id, store_id, category)),
            UniqueWorkKey::ErogamescapeId(_) => anyhow::bail!("ストアの商品IDが必要です"),
        }
        if let Some(egs) = row.erogamescape_id {
            catalog.push((id, egs));
        }
    }
    insert_works(conn, works, catalog).await?;
    if !dmm.is_empty() {
        sqlx::query(
            "INSERT INTO dmm_works (work_id, store_id, category, subcategory)
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]'),
                    json_extract(value, '$[2]'), json_extract(value, '$[3]') FROM json_each(?)",
        )
        .bind(serde_json::to_string(&dmm)?)
        .execute(&mut *conn)
        .await?;
    }
    if !dlsite.is_empty() {
        sqlx::query(
            "INSERT INTO dlsite_works (work_id, store_id, category)
             SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]'),
                    json_extract(value, '$[2]') FROM json_each(?)",
        )
        .bind(serde_json::to_string(&dlsite)?)
        .execute(conn)
        .await?;
    }
    Ok(())
}
