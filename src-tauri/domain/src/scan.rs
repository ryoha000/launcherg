use derive_new::new;
use std::path::{Path, PathBuf};

// データモデル（段階型）
#[derive(new, Clone, Debug, PartialEq, Eq, Hash)]
pub struct WorkCandidate {
    pub path: PathBuf,
    pub kind: CandidateKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CandidateKind {
    Exe,
    Shortcut,
    Folder,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedWork {
    pub candidate: WorkCandidate,
    pub title: String,
    pub egs_id: Option<i32>,
    pub distance: f32,
    pub installation_root: Option<PathBuf>,
    pub observed_path: Option<PathBuf>,
    pub launch_target: Option<PathBuf>,
    pub review_reason: Option<String>,
    pub catalog_candidates: Vec<(i32, String)>,
    pub launch_candidates: Vec<PathBuf>,
}

impl ResolvedWork {
    pub fn new(candidate: WorkCandidate, title: String, egs_id: i32, distance: f32) -> Self {
        Self {
            candidate,
            title,
            egs_id: Some(egs_id),
            distance,
            installation_root: None,
            observed_path: None,
            launch_target: None,
            review_reason: None,
            catalog_candidates: Vec::new(),
            launch_candidates: Vec::new(),
        }
    }

    /// 同じゲーム一式の複数の発見経路をまとめる。推測したカタログIDを識別子にしない。
    pub fn local_key(&self) -> String {
        local_path_key(
            self.installation_root
                .as_deref()
                .or(self.launch_target.as_deref())
                .unwrap_or(&self.candidate.path),
        )
    }
}

pub fn local_path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

#[derive(new, Clone, Debug, PartialEq)]
pub struct PersistedWork {
    pub id: i64,
    pub resolved: ResolvedWork,
}

#[derive(new, Clone, Debug)]
pub struct ScanStats {
    pub found: usize,
    pub recognized: usize,
    pub persisted: usize,
    pub skipped: usize,
    pub duplicates: usize,
}

#[derive(new, Clone, Debug)]
pub struct ScanCache;

#[derive(new, Clone, Debug)]
pub struct ScanContext {
    pub started_at: std::time::Instant,
    pub stats: ScanStats,
    pub cache: ScanCache,
}

// ドメイン ポート（トレイト）
#[trait_variant::make(Send)]
#[mockall::automock]
pub trait FileSystem {
    fn walk_dir(
        &self,
        roots: &[PathBuf],
        exclude: Option<std::sync::Arc<crate::explored_cache::ExploredCache>>,
    ) -> anyhow::Result<Box<dyn Iterator<Item = WorkCandidate> + Send>>;
    fn stat(&self, path: &Path) -> anyhow::Result<std::fs::Metadata>;
}

// GameRecognizer は廃止

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait MetadataExtractor {
    fn enrich(&self, c: WorkCandidate) -> anyhow::Result<WorkCandidateOrResolvedWork>;
    /// 既存登録との保存先比較に使う。タイトルの推測には使わない。
    fn launch_target(&self, c: &WorkCandidate) -> Option<PathBuf>;
    /// ユーザーが選んだ実行ファイルをカタログなしで追加する。実在・形式・役割は検証する。
    fn manual_import(&self, candidate: WorkCandidate) -> anyhow::Result<ResolvedWork>;
}

/// 実行せずに取得できる、起動先と実行ファイルの情報。
#[derive(Clone, Debug)]
pub struct LaunchMetadata {
    pub target: PathBuf,
    pub product_name: String,
    pub file_description: String,
    pub has_arguments: bool,
    pub arguments: String,
    pub installed_product_name: Option<String>,
    pub installation: Option<GameInstallation>,
}

/// 実行ファイルと対応するデータ構成から確認したゲーム一式。
#[derive(Clone, Debug)]
pub struct GameInstallation {
    pub root: PathBuf,
    pub evidence: String,
    pub launch_candidates: Vec<PathBuf>,
}

/// 本体は確認済みだが、カタログまたは起動先の確認が必要な結果。
#[derive(Clone, Debug)]
pub struct RecognizedWork {
    pub candidate: WorkCandidate,
    pub title: String,
    pub root: PathBuf,
    /// 一致度・根拠で順位付け済み。先頭を暫定的な紐付け先として採用する。
    pub catalog_candidates: Vec<(i32, String)>,
    pub catalog_score: f32,
    pub launch_candidates: Vec<PathBuf>,
    pub launch_candidate: Option<WorkCandidate>,
    pub reason: String,
}

impl RecognizedWork {
    pub fn into_importable(self) -> ResolvedWork {
        let candidate = self
            .launch_candidate
            .unwrap_or_else(|| WorkCandidate::new(self.root.clone(), CandidateKind::Folder));
        let launch_target = (candidate.kind != CandidateKind::Folder)
            .then(|| self.launch_candidates.first().cloned())
            .flatten();
        let selected = self.catalog_candidates.first();
        let review_reason = if selected.is_some()
            && matches!(
                self.reason.as_str(),
                "ambiguous_title"
                    | "conflicting_evidence"
                    | "conflicting_title_variant"
                    | "no_full_title_evidence"
            ) {
            "provisional_catalog".to_owned()
        } else {
            self.reason
        };
        ResolvedWork {
            candidate,
            title: selected
                .map(|(_, title)| title.clone())
                .unwrap_or(self.title),
            egs_id: selected.map(|(id, _)| *id),
            distance: self.catalog_score,
            installation_root: Some(self.root),
            observed_path: Some(self.candidate.path),
            launch_target,
            review_reason: Some(review_reason),
            catalog_candidates: self.catalog_candidates,
            launch_candidates: self.launch_candidates,
        }
    }
}

#[mockall::automock]
pub trait LaunchMetadataReader: Send + Sync {
    /// 解決不能・非実行ファイルは自動同定の対象外。
    fn read(&self, candidate: &WorkCandidate) -> anyhow::Result<Option<LaunchMetadata>>;
}

pub enum WorkCandidateOrResolvedWork {
    Candidate(WorkCandidate),
    Recognized(RecognizedWork),
    Resolved(ResolvedWork),
}

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait DuplicateResolver {
    fn resolve(&self, items: Vec<ResolvedWork>) -> Vec<ResolvedWork>;
}
