use std::fs;
use std::path::{Path, PathBuf};

use domain::explored_cache::ExploredCache;
use domain::scan::{CandidateKind, FileSystem, WorkCandidate};
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct LocalFileSystem;

impl FileSystem for LocalFileSystem {
    fn walk_dir(
        &self,
        roots: Vec<PathBuf>,
        exclude: Option<Arc<ExploredCache>>,
    ) -> anyhow::Result<Box<dyn Iterator<Item = WorkCandidate> + Send>> {
        // ストリーミングで返す（全件 collect しない）
        let iter = roots.into_iter().flat_map(move |root| {
            let exclude = exclude.clone();
            walkdir::WalkDir::new(root)
                .into_iter()
                .filter_map(Result::ok)
                .filter_map(move |entry| {
                    // 対象外の素材ファイルは、パスの変換・複製・追加のメタデータ取得を行わない。
                    let suffix = entry.file_name().as_encoded_bytes().last_chunk::<4>()?;
                    let kind = if suffix.eq_ignore_ascii_case(b".exe") {
                        CandidateKind::Exe
                    } else if suffix.eq_ignore_ascii_case(b".lnk") {
                        CandidateKind::Shortcut
                    } else {
                        return None;
                    };
                    let file_type = entry.file_type();
                    if file_type.is_dir() || (file_type.is_symlink() && entry.path().is_dir()) {
                        return None;
                    }
                    if exclude
                        .as_ref()
                        .is_some_and(|set| set.contains(entry.path().to_string_lossy().as_ref()))
                    {
                        return None;
                    }
                    Some(WorkCandidate::new(entry.into_path(), kind))
                })
        });
        Ok(Box::new(iter))
    }

    fn stat(&self, path: &Path) -> anyhow::Result<std::fs::Metadata> {
        Ok(fs::metadata(path)?)
    }
}
