use super::config::{is_not_game, remove_unnecessary_words};
use super::normalizer::normalize;

/// ファイルパスから抽出されるマッチング用の情報
#[derive(Debug, Clone, PartialEq)]
pub struct FileMatchingInfo {
    /// 正規化済みファイル名（拡張子なし、不要語句除去済み）
    pub filename: String,
    /// 正規化済み親ディレクトリ名
    pub parent_dir: String,
    /// ファイル名のマッチングをスキップするかどうか
    /// "game"や"start"など汎用的すぎる名前の場合はtrue
    pub skip_filename: bool,
}

/// ファイル名から拡張子を除去
pub fn get_file_name_without_extension<P>(file_path: P) -> Option<String>
where
    P: AsRef<std::path::Path>,
{
    file_path
        .as_ref()
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
}

/// ファイルパスからマッチング用の情報を抽出
pub fn extract_file_info<P>(filepath: P) -> anyhow::Result<FileMatchingInfo>
where
    P: AsRef<std::path::Path>,
{
    let filepath = filepath.as_ref();
    let parent_dir = filepath
        .parent()
        .and_then(std::path::Path::file_name)
        .map(|name| normalize(&name.to_string_lossy()))
        .ok_or_else(|| anyhow::anyhow!("cannot get parent directory"))?;

    let normalized_filename = filepath
        .file_stem()
        .map(|name| normalize(&name.to_string_lossy()))
        .ok_or_else(|| anyhow::anyhow!("cannot get filename"))?;

    // ゲーム以外のファイルは除外
    if is_not_game(&parent_dir) {
        return Err(anyhow::anyhow!("parent_dir is not a game. {}", parent_dir));
    }
    if is_not_game(&normalized_filename) {
        return Err(anyhow::anyhow!(
            "file is not a game. {}",
            normalized_filename
        ));
    }

    // 不要な語句を除去
    let cleaned_filename = remove_unnecessary_words(&normalized_filename);

    // 汎用的すぎるファイル名の場合はファイル名マッチングをスキップ
    let skip_filename = cleaned_filename == "game" || cleaned_filename == "start";

    Ok(FileMatchingInfo {
        filename: cleaned_filename,
        parent_dir,
        skip_filename,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_file_name_without_extension() {
        assert_eq!(
            get_file_name_without_extension("C:\\test\\game.exe"),
            Some("game".to_string())
        );
        assert_eq!(
            get_file_name_without_extension("/test/file.tar.gz"),
            Some("file.tar".to_string())
        );
    }

    #[test]
    fn test_extract_file_info() {
        let result =
            extract_file_info("W:\\others\\software\\Whirlpool\\pieces\\pieces.exe").unwrap();
        assert_eq!(result.filename, "pieces");
        assert_eq!(result.parent_dir, "pieces");
        assert!(!result.skip_filename);

        let result = extract_file_info("C:\\Program Files\\Game\\start.exe").unwrap();
        assert_eq!(result.filename, "start");
        assert_eq!(result.parent_dir, "game");
        assert!(result.skip_filename);
    }

    #[test]
    fn test_extract_file_info_not_game() {
        let result = extract_file_info("C:\\test\\install.exe");
        assert!(result.is_err());
    }
}
