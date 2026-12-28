use derive_new::new;
use std::collections::HashSet;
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
    let path = path.to_string_lossy();
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.contains('/') {
        trimmed.replace('/', "\\").to_lowercase()
    } else {
        trimmed.to_lowercase()
    }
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

pub type DirectoryProgress = std::sync::Arc<dyn Fn(&Path) + Send + Sync>;

/// 既存登録のパス、起動先またはその親が今回の候補と一致し得る場合だけ本体を検査する。
#[derive(Default)]
pub struct RegistrationScope {
    sources: HashSet<String>,
    roots: HashSet<String>,
    targets: HashSet<String>,
}

impl RegistrationScope {
    pub fn from_works(works: &[ResolvedWork]) -> Self {
        let mut scope = Self::default();
        for work in works {
            let source = work.observed_path.as_ref().unwrap_or(&work.candidate.path);
            scope.sources.insert(local_path_key(source));
            if let Some(root) = work
                .installation_root
                .as_deref()
                .or_else(|| work.candidate.path.parent())
            {
                scope.roots.insert(local_path_key(root));
            }
            if let Some(target) = &work.launch_target {
                scope.targets.insert(local_path_key(target));
            }
        }
        scope
    }

    pub fn needs_validation(&self, registered: &Path, target: &Path) -> bool {
        let key = local_path_key(registered);
        self.sources.contains(&key)
            || self.roots.contains(&key)
            || self.targets.contains(&local_path_key(target))
            || target
                .parent()
                .is_some_and(|p| self.roots.contains(&local_path_key(p)))
    }
}

// ドメイン ポート（トレイト）
#[trait_variant::make(Send)]
#[mockall::automock]
pub trait FileSystem {
    fn walk_dir(
        &self,
        roots: Vec<PathBuf>,
        exclude: Option<std::sync::Arc<crate::explored_cache::ExploredCache>>,
        progress: Option<DirectoryProgress>,
    ) -> anyhow::Result<Box<dyn Iterator<Item = WorkCandidate> + Send>>;
    fn stat(&self, path: &Path) -> anyhow::Result<std::fs::Metadata>;
}

// GameRecognizer は廃止

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait MetadataExtractor {
    fn enrich(&self, c: WorkCandidate) -> anyhow::Result<WorkCandidateOrResolvedWork>;
    /// 既存登録との保存先比較に使う。タイトルの推測には使わない。
    /// 解決できない候補は None とし、入力の件数と順序を保つ。
    fn launch_targets(
        &self,
        candidates: &[WorkCandidate],
        scope: &RegistrationScope,
    ) -> Vec<Option<PathBuf>>;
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
    /// ゲーム設定が宣言するタイトル。名称の照合は他の情報源と同じ経路で行う。
    pub config_titles: Vec<String>,
}

/// 本体は確認済みだが、カタログまたは起動先の確認が必要な結果。
#[derive(Clone, Debug, PartialEq)]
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

#[mockall::automock]
pub trait LaunchMetadataReader: Send + Sync {
    /// 解決不能・非実行ファイルは自動同定の対象外。
    fn read(&self, candidate: &WorkCandidate) -> anyhow::Result<Option<LaunchMetadata>>;

    /// 既存作品との照合には起動先だけが必要で、製品情報やゲーム構成の検査は不要。
    fn read_targets(
        &self,
        candidates: &[WorkCandidate],
        scope: &RegistrationScope,
    ) -> Vec<Option<PathBuf>> {
        candidates
            .iter()
            .map(|candidate| {
                self.read(candidate)
                    .ok()
                    .flatten()
                    .map(|metadata| metadata.target)
                    .filter(|target| scope.needs_validation(&candidate.path, target))
            })
            .collect()
    }
}

#[derive(Debug, PartialEq)]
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
