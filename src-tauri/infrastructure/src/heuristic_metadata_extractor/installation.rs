use domain::scan::GameInstallation;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use super::launch_metadata::{is_pe_executable, version_strings};

/// 名前は除外と優先度にだけ使い、ゲームであることの根拠にはしない。
pub(super) fn is_helper(name: &str) -> bool {
    domain::game_matcher::config::is_helper_executable(name)
}

pub(super) fn is_menu(stem: &str) -> bool {
    [
        "setup",
        "start",
        "startup",
        "startmenu",
        "bootmenu",
        "bootstrap",
        "launcher",
        "launch",
        "menu",
    ]
    .contains(&stem)
}

type FolderResult = Arc<OnceLock<Option<GameInstallation>>>;

/// 同じフォルダーを指す EXE とショートカットで、ゲーム構成の検査を共有する。
/// 1回のスキャンで破棄し、次回はゲームの追加・削除を含めて再検査する。
#[derive(Default)]
pub(super) struct ScanInspections {
    folders: Mutex<HashMap<PathBuf, FolderResult>>,
}

impl ScanInspections {
    pub(super) fn inspect(&self, target: &Path, product_name: &str) -> Option<GameInstallation> {
        let root = target.parent()?;
        // SiglusStart の探索だけは起動ファイル自体が結果に含まれる。
        if product_name.eq_ignore_ascii_case("SiglusStart") {
            if let Some(install) = super::siglus::inspect_package(target, None) {
                return Some(install);
            }
        }
        // 他のフォルダーの検査は並行して進められるよう、I/O の前にロックを離す。
        let entry = self
            .folders
            .lock()
            .unwrap()
            .entry(root.to_owned())
            .or_default()
            .clone();
        entry.get_or_init(|| inspect_folder(root)).clone()
    }
}

