use domain::{
    game_matcher::{
        config::{INSTALL_HELPER_NAMES, NOT_GAME_TERMS},
        has_conflicting_title_variant, normalize, rank_scan_titles, GameMatcher,
    },
    scan::{
        CandidateKind, LaunchMetadataReader, MetadataExtractor, ResolvedWork, WorkCandidate,
        WorkCandidateOrResolvedWork,
    },
};
use std::{collections::HashSet, sync::Arc};

mod installation;
mod installed_products;
mod launch_metadata;
mod siglus;
pub(crate) use launch_metadata::version_strings;

/// 読み取り専用の比較実験に使う設定。本番はすべて false。
#[derive(Clone, Copy, Default)]
pub struct ScanExperimentOptions {
    pub fuzzy: bool,
    pub single_source: bool,
    pub allow_variant: bool,
    pub choose_best: bool,
    pub prefer_existing: bool,
    pub filter_helpers: bool,
}

pub fn windows_metadata_reader() -> Arc<dyn LaunchMetadataReader> {
    Arc::new(launch_metadata::WindowsLaunchMetadataReader::default())
}

#[derive(Default, serde::Serialize)]
pub struct ScanDiagnostic {
    target: Option<std::path::PathBuf>,
    reason: &'static str,
    evidence: Vec<MatchEvidence>,
    game_data: Option<String>,
    installation_root: Option<std::path::PathBuf>,
    launch_candidates: Vec<std::path::PathBuf>,
    attributes: Vec<String>,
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
    experiment_existing_ids: HashSet<i32>,
}

impl HeuristicMetadataExtractor {
    pub fn new(matcher: Arc<dyn GameMatcher + Send + Sync>) -> Self {
        Self::with_metadata_reader(
            matcher,
            Arc::new(launch_metadata::WindowsLaunchMetadataReader::default()),
        )
    }

    pub fn with_metadata_reader(
        matcher: Arc<dyn GameMatcher + Send + Sync>,
        metadata: Arc<dyn LaunchMetadataReader>,
    ) -> Self {
        Self {
            matcher,
            metadata,
            experiment_existing_ids: HashSet::new(),
        }
    }

    pub fn with_experiment_existing_ids(mut self, ids: impl IntoIterator<Item = i32>) -> Self {
        self.experiment_existing_ids = ids.into_iter().collect();
        self
    }

    /// 診断と本番の登録は同じ判定を使う。未確定の段階を結果に残す。
    pub fn diagnose(
        &self,
        candidate: WorkCandidate,
    ) -> (WorkCandidateOrResolvedWork, ScanDiagnostic) {
        self.diagnose_experiment(candidate, ScanExperimentOptions::default())
    }

    /// 本番登録を行わず、指定条件で判定だけを比較する。
    pub fn diagnose_experiment(
        &self,
        candidate: WorkCandidate,
        options: ScanExperimentOptions,
    ) -> (WorkCandidateOrResolvedWork, ScanDiagnostic) {
        let mut diagnostic = ScanDiagnostic {
            reason: "unavailable_executable",
            ..Default::default()
        };
        let result = self.identify(candidate, &mut diagnostic, options, true);
        (result, diagnostic)
    }

