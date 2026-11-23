use super::launch_metadata::{is_pe_executable, version_strings};
use domain::scan::{local_path_key, GameInstallation};
use std::{collections::BTreeSet, fs, io::Read, os::windows::fs::MetadataExt, path::Path};

fn is_launcher(path: &Path) -> bool {
    version_strings(path).is_ok_and(|(name, _)| name.eq_ignore_ascii_case("SiglusStart"))
        && is_pe_executable(path).unwrap_or(false)
}

/// 本体や本体へのショートカットを単独で調べても、ランチャーと同じ登録先にする。
pub(super) fn enclosing_package(data: &Path) -> Option<GameInstallation> {
    for ancestor in data.ancestors().take_while(|p| p.parent().is_some()) {
        let entries = fs::read_dir(ancestor).ok()?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            if Path::new(&name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                && entry.file_type().is_ok_and(|kind| kind.is_file())
                && is_launcher(&entry.path())
            {
                return inspect_package(&entry.path(), Some(data));
            }
        }
    }
    None
}

/// 再帰探索を行うのは製品情報で SiglusStart と判明したランチャーの配下だけ。
pub(super) fn inspect_package(
    launcher: &Path,
    expected_data: Option<&Path>,
) -> Option<GameInstallation> {
    let root = launcher.parent()?;
    root.parent()?; // ドライブ全体を一作品のインストール先として扱わない。
    let mut pending = vec![root.to_owned()];
    let mut data_dir = None;
    let mut ini_files = Vec::new();
    let mut launchers = vec![launcher.to_owned()];
    while let Some(dir) = pending.pop() {
        let mut children = Vec::new();
        let mut configs = Vec::new();
        let mut nested_package = false;
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                // ジャンクション等を経由して別のライブラリに出ない。
                if entry
                    .metadata()
                    .is_ok_and(|m| m.file_attributes() & 0x400 == 0)
                {
                    children.push(entry.path());
                }
            } else if kind.is_file() {
                let name = entry.file_name();
                let ext = Path::new(&name).extension();
                if ext.is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
                    configs.push(entry.path());
                } else if ext.is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
                    let path = entry.path();
                    if local_path_key(&path) != local_path_key(launcher) && is_launcher(&path) {
                        if dir != root {
                            nested_package = true;
                            break;
                        }
                        launchers.push(path);
                    }
                }
            }
        }
        if nested_package {
            continue;
        }
        if dir.join("Gameexe.dat").is_file() && dir.join("Scene.pck").is_file() {
            if data_dir.is_some() {
                // 配下に本体が複数あるパックを、単一作品として結合しない。
                return None;
            }
            data_dir = Some(dir);
        }
        pending.extend(children);
        ini_files.extend(configs);
    }
    let data = data_dir?;
    if expected_data.is_some_and(|expected| local_path_key(expected) != local_path_key(&data)) {
        return None;
    }
    let titles: BTreeSet<_> = ini_files
        .iter()
        .filter_map(|path| config_title(path))
        .collect();
    launchers.sort();
    Some(GameInstallation {
        root: root.into(),
        evidence: "SiglusStart・Gameexe.dat・Scene.pck".into(),
        launch_candidates: launchers,
        config_titles: titles.into_iter().collect(),
    })
}

fn config_title(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(64 * 1024)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = if let Some((encoding, bom)) = encoding_rs::Encoding::for_bom(&bytes) {
        encoding.decode_without_bom_handling(&bytes[bom..]).0
    } else if let Ok(utf8) = std::str::from_utf8(&bytes) {
        utf8.into()
    } else {
        encoding_rs::SHIFT_JIS.decode_without_bom_handling(&bytes).0
    };
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if !key.trim().eq_ignore_ascii_case("#GAME_TITLE") {
            return None;
        }
        let title = value.trim().strip_prefix('"')?.strip_suffix('"')?.trim();
        (!title.is_empty()).then(|| title.to_owned())
    })
}
