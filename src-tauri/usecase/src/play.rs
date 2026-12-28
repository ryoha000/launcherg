use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

// 親が終了した後も既知の中継PIDを保持。起動時から存在するプロセスを辿って
// 無関係なアプリに到達しないよう、起動元からの子孫だけを追加する。
pub fn descendants(known: &mut HashSet<u32>, tree: &HashMap<u32, u32>, before: &HashSet<u32>) {
    loop {
        let n = known.len();
        for (&id, parent) in tree {
            if *parent != 0 && known.contains(parent) && !before.contains(&id) {
                known.insert(id);
            }
        }
        if n == known.len() {
            break;
        }
    }
}

pub struct Candidate<'a> {
    pub path: Option<&'a Path>,
    pub root: bool,
    pub related: bool,
    pub new_process: bool,
    pub in_directory: bool,
    pub remembered: bool,
    pub has_main_window: bool,
}

impl Candidate<'_> {
    // 前面に出たプロセスのみ評価する。パスを取得できない昇格プロセスも
    // 親子関係とウィンドウで判断し、ファイル名だけで別の作品に紐付けない。
    pub fn rank(&self) -> Option<u8> {
        let name = self
            .path
            .and_then(Path::file_stem)
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if [
            "chrome",
            "firefox",
            "msedge",
            "explorer",
            "msedgewebview2",
            "launcherg",
            "steam",
            "rundll32",
            "cmd",
            "conhost",
            "powershell",
            "pwsh",
            "dmmgameplayer",
        ]
        .contains(&name.as_str())
            || [
                "crashreport",
                "crashpad",
                "unins",
                "updater",
                "config",
                "setting",
                "setup",
                "launcher",
                "patcher",
            ]
            .iter()
            .any(|token| name.contains(token))
        {
            return None;
        }
        if !self.root
            && !self.related
            && !(self.new_process && (self.in_directory || self.remembered))
        {
            return None;
        }
        if !self.has_main_window && !self.remembered && !self.root {
            return None;
        }
        Some(
            1 + u8::from(self.root)
                + 3 * u8::from(self.related)
                + 3 * u8::from(self.in_directory)
                + 8 * u8::from(self.remembered)
                + u8::from(self.has_main_window),
        )
    }
}

#[cfg(test)]
#[path = "play_test.rs"]
mod tests;
