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
                if group.len() == 1 {
                    return group.pop().unwrap();
                }
                // 同じ保存先では、カタログの確度と検証済みの起動先を優先する。
                // 最後のパス比較で、並列スキャンの完了順に結果が依存しないようにする。
                let (position, best) = group
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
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
                            .then_with(|| a.egs_id.cmp(&b.egs_id))
                    })
                    .unwrap();
                let conflicting = best.egs_id.is_some()
                    && group.iter().any(|work| {
                        work.distance == best.distance
                            && work.egs_id.is_some()
                            && work.egs_id != best.egs_id
                    });
                let mut best = group.swap_remove(position);
                if conflicting {
                    let mut catalogs = BTreeSet::new();
                    catalogs.extend(best.catalog_candidates.drain(..));
                    if let Some(id) = best.egs_id {
                        catalogs.insert((id, best.title.clone()));
                    }
                    for work in group {
                        if let Some(id) = work.egs_id {
                            catalogs.insert((id, work.title));
                        }
                        catalogs.extend(work.catalog_candidates);
                    }
                    best.review_reason = Some("provisional_catalog".into());
                    best.catalog_candidates = catalogs.into_iter().collect();
                }
                best
            })
            .collect()
    }
}

#[cfg(test)]
mod test;