fn inspect_folder(root: &Path) -> Option<GameInstallation> {
    let mut names = HashSet::new();
    let mut executables = Vec::new();
    for (i, entry) in fs::read_dir(root).ok()?.enumerate() {
        if i >= 2048 {
            return None;
        }
        let entry = entry.ok()?;
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.ends_with(".exe") && !is_helper(&name) {
            executables.push((entry.path(), name.clone()));
        }
        if entry
            .file_type()
            .is_ok_and(|kind| kind.is_file() || (kind.is_symlink() && entry.path().is_file()))
        {
            names.insert(name);
        }
    }
    let has = |name: &str| names.contains(name);
    let all = |items: &[&str]| items.iter().all(|n| has(n));
    let xp3 = has("data.xp3")
        && (root.join("plugin").is_dir()
            || names.iter().any(|n| n.ends_with(".xp3") && n != "data.xp3"));
    let folder_engine = if all(&["script.arc", "voice.arc", "bgm.arc"]) {
        Some("AdvHD / ARC: script・voice・bgm")
    } else if all(&["script.arc", "voice.arc", "music.arc"]) {
        Some("ARC: script・voice・music")
    } else if has("yscfg.dat")
        && root.join("pac").is_dir()
        && fs::read_dir(root.join("pac"))
            .ok()?
            .take(256)
            .flatten()
            .any(|e| {
                e.path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("ypf"))
            })
    {
        Some("YU-RIS: yscfg.dat・pac/*.ypf")
    } else if all(&["script.noa", "voice.noa", "bgm.noa"]) {
        Some("NOA: script・voice・bgm")
    } else if all(&["bgi.gdb", "bgi.hvl"]) && (has("sysprg.arc") || has("data01000.arc")) {
        Some("BGI: BGI.gdb・BGI.hvl・ゲームアーカイブ")
    } else if all(&["scr.paz", "sys.paz", "voice.paz"]) {
        Some("PAZ: scr・sys・voice")
    } else if all(&["script.npk", "system.npk", "voice.npk"]) {
        Some("NPK: script・system・voice")
    } else if all(&["scene.int", "config.int", "bgm.int"]) {
        Some("CatSystem2: scene・config・bgm")
    } else if all(&["gameexe.dat", "scene.pck"]) {
        if let Some(install) = super::siglus::enclosing_package(root) {
            return Some(install);
        }
        Some("Siglus: Gameexe.dat・Scene.pck")
    } else if xp3 {
        Some("吉里吉里: data.xp3・ゲームアーカイブ/プラグイン")
    } else if all(&["bgm.fpk", "cg.fpk"])
        && names
            .iter()
            .any(|n| n.starts_with("cv") && n.ends_with(".fpk"))
    {
        Some("FPK: bgm・cg・音声アーカイブ")
    } else if all(&["scr.arc", "bgm.arc", "message.dat"])
        && names
            .iter()
            .any(|n| n.starts_with("voice") && n.ends_with(".arc"))
    {
        Some("ARC: scr・bgm・message・voice")
    } else if all(&["setting.abe", "data.dat"])
        && root.join("arc/bgimage.dat").is_file()
        && root.join("arc/bgm.dat").is_file()
    {
        Some("Abel: setting.abe・data.dat・画像/音楽アーカイブ")
    } else if has("script.dat")
        && has("arc0.dat")
        && archive_header(&root.join("script.dat"), b"ACV1")
        && archive_header(&root.join("arc0.dat"), b"ACV1")
    {
        Some("ACV1: script.dat・arc0.datのアーカイブ署名")
    } else {
        None
    };
    let mut ranked = Vec::new();
    let mut evidence = folder_engine.map(str::to_owned);
    for (path, name) in executables {
        let stem = name.strip_suffix(".exe")?;
        let unity_dir = root.join(format!("{stem}_Data"));
        let paired = if has(&format!("{stem}.pfs")) {
            Some("同名のEXE・PFSデータ")
        } else if has("unityplayer.dll") && unity_dir.join("globalgamemanagers").is_file() {
            Some("Unity: 同名のEXE・Data/globalgamemanagers・UnityPlayer.dll")
        } else if stem == "game"
            && has("nw.dll")
            && has("package.json")
            && (root.join("www/js/rpg_core.js").is_file()
                || root.join("www/js/rmmz_core.js").is_file()
                || root.join("js/rmmz_core.js").is_file()
                || root.join("js/rpg_core.js").is_file())
        {
            Some("RPGツクール: Game.exe・NW.js・RPGコアスクリプト")
        } else if has("icudtl.dat")
            && root.join("resources").is_dir()
            && tyrano_archive(&root.join("resources/app.asar"))
        {
            Some("Tyrano: Electron・app.asar内のtyrano構成")
        } else {
            None
        };
        if folder_engine.is_none() && paired.is_none() {
            continue;
        }
        if !is_pe_executable(&path).unwrap_or(false) {
            continue;
        }
        let (product, description) = version_strings(&path).unwrap_or_default();
        if [product.as_str(), description.as_str()].iter().any(|text| {
            let text = text.to_lowercase();
            [
                "installer",
                "uninstall",
                "インストーラ",
                "アンインストール",
                "環境設定",
                "crash handler",
            ]
            .iter()
            .any(|role| text.contains(role))
        }) {
            continue;
        }
        let score = if paired.is_some() {
            100
        } else if ["advhd", "siglusengine", "bgi", "cs2"].contains(&stem) {
            80
        } else if is_menu(stem) {
            10
        } else {
            50
        };
        if let Some(paired) = paired {
            evidence = Some(paired.to_owned());
        }
        ranked.push((score, path));
    }
    let highest = ranked.iter().map(|(score, _)| *score).max()?;
    let mut launch_candidates: Vec<_> = ranked
        .into_iter()
        .filter(|(score, _)| *score == highest)
        .map(|(_, path)| path)
        .collect();
    launch_candidates.sort();
    Some(GameInstallation {
        root: root.to_owned(),
        evidence: evidence?,
        launch_candidates,
        config_titles: Vec::new(),
    })
}

fn tyrano_archive(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    if file.read_exact(&mut header).is_err() {
        return false;
    }
    let size = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
    if size == 0 || size > 2 * 1024 * 1024 {
        return false;
    }
    let mut bytes = vec![0; size];
    // ASARのJSON索引だけを上限付きで読む。データを展開・実行しない。
    if file.read_exact(&mut bytes).is_err() {
        return false;
    }
    let Ok(index) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return false;
    };
    index.pointer("/files/tyrano/files/tyrano.js").is_some()
        && index.pointer("/files/data/files/scenario").is_some()
        && index.pointer("/files/index.html").is_some()
}

fn archive_header(path: &Path, expected: &[u8; 4]) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0; 4];
    file.read_exact(&mut header).is_ok() && &header == expected
}

#[cfg(test)]
#[path = "installation_test.rs"]
mod tests;
