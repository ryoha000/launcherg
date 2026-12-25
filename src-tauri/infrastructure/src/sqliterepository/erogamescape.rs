use domain::erogamescape::NewErogamescapeInformation;
use domain::repository::erogamescape::ErogamescapeRepository;

use crate::sqliterepository::sqliterepository::RepositoryImpl;

impl ErogamescapeRepository for RepositoryImpl<domain::erogamescape::ErogamescapeInformation> {
    async fn upsert_information(
        &mut self,
        info: &NewErogamescapeInformation,
    ) -> anyhow::Result<()> {
        self.upsert_information_batch(vec![info.clone()]).await
    }

    async fn upsert_information_batch(
        &mut self,
        infos: Vec<NewErogamescapeInformation>,
    ) -> anyhow::Result<()> {
        if infos.is_empty() {
            return Ok(());
        }
        self.executor.with_conn(|conn| Box::pin(async move {
            // 変数の上限を超えず、同じ入力内で ID が重複しても従来通り後の行を採用する。
            let mut rows = infos.into_iter();
            while rows.len() > 0 {
                let mut query = sqlx::QueryBuilder::new(
                    "INSERT INTO erogamescape_information (id, gamename_ruby, sellday, is_nukige, brandname, brandname_ruby) "
                );
                query.push_values(rows.by_ref().take(500), |mut row, info| {
                    row.push_bind(info.erogamescape_id)
                        .push_bind(info.gamename_ruby)
                        .push_bind(info.sellday)
                        .push_bind(info.is_nukige)
                        .push_bind(info.brandname)
                        .push_bind(info.brandname_ruby);
                });
                query.push(" ON CONFLICT(id) DO UPDATE SET
                    gamename_ruby = excluded.gamename_ruby,
                    sellday = excluded.sellday,
                    is_nukige = excluded.is_nukige,
                    brandname = excluded.brandname,
                    brandname_ruby = excluded.brandname_ruby,
                    updated_at = CURRENT_TIMESTAMP");
                query.build().execute(&mut **conn).await?;
            }
            Ok(())
        })).await
    }

    async fn find_missing_information_ids(&mut self) -> anyhow::Result<Vec<i32>> {
        let rows: Vec<(i64,)> = self
            .executor
            .with_conn(|conn| {
                Box::pin(async move {
                    let rows: Vec<(i64,)> = sqlx::query_as(
                        r#"SELECT DISTINCT wem.erogamescape_id
                            FROM work_erogamescape_map wem
                            LEFT JOIN erogamescape_information ei ON ei.id = wem.erogamescape_id
                            WHERE ei.id IS NULL"#,
                    )
                    .fetch_all(conn)
                    .await?;
                    Ok::<Vec<(i64,)>, anyhow::Error>(rows)
                })
            })
            .await?;
        Ok(rows.into_iter().map(|(v,)| v as i32).collect())
    }
}
