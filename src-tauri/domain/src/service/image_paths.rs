use super::save_path_resolver::SavePathResolver;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// 一覧処理の間だけ保存先を索引化する。設定変更や新しい画像は次の取得に反映される。
pub struct ImagePaths {
    current: Directory,
    legacy: Option<Directory>,
    extensions: &'static [&'static str],
}

struct Directory {
    path: PathBuf,
    files: Option<HashSet<String>>,
}

impl Directory {
    fn new(path: PathBuf, count: usize) -> Self {
        // 少数の問い合わせや列挙できない保存先では、個別にファイルを確認する。
        let files = if count >= 64 {
            match Self::file_names(&path) {
                Ok(files) => Some(files),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(HashSet::new()),
                Err(_) => None,
            }
        } else {
            None
        };
        Self { path, files }
    }

    fn file_names(path: &Path) -> std::io::Result<HashSet<String>> {
        let mut files = HashSet::new();
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_file() || (kind.is_symlink() && entry.path().is_file()) {
                if let Ok(mut name) = entry.file_name().into_string() {
                    if cfg!(windows) {
                        name.make_ascii_lowercase();
                    }
                    files.insert(name);
                }
            }
        }
        Ok(files)
    }

    fn contains(&self, name: &str) -> bool {
        if let Some(files) = &self.files {
            if !cfg!(windows) {
                return files.contains(name);
            }
            if name.is_ascii() {
                return files.contains(name)
                    || (name.bytes().any(|b| b.is_ascii_uppercase())
                        && files.contains(&name.to_ascii_lowercase()));
            }
        }
        self.path.join(name).is_file()
    }
}

impl ImagePaths {
    pub fn thumbnails(resolver: &dyn SavePathResolver, count: usize) -> Self {
        Self::new(
            resolver.thumbnails_dir().into(),
            PathBuf::from(resolver.root_dir()).join("thumbnails"),
            &["webp", "png"],
            count,
        )
    }

    pub fn icons(resolver: &dyn SavePathResolver, count: usize) -> Self {
        Self::new(
            resolver.icons_dir().into(),
            PathBuf::from(resolver.root_dir()).join("game-icons"),
            &["png"],
            count,
        )
    }

    fn new(
        current: PathBuf,
        legacy: PathBuf,
        extensions: &'static [&'static str],
        count: usize,
    ) -> Self {
        let legacy = (current != legacy).then(|| Directory::new(legacy, count));
        Self {
            current: Directory::new(current, count),
            legacy,
            extensions,
        }
    }

    fn candidates(&self) -> impl Iterator<Item = (&Directory, &'static str)> {
        std::iter::once(&self.current)
            .chain(self.legacy.iter())
            .flat_map(|directory| {
                self.extensions
                    .iter()
                    .map(move |extension| (directory, *extension))
            })
    }

    /// 一覧で共用する保存先。要素の位置はこのスナップショット内だけで有効。
    pub fn locations(&self) -> impl Iterator<Item = (&Path, &'static str)> {
        self.candidates()
            .map(|(dir, ext)| (dir.path.as_path(), ext))
    }

    fn locate(&self, id: &str) -> Option<(usize, &Path, String)> {
        for (index, (directory, extension)) in self.candidates().enumerate() {
            if directory.files.as_ref().is_some_and(HashSet::is_empty) {
                continue;
            }
            let name = format!("{id}.{extension}");
            if directory.contains(&name) {
                return Some((index, &directory.path, name));
            }
        }
        None
    }

    pub fn existing_index(&self, id: &str) -> Option<usize> {
        self.locate(id).map(|(index, _, _)| index)
    }

    pub fn existing(&self, id: &str) -> Option<PathBuf> {
        self.locate(id).map(|(_, dir, name)| dir.join(name))
    }

    pub fn destination(&self, id: &str) -> PathBuf {
        self.current
            .path
            .join(format!("{id}.{}", self.extensions[0]))
    }
}

#[cfg(test)]
#[path = "image_paths_test.rs"]
mod tests;
