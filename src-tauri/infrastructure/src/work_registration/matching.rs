use std::collections::{HashMap, HashSet};
use std::path::Path;

use domain::game_matcher::{
    config::IGNORE_GAME_ID, registration_title_score, resolve_purchase_title, ScanTitleIndex,
};
use domain::repository::all_game_cache::AllGameCacheRepository;
use domain::{
    repository::{
        works::{NewStoreWork, WorkRegistrationCandidate, WorkRepository},
        RepositoriesExt,
    },
    service::work_registration::{UniqueWorkKey, WorkRegistrationRequest},
    works::Work,
    StrId,
};

use crate::heuristic_metadata_extractor::version_strings;

/// トランザクション内で参照する商品と作品の対応。後続のリクエストにも直前の変更を反映する。
#[derive(Default)]
pub(super) struct StoreOwners {
    dmm: HashMap<String, (StrId<Work>, UniqueWorkKey)>,
    dlsite: HashMap<String, (StrId<Work>, UniqueWorkKey)>,
    linked: HashMap<String, i32>,
    unmapped_ids: HashSet<i32>,
    pending: Vec<NewStoreWork>,
}

impl StoreOwners {
    pub(super) async fn load(
        repos: &impl RepositoriesExt,
        requests: &[WorkRegistrationRequest],
    ) -> anyhow::Result<(Self, Vec<Option<i32>>)> {
        let mut owners = Self::default();
        let mut dmm = Vec::new();
        let mut dlsite = Vec::new();
        for key in requests.iter().flat_map(|req| &req.keys) {
            match key {
                UniqueWorkKey::Dmm { store_id, .. } => dmm.push(store_id.clone()),
                UniqueWorkKey::Dlsite { store_id, .. } => dlsite.push(store_id.clone()),
                UniqueWorkKey::ErogamescapeId(_) => {}
            }
        }
        for row in repos.work().find_store_registrations(dmm, dlsite).await? {
            if let Some(id) = row.erogamescape_id {
                owners.linked.insert(row.work_id.value.clone(), id);
            }
            owners.record(&row.key, &row.work_id);
        }

        // ストアにIDがなくても、タイトルから補った分を含めて照合候補を一括確認する。
        let inferred = owners.infer_catalog_ids(repos, requests).await?;
        if requests.len() > 1 {
            let ids: Vec<_> = requests
                .iter()
                .zip(&inferred)
                .filter(|(req, _)| owners.owner(req).is_none())
                .filter_map(|(req, id)| catalog_id(req).or(*id))
                .collect();
            if !ids.is_empty() {
                let mapped = repos.work().find_work_ids_by_erogamescape_ids(&ids).await?;
                owners.unmapped_ids.extend(ids);
                for (id, _) in mapped {
                    owners.unmapped_ids.remove(&id);
                }
            }
        }
        Ok((owners, inferred))
    }

    async fn infer_catalog_ids(
        &self,
        repos: &impl RepositoriesExt,
        requests: &[WorkRegistrationRequest],
    ) -> anyhow::Result<Vec<Option<i32>>> {
        let titles: Vec<_> = requests
            .iter()
            .enumerate()
            .filter(|(_, req)| {
                !req.keys.is_empty()
                    && catalog_id(req).is_none()
                    && self.owner(req).and_then(|id| self.linked_id(id)).is_none()
            })
            .map(|(i, req)| (i, req.insert.title.clone()))
            .collect();
        let mut ids = vec![None; requests.len()];
        if !titles.is_empty() {
            let catalog = repos.all_game_cache().get_all().await?;
            if !catalog.is_empty() {
                ids = tokio::task::spawn_blocking(move || {
                    let index =
                        ScanTitleIndex::from_shared(std::sync::Arc::new(catalog), &IGNORE_GAME_ID);
                    for (i, title) in titles {
                        ids[i] = resolve_purchase_title(index.find(&title));
                    }
                    ids
                })
                .await?;
            }
        }
        Ok(ids)
    }

    /// 単独の商品で既存作品との照合が不要な場合だけまとめる。後続のリクエストからは
    /// 直ちに参照できるようにし、同一商品、同一カタログIDの再登場時には通常の照合に戻す。
    pub(super) fn stage_new(&mut self, req: &WorkRegistrationRequest) -> Option<StrId<Work>> {
        if req.insert.path.is_some() || req.insert.parent_pack_dmm_key.is_some() {
            return None;
        }
        let key = match req.keys.as_slice() {
            [key] => key,
            [key, UniqueWorkKey::ErogamescapeId(_)] if self.has_no_candidates(req) => key,
            _ => return None,
        };
        if matches!(key, UniqueWorkKey::ErogamescapeId(_)) || self.get(key).is_some() {
            return None;
        }
        let id = StrId::new(uuid::Uuid::new_v4().to_string());
        for key in &req.keys {
            self.record(key, &id);
        }
        self.pending.push(NewStoreWork {
            work: Work::new(id.clone(), req.insert.title.clone()),
            key: key.clone(),
            erogamescape_id: catalog_id(req),
        });
        Some(id)
    }

