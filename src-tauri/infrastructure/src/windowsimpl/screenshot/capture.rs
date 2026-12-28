use std::collections::HashSet;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows::Win32::{
    Foundation::{BOOL, ERROR_NO_MORE_FILES, HWND, LPARAM, TRUE},
    System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    },
    UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowInfo, GetWindowThreadProcessId, WINDOWINFO,
    },
};

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // EnumWindows は同期的に呼び出す。呼び出し元の Vec は列挙中ずっと有効。
    let windows = &mut *(lparam.0 as *mut Vec<(u32, HWND)>);
    let mut pid = 0;
    if GetWindowThreadProcessId(hwnd, Some(&mut pid)) != 0 {
        windows.push((pid, hwnd));
    }
    TRUE
}

pub(crate) fn process_tree() -> anyhow::Result<std::collections::HashMap<u32, u32>> {
    let mut children = std::collections::HashMap::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // 親子関係だけを一度読み、個別のプロセスを開いたり CPU やメモリを収集したりしない。
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        // CreateToolhelp32Snapshot が返したハンドルをエラー時も必ず閉じる。
        let _owner = OwnedHandle::from_raw_handle(snapshot.0 as *mut _);
        Process32FirstW(snapshot, &mut entry)?;
        loop {
            children.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            match Process32NextW(snapshot, &mut entry) {
                Ok(()) => (),
                Err(err) if err.code() == ERROR_NO_MORE_FILES.to_hresult() => break,
                Err(err) => return Err(err.into()),
            }
        }
    }
    Ok(children)
}

fn child_process_ids(parent: u32) -> anyhow::Result<HashSet<u32>> {
    Ok(process_tree()?
        .into_iter()
        .filter_map(|(id, p)| (p == parent).then_some(id))
        .collect())
}

fn is_capturable(hwnd: HWND) -> bool {
    let mut wi = WINDOWINFO {
        cbSize: std::mem::size_of::<WINDOWINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetWindowInfo(hwnd, &mut wi) }.is_err() {
        return false;
    }
    let rect = wi.rcClient;
    rect.right - rect.left > 400 && rect.bottom - rect.top > 200
}

pub(super) fn select_window(
    windows: &[(u32, HWND)],
    started: u32,
    suitable: impl Fn(HWND) -> bool,
    children: impl FnOnce(u32) -> anyhow::Result<HashSet<u32>>,
) -> anyhow::Result<HWND> {
    // 起動したプロセスの画面を優先する。ランチャーから別プロセスを起動した時だけ子を調べる。
    if let Some(&(_, hwnd)) = windows
        .iter()
        .find(|&&(pid, hwnd)| pid == started && suitable(hwnd))
    {
        return Ok(hwnd);
    }
    let children = children(started)?;
    windows
        .iter()
        .find(|&&(pid, hwnd)| children.contains(&pid) && suitable(hwnd))
        .map(|&(_, hwnd)| hwnd)
        .ok_or_else(|| anyhow::anyhow!("No capture window found"))
}

pub fn find_capture_hwnd(started_process_id: u32) -> anyhow::Result<HWND> {
    let mut windows: Vec<(u32, HWND)> = Vec::with_capacity(256);
    unsafe {
        EnumWindows(
            Some(enum_window_proc),
            LPARAM(&mut windows as *mut _ as isize),
        )?
    };
    select_window(
        &windows,
        started_process_id,
        is_capturable,
        child_process_ids,
    )
}

pub fn find_top_window() -> anyhow::Result<HWND> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0 == 0 {
        return Err(anyhow::anyhow!("No top window found"));
    }
    Ok(hwnd)
}
