use crate::windowsimpl::shell_link::ShellLinkImpl;
use domain::windows::shell_link::ShellLink;
use std::path::{Path, PathBuf};
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{CloseHandle, FILETIME, HWND, RECT},
        System::{
            StationsAndDesktops::{
                CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS,
            },
            Threading::{
                GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::WindowsAndMessaging::{
            GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        },
    },
};

pub(super) fn shortcut_target(link: &str) -> Option<PathBuf> {
    let mut metadata = ShellLinkImpl::new()
        .get_lnk_metadatas(vec![link.to_owned()])
        .ok()?;
    let path = PathBuf::from(metadata.remove(link)?.path);
    path.extension()?
        .eq_ignore_ascii_case("exe")
        .then_some(path)
}

pub(super) fn process_info(pid: u32) -> (Option<u64>, Option<PathBuf>) {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return (None, None);
        };
        let mut created = FILETIME::default();
        let stamp = GetProcessTimes(
            handle,
            &mut created,
            &mut FILETIME::default(),
            &mut FILETIME::default(),
            &mut FILETIME::default(),
        )
        .ok()
        .map(|_| (created.dwHighDateTime as u64) << 32 | created.dwLowDateTime as u64);
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        let name = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(path.as_mut_ptr()),
            &mut len,
        )
        .ok()
        .map(|_| PathBuf::from(String::from_utf16_lossy(&path[..len as usize])));
        let _ = CloseHandle(handle);
        (stamp, name)
    }
}

pub(super) struct Foreground {
    pub pid: u32,
    pub hwnd: HWND,
    pub normal: bool,
    pub created: Option<u64>,
    pub path: Option<PathBuf>,
}

pub(super) fn foreground() -> Option<Foreground> {
    unsafe {
        let desktop =
            OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS).ok()?;
        let _ = CloseDesktop(desktop);
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        if hwnd.0 == 0
            || GetWindowThreadProcessId(hwnd, Some(&mut pid)) == 0
            || !IsWindowVisible(hwnd).as_bool()
            || IsIconic(hwnd).as_bool()
        {
            return None;
        }
        let mut r = RECT::default();
        let normal = GetClientRect(hwnd, &mut r).is_ok() && r.right >= 320 && r.bottom >= 180;
        let (created, path) = process_info(pid);
        Some(Foreground {
            pid,
            hwnd,
            normal,
            created,
            path,
        })
    }
}

pub(super) fn minimized(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() }
}

// 複数作品が存在しうる共有ルートは、ストア経由の本体を特定する根拠にしない。
pub(super) fn relative(target: &Path, image: &Path) -> Option<String> {
    let dir = target.parent()?;
    let name = dir.file_name()?.to_string_lossy().to_ascii_lowercase();
    if dir.parent()?.file_name().is_none()
        || [
            "games",
            "game",
            "program files",
            "program files (x86)",
            "windows",
            "system32",
            "downloads",
            "desktop",
            "steam",
            "common",
            "dmmgameplayer",
            "dlsite",
        ]
        .contains(&name.as_str())
    {
        return None;
    }
    let mut components = image.components();
    for part in dir.components() {
        if !components
            .next()?
            .as_os_str()
            .eq_ignore_ascii_case(part.as_os_str())
        {
            return None;
        }
    }
    Some(components.as_path().to_string_lossy().to_ascii_lowercase())
}
