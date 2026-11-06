use domain::{
    game_matcher::{
        config::{INSTALL_HELPER_NAMES, NOT_GAME_TERMS},
        has_conflicting_title_variant, normalize, GameMatcher,
    },
    scan::{
        CandidateKind, LaunchMetadataReader, MetadataExtractor, ResolvedWork, WorkCandidate,
        WorkCandidateOrResolvedWork,
    },
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

mod launch_metadata;

#[derive(serde::Serialize)]
pub struct ScanDiagnostic {
    target: Option<std::path::PathBuf>,
    reason: &'static str,
    evidence: Vec<MatchEvidence>,
}

#[derive(serde::Serialize)]
struct MatchEvidence {
    source: &'static str,
    query: String,
    candidates: Vec<(i32, String)>,
}

pub struct HeuristicMetadataExtractor {
    matcher: Arc<dyn GameMatcher + Send + Sync>,
    metadata: Arc<dyn LaunchMetadataReader>,
}

impl HeuristicMetadataExtractor {
    pub fn new(matcher: Arc<dyn GameMatcher + Send + Sync>) -> Self {
        Self::with_metadata_reader(
            matcher,
            Arc::new(launch_metadata::WindowsLaunchMetadataReader),
        )
    }

    pub fn with_metadata_reader(
        matcher: Arc<dyn GameMatcher + Send + Sync>,
        metadata: Arc<dyn LaunchMetadataReader>,
    ) -> Self {
        Self { matcher, metadata }
    }

    fn identify(
        &self,
        candidate: &WorkCandidate,
        diagnostic: &mut ScanDiagnostic,
    ) -> Option<(domain::all_game_cache::AllGameCacheOne, f32)> {
        let metadata = self.metadata.read(candidate).ok()??;
        diagnostic.target = Some(metadata.target.clone());
        diagnostic.reason = "helper_program";
        let filename = metadata.target.file_name()?.to_str()?;
        // 補助ツールの既存除外は防御として残すが、採用根拠には使わない。
        if INSTALL_HELPER_NAMES
            .iter()
            .any(|name| filename.eq_ignore_ascii_case(name))
        {
            return None;
        }
        let stem = metadata.target.file_stem()?.to_str()?;
        let shortcut = if candidate.kind == CandidateKind::Shortcut {
            candidate.path.file_stem()?.to_str()?
        } else {
            ""
        };
        if INSTALL_HELPER_NAMES
            .iter()
            .any(|name| shortcut.eq_ignore_ascii_case(name.strip_suffix(".exe").unwrap_or(name)))
        {
            return None;
        }
        if [stem, shortcut, &metadata.file_description]
            .iter()
            .any(|text| {
                let text = normalize(text);
                NOT_GAME_TERMS.iter().any(|term| text.contains(term))
            })
        {
            return None;
        }

        // 同じ情報の重複（製品名と説明、親と祖父母）は独立した根拠として数えない。
        let mut sources = vec![
            (1u8, "target_name", stem.to_owned()),
            (2, "shortcut_name", clean_shortcut(shortcut)),
            (4, "product_name", metadata.product_name),
            (4, "file_description", metadata.file_description),
        ];
        for dir in metadata.target.ancestors().skip(1).take(2) {
            if let Some(name) = dir.file_name().and_then(|name| name.to_str()) {
                sources.push((8, "target_directory", name.to_owned()));
            }
        }
        let mut intersection: Option<HashSet<i32>> = None;
        let mut evidence = HashMap::new();
        let mut matched_directory = false;
        diagnostic.reason = "no_title_match";
        for (source, label, mut query) in sources {
            // 作品のフォルダが見つかったら、その上のメーカー名は照合しない。
            if source == 8 && matched_directory {
                continue;
            }
            if query.is_empty() {
                continue;
            }
            let mut matches = self.matcher.find_scan_candidates(&query);
            if matches.is_empty() && source == 4 {
                query = clean_metadata(&query);
                matches = self.matcher.find_scan_candidates(&query);
            }
            diagnostic.evidence.push(MatchEvidence {
                source: label,
                query,
                candidates: matches
                    .iter()
                    .map(|(game, _)| (game.id, game.gamename.clone()))
                    .collect(),
            });
            if matches.is_empty() {
                continue;
            }
            matched_directory |= source == 8;
            let ids: HashSet<i32> = matches.iter().map(|(game, _)| game.id).collect();
            intersection = Some(match intersection {
                Some(previous) => previous.intersection(&ids).copied().collect(),
                None => ids,
            });
            for (game, score) in matches {
                let entry = evidence.entry(game.id).or_insert((game, score, 0u8));
                entry.1 = entry.1.max(score);
                entry.2 |= source;
            }
        }
        let ids = intersection?;
        if ids.len() != 1 {
            diagnostic.reason = if ids.is_empty() {
                "conflicting_evidence"
            } else {
                "ambiguous_title"
            };
            return None;
        }
        let (game, score, sources) = evidence.remove(ids.iter().next()?)?;
        if diagnostic.evidence.iter().any(|evidence| {
            evidence.candidates.is_empty()
                && has_conflicting_title_variant(&evidence.query, &game.gamename)
        }) {
            diagnostic.reason = "conflicting_title_variant";
            return None;
        }
        // 英語略称・主題の省略形だけが揃っても、別作品の短い名前かもしれない。
        if score < 1.0 {
            diagnostic.reason = "no_full_title_evidence";
            return None;
        }
        diagnostic.reason = "insufficient_independent_evidence";
        if sources.count_ones() < 2 {
            return None;
        }
        // 引数で別の対象を開く汎用ランチャーの誤認を避ける。
        // 引数があっても実体側の根拠が2種類そろうゲームは認識できる。
        if metadata.has_arguments && (sources & (1 | 4 | 8)).count_ones() < 2 {
            diagnostic.reason = "unverified_launcher_arguments";
            return None;
        }
        diagnostic.reason = "recognized";
        Some((game, score))
    }

    /// DB を変更せず、保留理由と採用根拠も取得する診断用入口。
    pub fn diagnose(
        &self,
        candidate: WorkCandidate,
    ) -> (WorkCandidateOrResolvedWork, ScanDiagnostic) {
        let mut diagnostic = ScanDiagnostic {
            target: None,
            reason: "unavailable_executable",
            evidence: Vec::new(),
        };
        let result = match self.identify(&candidate, &mut diagnostic) {
            Some((game, score)) => WorkCandidateOrResolvedWork::Resolved(ResolvedWork::new(
                candidate,
                game.gamename,
                game.id,
                score,
            )),
            None => WorkCandidateOrResolvedWork::Candidate(candidate),
        };
        (result, diagnostic)
    }
}

fn clean_metadata(name: &str) -> String {
    // 製品情報に付く役割名だけを除去する。任意の語や版名は削らない。
    let lower = name.to_lowercase();
    [" launcher", " 開始メニュー", " for windows"]
        .iter()
        .find_map(|suffix| {
            lower
                .ends_with(suffix)
                .then(|| name.get(..name.len().saturating_sub(suffix.len())))
                .flatten()
        })
        .unwrap_or(name)
        .to_owned()
}

fn clean_shortcut(name: &str) -> String {
    // 起動動作を表す末尾だけを除去。作品の版・続編は削らない。
    ["を起動", "の起動"]
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))
        .unwrap_or(name)
        .to_owned()
}

impl MetadataExtractor for HeuristicMetadataExtractor {
    fn enrich(&self, candidate: WorkCandidate) -> anyhow::Result<WorkCandidateOrResolvedWork> {
        Ok(self.diagnose(candidate).0)
    }
}

#[cfg(test)]
mod test;