    pub(super) async fn flush(&mut self, repos: &impl RepositoriesExt) -> anyhow::Result<()> {
        if !self.pending.is_empty() {
            repos
                .work()
                .insert_store_works(std::mem::take(&mut self.pending))
                .await?;
        }
        Ok(())
    }

    pub(super) fn get(&self, key: &UniqueWorkKey) -> Option<&(StrId<Work>, UniqueWorkKey)> {
        match key {
            UniqueWorkKey::Dmm { store_id, .. } => self.dmm.get(store_id),
            UniqueWorkKey::Dlsite { store_id, .. } => self.dlsite.get(store_id),
            UniqueWorkKey::ErogamescapeId(_) => None,
        }
    }

    pub(super) fn owner(&self, req: &WorkRegistrationRequest) -> Option<&StrId<Work>> {
        req.keys
            .iter()
            .find_map(|key| self.get(key).map(|(id, _)| id))
    }

    pub(super) fn linked_id(&self, work: &StrId<Work>) -> Option<i32> {
        self.linked.get(&work.value).copied()
    }

    pub(super) fn has_no_candidates(&self, req: &WorkRegistrationRequest) -> bool {
        catalog_id(req).is_some_and(|id| self.unmapped_ids.contains(&id))
    }

    pub(super) fn record(&mut self, key: &UniqueWorkKey, work: &StrId<Work>) {
        match key {
            UniqueWorkKey::Dmm { store_id, .. } => {
                self.dmm
                    .insert(store_id.clone(), (work.clone(), key.clone()));
            }
            UniqueWorkKey::Dlsite { store_id, .. } => {
                self.dlsite
                    .insert(store_id.clone(), (work.clone(), key.clone()));
            }
            UniqueWorkKey::ErogamescapeId(id) => {
                self.linked.insert(work.value.clone(), *id);
                self.unmapped_ids.remove(id);
            }
        }
    }
}

fn catalog_id(request: &WorkRegistrationRequest) -> Option<i32> {
    request.keys.iter().find_map(|key| match key {
        UniqueWorkKey::ErogamescapeId(id) => Some(*id),
        _ => None,
    })
}

pub(crate) fn local_match_score(store_title: &str, paths: &[Option<&str>]) -> u8 {
    paths
        .iter()
        .flatten()
        .map(|path| {
            let mut parts = path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']);
            let name = parts.next().unwrap_or_default();
            let Some((stem, extension)) = name.rsplit_once('.') else {
                return registration_title_score(name, store_title);
            };
            let is_exe = extension.eq_ignore_ascii_case("exe");
            if !is_exe && !extension.eq_ignore_ascii_case("lnk") {
                return registration_title_score(name, store_title);
            }
            let by_path = registration_title_score(stem, store_title).max(
                registration_title_score(parts.next().unwrap_or_default(), store_title),
            );
            if by_path == 0 && is_exe {
                if let Ok((product, description)) = version_strings(Path::new(path)) {
                    return registration_title_score(&product, store_title)
                        .max(registration_title_score(&description, store_title));
                }
            }
            by_path
        })
        .max()
        .unwrap_or(0)
}

pub(crate) fn best_match(
    candidates: &[WorkRegistrationCandidate],
    score: impl Fn(&WorkRegistrationCandidate) -> u8,
) -> Option<&WorkRegistrationCandidate> {
    let mut best = None;
    let mut highest_score = 0;
    for candidate in candidates {
        let score = score(candidate);
        if score > highest_score {
            highest_score = score;
            best = Some(candidate);
        } else if score == highest_score {
            best = None;
        }
    }
    best
}

pub(super) async fn find_catalog_match(
    repos: &impl RepositoriesExt,
    request: &WorkRegistrationRequest,
) -> anyhow::Result<Option<StrId<Work>>> {
    let Some(egs_id) = catalog_id(request) else {
        return Ok(None);
    };
    let candidates = repos.work().find_registration_candidates(egs_id).await?;
    let is_store_request = request.keys.iter().any(|key| {
        matches!(
            key,
            UniqueWorkKey::Dmm { .. } | UniqueWorkKey::Dlsite { .. }
        )
    });
    if !is_store_request {
        // 手動登録はユーザーが選択したカタログIDで照合する。
        return Ok(best_match(&candidates, |_| 1).map(|candidate| candidate.work_id.clone()));
    }

    let title = &request.insert.title;
    let existing_store = best_match(&candidates, |candidate| {
        if candidate.has_local {
            0
        } else {
            registration_title_score(title, &candidate.title)
        }
    });
    let result = existing_store.or_else(|| {
        best_match(&candidates, |candidate| {
            local_match_score(
                title,
                &[
                    candidate.local_source.as_deref(),
                    candidate.install_path.as_deref(),
                ],
            )
        })
    });
    Ok(result.map(|candidate| candidate.work_id.clone()))
}