    fn identify(
        &self,
        candidate: WorkCandidate,
        diagnostic: &mut ScanDiagnostic,
        options: ScanExperimentOptions,
        record_details: bool,
    ) -> WorkCandidateOrResolvedWork {
        let Some(mut metadata) = self.metadata.read(&candidate).ok().flatten() else {
            return WorkCandidateOrResolvedWork::Candidate(candidate);
        };
        if record_details {
            diagnostic.target = Some(metadata.target.clone());
        }
        if options.filter_helpers
            && (experiment_helper(&candidate.path) || experiment_helper(&metadata.target))
        {
            diagnostic.reason = "experiment_helper";
            return WorkCandidateOrResolvedWork::Candidate(candidate);
        }
        // Windows InstallerのキャッシュやOSのシェル起動先を本体にしない。
        let lower_path = metadata
            .target
            .to_string_lossy()
            .replace('/', "\\")
            .to_lowercase();
        if [
            "\\windows\\installer\\",
            "\\windows\\system32\\",
            "\\windows\\syswow64\\",
        ]
        .iter()
        .any(|part| lower_path.contains(part))
        {
            diagnostic.reason = "system_program";
            return WorkCandidateOrResolvedWork::Candidate(candidate);
        }
        let mut installation = metadata.installation.take();
        if let Some(install) = installation.as_ref().filter(|_| record_details) {
            diagnostic.game_data = Some(install.evidence.clone());
            diagnostic.installation_root = Some(install.root.clone());
            diagnostic.launch_candidates = install.launch_candidates.clone();
        }
        let filename = metadata
            .target
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("");
        let shortcut = if candidate.kind == CandidateKind::Shortcut {
            candidate
                .path
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("")
        } else {
            ""
        };
        let excluded = |name: &str| {
            if name.is_empty() {
                return false;
            }
            if installation::is_helper(name)
                || INSTALL_HELPER_NAMES.iter().any(|n| {
                    name.eq_ignore_ascii_case(n)
                        || name.eq_ignore_ascii_case(n.trim_end_matches(".exe"))
                })
            {
                return true;
            }
            let normalized = normalize(name);
            NOT_GAME_TERMS.iter().any(|term| normalized.contains(term))
        };
        let helper =
            excluded(filename) || excluded(shortcut) || excluded(&metadata.file_description);
        if helper && installation.is_none() {
            diagnostic.reason = "helper_program";
            return WorkCandidateOrResolvedWork::Candidate(candidate);
        }
        let original_product = metadata.product_name.clone();
        let original_description = metadata.file_description.clone();
        let original_target = metadata.target.clone();
        let has_arguments = metadata.has_arguments;
        let self_argument = metadata
            .arguments
            .trim()
            .trim_matches('"')
            .eq_ignore_ascii_case(filename);
        let safe_menu_arguments = !has_arguments
            || metadata
                .arguments
                .trim()
                .eq_ignore_ascii_case("/FROM=startmenu");
        // リンク名と起動メニューの一致は、データ構成が判明した場合だけ選択に影響する。
        let shortcut_matches =
            if installation.is_some() && !shortcut.is_empty() && safe_menu_arguments {
                self.matcher.find_scan_candidates(&clean_shortcut(shortcut))
            } else {
                Vec::new()
            };
        let exact_shortcut = shortcut_matches.iter().any(|(_, score)| *score >= 1.0);
        let is_menu = exact_shortcut
            && installation::is_menu(
                &metadata
                    .target
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_lowercase(),
            );
        let menu_title_matches = exact_shortcut
            && (has_arguments || is_menu)
            && [
                metadata.product_name.as_str(),
                metadata.file_description.as_str(),
            ]
            .into_iter()
            .any(|name| {
                self.matcher
                    .find_scan_candidates(&clean_metadata(name))
                    .iter()
                    .any(|(game, score)| {
                        *score >= 1.0
                            && shortcut_matches.iter().any(|(other, confidence)| {
                                other.id == game.id && *confidence >= 1.0
                            })
                    })
            });
        // 正式名のリンクと起動メニューが一致するときだけメニューの引数を保全する。
        // 任意の引数や他のファイルを開く指定を、別の EXE に引き継がない。
        if let Some(install) = &mut installation {
            if !helper
                && exact_shortcut
                && ((!has_arguments && install.launch_candidates.contains(&metadata.target))
                    || (menu_title_matches && is_menu))
            {
                install.launch_candidates = vec![metadata.target.clone()];
            }
        }
        let mut launch_candidate = candidate.clone();
        let mut unavailable_launch = false;
        if let Some(install) = &installation {
            if install.launch_candidates.len() == 1 {
                let target = &install.launch_candidates[0];
                if target != &metadata.target {
                    let selected = WorkCandidate::new(target.clone(), CandidateKind::Exe);
                    if let Some(selected_metadata) = self.metadata.read(&selected).ok().flatten() {
                        metadata = selected_metadata;
                        launch_candidate = selected;
                    } else {
                        unavailable_launch = true;
                    }
                }
            }
        }
        if record_details {
            diagnostic.target = Some(metadata.target.clone());
            if let Some(install) = &installation {
                diagnostic.launch_candidates = install.launch_candidates.clone();
            }
        }
        let stem = metadata
            .target
            .file_stem()
            .and_then(|v| v.to_str())
            .unwrap_or("");
        let mut sources = vec![
            (
                1u8,
                "target_name",
                if generic_executable_name(stem) {
                    String::new()
                } else {
                    stem.to_owned()
                },
            ),
            (
                2,
                "shortcut_name",
                if helper {
                    String::new()
                } else {
                    clean_shortcut(shortcut)
                },
            ),
            (
                16,
                "installed_product",
                metadata.installed_product_name.clone().unwrap_or_default(),
            ),
            (4, "product_name", clean_metadata(&metadata.product_name)),
            (
                4,
                "file_description",
                clean_metadata(&metadata.file_description),
            ),
        ];
        if let Some(install) = &installation {
            for title in &install.config_titles {
                sources.push((32, "config_title", title.clone()));
            }
        }
        if !helper && metadata.target != original_target {
            sources.push((4, "product_name", clean_metadata(&original_product)));
            sources.push((4, "file_description", clean_metadata(&original_description)));
        }
        let dirs: Vec<_> = match &installation {
            Some(install)
                if install.root.file_name().is_some_and(|name| {
                    name.eq_ignore_ascii_case("data") || name.eq_ignore_ascii_case("bin")
                }) =>
            {
                install.root.ancestors().take(2).collect()
            }
            Some(install) => vec![install.root.as_path()],
            None => metadata.target.ancestors().skip(1).take(2).collect(),
        };
        for dir in dirs {
            if let Some(name) = dir.file_name().and_then(|name| name.to_str()) {
                if ![
                    "image",
                    "images",
                    "data",
                    "bin",
                    "assets",
                    "resources",
                    "plugins",
                    "system",
                ]
                .contains(&normalize(name).as_str())
                {
                    sources.push((8, "target_directory", name.to_owned()));
                }
            }
        }
        let mut found = Vec::new();
        let mut matched_directory = false;
        for (source, label, query) in sources {
            if query.is_empty() || source == 8 && matched_directory {
                continue;
            }
            let (clean, attributes) = domain::game_matcher::split_installation_annotations(&query);
            if record_details {
                diagnostic.attributes.extend(attributes);
            }
            let mut matches = self.matcher.find_scan_candidates(&clean);
            if options.fuzzy && matches.is_empty() {
                matches = self.matcher.find_candidates(std::slice::from_ref(&clean));
            }
            matched_directory |= source == 8 && !matches.is_empty();
            // 通常の登録で必要なのは、版や続編の矛盾を調べるための未一致の名前だけ。
            if record_details || matches.is_empty() {
                diagnostic.evidence.push(MatchEvidence {
                    source: label,
                    query,
                    candidates: matches
                        .iter()
                        .map(|(g, _)| (g.id, g.gamename.clone()))
                        .collect(),
                });
            }
            if !matches.is_empty() {
                found.push((source, matches));
            }
        }
        diagnostic.attributes.sort();
        diagnostic.attributes.dedup();
        let ranked = rank_scan_titles(&found, |id| {
            options.prefer_existing && self.experiment_existing_ids.contains(&id)
        });
        let max_score = ranked.max_score;
        let catalog = &ranked.catalog;
        let local_title = || {
            if !helper
                && !shortcut.is_empty()
                && !generic_executable_name(shortcut)
                && !looks_like_generated_name(shortcut)
            {
                return clean_shortcut(shortcut);
            }
            if let Some(name) = &metadata.installed_product_name {
                return name.clone();
            }
            installation
                .as_ref()
                .and_then(|i| {
                    if i.root.file_name().is_some_and(|n| {
                        ["data", "bin", "image", "images", "resource", "resources"]
                            .iter()
                            .any(|folder| n.eq_ignore_ascii_case(folder))
                    }) {
                        i.root.parent().and_then(|p| p.file_name())
                    } else {
                        i.root.file_name()
                    }
                })
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| stem.to_owned())
        };
        diagnostic.reason = if ranked.agreeing_ids == 0 && !catalog.is_empty() {
            "conflicting_evidence"
        } else if ranked.agreeing_ids > 1 {
            "ambiguous_title"
        } else if max_score < 1.0
            && (installation.is_none() || max_score < 0.9)
            && !(options.fuzzy && max_score > 0.8)
        {
            "no_full_title_evidence"
        } else {
            "recognized"
        };
        let chosen = if options.choose_best {
            catalog.first()
        } else {
            ranked.unique_match()
        };
        if let Some(game) = chosen.filter(|_| {
            max_score >= 1.0
                || installation.is_some() && max_score >= 0.9
                || options.fuzzy && max_score > 0.8
        }) {
            let sources = found
                .iter()
                .filter(|(_, matches)| matches.iter().any(|(g, _)| g.id == game.id))
                .fold(0u8, |bits, (source, _)| bits | source);
            if !options.allow_variant && diagnostic.evidence.iter().any(|evidence| {
                evidence.candidates.is_empty()
                    && has_conflicting_title_variant(&evidence.query, &game.gamename)
                    // パッケージの括弧書きは、製品名とリンク名等が一致する場合に限り補助情報にする。
                    && !(evidence.source == "target_directory" && has_packaging_note(&evidence.query) && (sources & !8).count_ones() >= 2)
            }) {
                diagnostic.reason = "conflicting_title_variant";
            } else if !options.single_source && installation.is_none() && sources.count_ones() < 2 {
                diagnostic.reason = "insufficient_independent_evidence";
            } else if has_arguments && !(self_argument && installation.as_ref().is_some_and(|i| i.launch_candidates.len() == 1) && original_target == metadata.target)
                && ((sources & (1 | 4 | 8 | 16 | 32)).count_ones() < 2 || original_target != metadata.target)
                && !(safe_menu_arguments && menu_title_matches && original_target == metadata.target && installation.is_some()) {
                diagnostic.reason = "unverified_launcher_arguments";
            } else if unavailable_launch {
                diagnostic.reason = "unavailable_launch_target";
            } else if installation.as_ref().is_some_and(|i| i.launch_candidates.len() != 1) {
                diagnostic.reason = "ambiguous_launch_target";
            }
            if diagnostic.reason == "recognized"
                || options.choose_best
                    && matches!(
                        diagnostic.reason,
                        "ambiguous_title" | "conflicting_evidence"
                    )
            {
                let mut work =
                    ResolvedWork::new(launch_candidate, game.gamename.clone(), game.id, max_score);
                work.installation_root = installation.as_ref().map(|i| i.root.clone());
                work.observed_path = Some(candidate.path.clone());
                work.launch_target = Some(metadata.target.clone());
                return WorkCandidateOrResolvedWork::Resolved(work);
            }
        }
        let fallback_title = local_title();
        match installation {
            Some(install) => {
                // カタログが曖昧でも、既に検証できた起動先を取り込みに使う。
                // 複数の起動先や未検証の引数がある場合も、作品そのものは登録する。
                let launch_verified = !unavailable_launch
                    && install.launch_candidates.len() == 1
                    && (!has_arguments
                        || original_target == metadata.target
                            && (self_argument || safe_menu_arguments && menu_title_matches));
                if !launch_verified
                    && matches!(
                        diagnostic.reason,
                        "ambiguous_title" | "no_full_title_evidence" | "recognized"
                    )
                {
                    diagnostic.reason = if unavailable_launch {
                        "unavailable_launch_target"
                    } else if install.launch_candidates.len() != 1 {
                        "ambiguous_launch_target"
                    } else {
                        "unverified_launcher_arguments"
                    };
                }
                WorkCandidateOrResolvedWork::Recognized(domain::scan::RecognizedWork {
                    candidate,
                    title: if catalog.len() == 1
                        && !matches!(
                            diagnostic.reason,
                            "conflicting_evidence" | "conflicting_title_variant"
                        ) {
                        catalog[0].gamename.clone()
                    } else {
                        fallback_title
                    },
                    root: install.root,
                    catalog_candidates: ranked
                        .catalog
                        .into_iter()
                        .map(|g| (g.id, g.gamename))
                        .collect(),
                    catalog_score: max_score,
                    launch_candidates: install.launch_candidates,
                    launch_candidate: launch_verified.then_some(launch_candidate),
                    reason: diagnostic.reason.to_owned(),
                })
            }
            None => WorkCandidateOrResolvedWork::Candidate(candidate),
        }
    }
}

