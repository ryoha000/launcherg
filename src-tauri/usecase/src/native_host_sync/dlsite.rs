use super::*;
use std::collections::HashSet;

impl<M, R, RS> NativeHostSyncUseCase<M, R, RS>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    RS: domain::service::work_registration::WorkRegistrationService + Send + Sync + 'static,
{
    pub async fn sync_dlsite_games(
        &self,
        games: Vec<DlsiteSyncGameParam>,
    ) -> anyhow::Result<SyncGamesSummary> {
        // キーを借用して重複判定した後、元の文字列をそのまま登録に渡す。
        let keep: Vec<_> = {
            let mut seen = HashSet::with_capacity(games.len());
            games
                .iter()
                .map(|game| {
                    let key = (&game.store_id, &game.category);
                    seen.insert(key)
                })
                .collect()
        };
        let requests = games
            .into_iter()
            .zip(keep)
            .filter(|(_, keep)| *keep)
            .map(|(game, _)| {
                store_request(
                    UniqueWorkKey::Dlsite {
                        store_id: game.store_id,
                        category: game.category,
                    },
                    game.gamename,
                    game.egs,
                    game.image_url,
                    None,
                )
            })
            .collect::<Vec<_>>();

        // WorkRegistrationService で一括登録
        let results = self.registrar.register(requests).await?;
        Ok(SyncGamesSummary {
            success_count: results.len() as u32,
            new_count: results.iter().filter(|result| result.is_new_work).count() as u32,
        })
    }
}
