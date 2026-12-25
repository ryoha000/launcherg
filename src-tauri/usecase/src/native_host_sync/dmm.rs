use super::*;
use std::collections::HashSet;

impl<M, R, RS> NativeHostSyncUseCase<M, R, RS>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    RS: domain::service::work_registration::WorkRegistrationService + Send + Sync + 'static,
{
    /// DMM のゲーム情報を同期する。
    /// - 既存チェック: `(store_id, category, subcategory)` が存在すればスキップ（冪等）
    /// - 親 pack は作品として登録せず、子作品の登録時に親 pack の DMM キーをそのまま保存する
    /// - `egs: Some` の場合、EGS に紐づく要素を用意・更新した上で DMM マッピングを upsert
    /// - `egs: None` の場合、登録処理で購入作品名をローカルカタログと照合する
    pub async fn sync_dmm_games(
        &self,
        games: Vec<DmmSyncGameParam>,
    ) -> anyhow::Result<SyncGamesSummary> {
        log::info!("sync_dmm_games start: {}", games.len());

        // 旧拡張が親と子を一緒に送った場合も、親を作品として登録しない。
        // キーを借用して重複判定した後、元の文字列をそのまま登録に渡す。
        let keep: Vec<_> = {
            let parent_keys: HashSet<_> = games
                .iter()
                .filter_map(|game| game.parent_pack.as_ref())
                .map(|p| (&p.store_id, &p.category, &p.subcategory))
                .collect();
            let mut seen = HashSet::with_capacity(games.len());
            games
                .iter()
                .map(|game| {
                    let key = (&game.store_id, &game.category, &game.subcategory);
                    !parent_keys.contains(&key) && seen.insert(key)
                })
                .collect()
        };
        let requests = games
            .into_iter()
            .zip(keep)
            .filter(|(_, keep)| *keep)
            .map(|(game, _)| {
                store_request(
                    UniqueWorkKey::Dmm {
                        store_id: game.store_id,
                        category: game.category,
                        subcategory: game.subcategory,
                    },
                    game.gamename,
                    game.egs,
                    game.image_url,
                    game.parent_pack,
                )
            })
            .collect::<Vec<_>>();

        log::info!("sync_dmm_games unique count: {}", requests.len());
        let results = if requests.is_empty() {
            Vec::new()
        } else {
            self.registrar.register(requests).await?
        };
        Ok(SyncGamesSummary {
            success_count: results.len() as u32,
            new_count: results.iter().filter(|result| result.is_new_work).count() as u32,
        })
    }
}