fn generic_executable_name(name: &str) -> bool {
    let name = name.to_lowercase();
    installation::is_menu(&name)
        || [
            "game",
            "main",
            "run",
            "advhd",
            "bgi",
            "siglusengine",
            "cs2",
            "cmvs",
            "cmvs32",
            "cmvs64",
            "steam",
            "epicgameslauncher",
            "galaxyclient",
            "rundll32",
            "cmd",
            "powershell",
            "explorer",
            "nw",
        ]
        .contains(&name.as_str())
}

fn experiment_helper(path: &std::path::Path) -> bool {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    [
        "unins",
        "uninst",
        "_uninst",
        "vc_redist",
        "unitycrashhandler",
    ]
    .iter()
    .any(|prefix| stem.starts_with(prefix))
        || [
            "dxsetup",
            "supporttools",
            "filescheck",
            "filecheck",
            "filechk",
            "enginesetting",
            "updchk",
            "syscfg",
            "tracelog",
        ]
        .contains(&stem.as_str())
}

fn looks_like_generated_name(name: &str) -> bool {
    name.len() >= 32 && name.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn has_packaging_note(name: &str) -> bool {
    name.rsplit_once(['(', '（'])
        .and_then(|(_, note)| note.strip_suffix([')', '）']))
        .is_some_and(|note| {
            let note = note.to_lowercase();
            ["box", "pack", "パック", "セット"]
                .iter()
                .any(|word| note.ends_with(word))
        })
}

fn clean_metadata(name: &str) -> String {
    // 製品情報に付く役割名だけを除去する。任意の語や版名は削らない。
    let lower = name.to_lowercase();
    [
        " launcher",
        " 開始メニュー",
        " スタートアップ",
        " for windows",
    ]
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
    fn launch_targets(
        &self,
        candidates: &[WorkCandidate],
        scope: &domain::scan::RegistrationScope,
    ) -> Vec<Option<std::path::PathBuf>> {
        self.metadata.read_targets(candidates, scope)
    }
    fn enrich(&self, candidate: WorkCandidate) -> anyhow::Result<WorkCandidateOrResolvedWork> {
        Ok(self.identify(
            candidate,
            &mut ScanDiagnostic::default(),
            ScanExperimentOptions::default(),
            false,
        ))
    }
}

#[cfg(test)]
mod experiment_test;
#[cfg(test)]
mod recognition_test;
#[cfg(test)]
mod test;
