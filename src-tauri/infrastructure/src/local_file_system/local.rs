use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use domain::explored_cache::ExploredCache;
use domain::scan::{CandidateKind, DirectoryProgress, FileSystem, WorkCandidate};

#[derive(Clone, Default)]
pub struct LocalFileSystem;

struct Search {
    roots: HashSet<PathBuf>,
    exclude: Option<Arc<ExploredCache>>,
    progress: Option<DirectoryProgress>,
    output: mpsc::SyncSender<WorkCandidate>,
}

impl Search {
    fn visit<'a>(&'a self, scope: &rayon::Scope<'a>, dir: &Path) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        if let Some(progress) = &self.progress {
            progress(dir);
        }
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let path = entry.path();
                // 明示された子ルートは独立して探索する。配下のリンクは再帰しない。
                if !self.roots.contains(&path) {
                    scope.spawn(move |s| self.visit(s, &path));
                }
            } else if let Some(candidate) = candidate_kind(&entry.file_name()) {
                let path = entry.path();
                if self.roots.contains(&path) || (kind.is_symlink() && path.is_dir()) {
                    continue;
                }
                if !self.send(path, candidate) {
                    return;
                }
            }
        }
    }

    fn send(&self, path: PathBuf, kind: CandidateKind) -> bool {
        if self
            .exclude
            .as_ref()
            .is_some_and(|cache| cache.contains(path.to_string_lossy().as_ref()))
        {
            return true;
        }
        self.output.send(WorkCandidate::new(path, kind)).is_ok()
    }
}

fn candidate_kind(name: &std::ffi::OsStr) -> Option<CandidateKind> {
    let suffix = name.as_encoded_bytes().last_chunk::<4>()?;
    if suffix.eq_ignore_ascii_case(b".exe") {
        Some(CandidateKind::Exe)
    } else if suffix.eq_ignore_ascii_case(b".lnk") {
        Some(CandidateKind::Shortcut)
    } else {
        None
    }
}

impl FileSystem for LocalFileSystem {
    fn walk_dir(
        &self,
        roots: Vec<PathBuf>,
        exclude: Option<Arc<ExploredCache>>,
        progress: Option<DirectoryProgress>,
    ) -> anyhow::Result<Box<dyn Iterator<Item = WorkCandidate> + Send>> {
        // HDD での同時読み取りを抑え、判定側が詰まったときは列挙も待機する。
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build()?;
        let (output, input) = mpsc::sync_channel(256);
        let search = Search {
            roots: roots.into_iter().collect(),
            exclude,
            progress,
            output,
        };
        pool.spawn(move || {
            rayon::scope(|scope| {
                for root in &search.roots {
                    let search = &search;
                    scope.spawn(move |s| {
                        if root.is_dir() {
                            search.visit(s, root);
                        } else if let Some(kind) = root.file_name().and_then(candidate_kind) {
                            if root.is_file() {
                                search.send(root.clone(), kind);
                            }
                        }
                    });
                }
            });
        });
        Ok(Box::new(input.into_iter()))
    }

    fn stat(&self, path: &Path) -> anyhow::Result<std::fs::Metadata> {
        Ok(fs::metadata(path)?)
    }
}
