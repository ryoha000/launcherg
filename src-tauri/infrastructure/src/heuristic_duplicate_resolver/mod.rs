use domain::scan::{CandidateKind, DuplicateResolver, ResolvedWork};
use std::collections::{BTreeMap, BTreeSet};

pub struct HeuristicDuplicateResolver;

impl DuplicateResolver for HeuristicDuplicateResolver {
    fn resolve(&self, items: Vec<ResolvedWork>) -> Vec<ResolvedWork> {
        let mut groups: BTreeMap<String, Vec<ResolvedWork>> = BTreeMap::new();
        for item in items {
            groups.entry(item.local_key()).or_default().push(item);
        }
        groups
            .into_values()
            .map(|mut group| {
                // 同じ保存先では、カタログの確度と検証済みの起動先を優先する。
                // 最後のパス比較で、並列スキャンの完了順に結果が依存しないようにする。
                group.sort_by(|a, b| {
                    b.distance
                        .total_cmp(&a.distance)
                        .then_with(|| b.egs_id.is_some().cmp(&a.egs_id.is_some()))
                        .then_with(|| {
                            (a.candidate.kind == CandidateKind::Folder)
                                .cmp(&(b.candidate.kind == CandidateKind::Folder))
                        })
                        .then_with(|| {
                            (b.candidate.kind == CandidateKind::Shortcut)
                                .cmp(&(a.candidate.kind == CandidateKind::Shortcut))
                        })
                        .then_with(|| a.candidate.path.cmp(&b.candidate.path))
                });
                let top_ids: BTreeSet<_> = group
                    .iter()
                    .filter(|w| w.distance == group[0].distance)
                    .filter_map(|w| w.egs_id)
                    .collect();
                let catalogs: BTreeSet<_> = group
                    .iter()
                    .filter_map(|w| w.egs_id.map(|id| (id, w.title.clone())))
                    .chain(group.iter().flat_map(|w| w.catalog_candidates.clone()))
                    .collect();
                let mut best = group.remove(0);
                if top_ids.len() > 1 {
                    best.egs_id = None;
                    best.review_reason = Some("conflicting_evidence".into());
                    best.catalog_candidates = catalogs.into_iter().collect();
                    if let Some(name) = best.installation_root.as_ref().and_then(|p| p.file_name())
                    {
                        best.title = name.to_string_lossy().into_owned();
                    }
                }
                best
            })
            .collect()
    }
}

#[cfg(test)]
mod test;
