use std::path::Path;

use domain::game_matcher::registration_title_score;
use domain::{
    repository::{
        works::{WorkRegistrationCandidate, WorkRepository},
        RepositoriesExt,
    },
    service::work_registration::{UniqueWorkKey, WorkRegistrationRequest},
    works::Work,
    StrId,
};

use crate::heuristic_metadata_extractor::version_strings;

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
    let Some(egs_id) = request.keys.iter().find_map(|key| match key {
        UniqueWorkKey::ErogamescapeId(id) => Some(*id),
        _ => None,
    }) else {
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
