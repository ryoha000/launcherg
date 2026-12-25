use super::com::{batch_workers, read_wide_buffer, ComScope};
use domain::windows::shell_link::{CreateShortcutRequest, ShellLink};
use windows::{
    core::{ComInterface, PCWSTR},
    Win32::{
        Foundation::CloseHandle,
        Storage::FileSystem::WIN32_FIND_DATAW,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        System::Com::{IPersistFile, STGM_READ},
        System::Threading::GetProcessId,
        UI::Shell::{
            IShellLinkW, ShellExecuteExW, ShellLink as ShellLinkCom, SEE_MASK_NOCLOSEPROCESS,
            SHELLEXECUTEINFOW,
        },
        UI::WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

#[derive(Default)]
pub struct ShellLinkImpl;

impl ShellLinkImpl {
    pub fn new() -> Self {
        Self::default()
    }
}

trait WString {
    fn to_wide_null_terminated(&self) -> Vec<u16>;
}
impl WString for &str {
    fn to_wide_null_terminated(&self) -> Vec<u16> {
        self.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

fn create_shortcuts(items: &[CreateShortcutRequest]) -> anyhow::Result<()> {
    unsafe {
        let _scope = ComScope::sta()?;
        for item in items {
            let shell_link: IShellLinkW =
                CoCreateInstance(&ShellLinkCom, None, CLSCTX_INPROC_SERVER)?;
            shell_link.SetPath(PCWSTR::from_raw(
                (&item.target_path as &str)
                    .to_wide_null_terminated()
                    .as_ptr(),
            ))?;
            if let Some(wd) = &item.working_dir {
                shell_link.SetWorkingDirectory(PCWSTR::from_raw(
                    (wd.as_str()).to_wide_null_terminated().as_ptr(),
                ))?;
            }
            if let Some(args) = &item.arguments {
                shell_link.SetArguments(PCWSTR::from_raw(
                    (args.as_str()).to_wide_null_terminated().as_ptr(),
                ))?;
            }
            if let Some(icon) = &item.icon_path {
                shell_link.SetIconLocation(
                    PCWSTR::from_raw((icon.as_str()).to_wide_null_terminated().as_ptr()),
                    0,
                )?;
            }
            let persist_file: IPersistFile = ComInterface::cast(&shell_link)?;
            persist_file.Save(
                PCWSTR::from_raw(
                    (&item.dest_lnk_path as &str)
                        .to_wide_null_terminated()
                        .as_ptr(),
                ),
                true,
            )?;
        }
    }
    Ok(())
}

impl ShellLink for ShellLinkImpl {
    fn create_bulk(&self, items: Vec<CreateShortcutRequest>) -> anyhow::Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let workers = batch_workers(items.len());
        let mut destinations = std::collections::HashSet::new();
        // 同じ出力先が指定された場合の上書き順は維持する。
        if workers == 1
            || !items.iter().all(|item| {
                destinations.insert(domain::scan::local_path_key(std::path::Path::new(
                    &item.dest_lnk_path,
                )))
            })
        {
            return create_shortcuts(&items);
        }
        std::thread::scope(|scope| {
            let jobs: Vec<_> = items
                .chunks(items.len().div_ceil(workers))
                .map(|chunk| scope.spawn(move || create_shortcuts(chunk)))
                .collect();
            for job in jobs {
                job.join()
                    .map_err(|_| anyhow::anyhow!("ショートカットの作成に失敗しました"))??;
            }
            Ok(())
        })
    }

    fn get_lnk_metadatas(
        &self,
        lnk_file_paths: Vec<String>,
    ) -> anyhow::Result<std::collections::HashMap<String, domain::file::LnkMetadata>> {
        let mut metadatas = std::collections::HashMap::with_capacity(lnk_file_paths.len());
        if lnk_file_paths.is_empty() {
            return Ok(metadatas);
        }
        let _scope = ComScope::sta()?;
        let mut buffer = vec![0u16; 32768];
        unsafe {
            for file_path in lnk_file_paths {
                let extension = std::path::Path::new(&file_path).extension();
                if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("lnk")) {
                    let shell_link: IShellLinkW =
                        CoCreateInstance(&ShellLinkCom, None, CLSCTX_INPROC_SERVER)?;
                    let persist_file: IPersistFile = ComInterface::cast(&shell_link)?;
                    persist_file.Load(
                        PCWSTR::from_raw(file_path.as_str().to_wide_null_terminated().as_ptr()),
                        STGM_READ,
                    )?;
                    buffer[0] = 0;
                    shell_link.GetPath(&mut buffer, &mut WIN32_FIND_DATAW::default(), 0)?;
                    let path = read_wide_buffer(&buffer)?;
                    buffer[0] = 0;
                    shell_link.GetIconLocation(&mut buffer, &mut 0)?;
                    let icon = read_wide_buffer(&buffer)?;
                    metadatas.insert(file_path, domain::file::LnkMetadata { path, icon });
                } else if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("url")) {
                    let icon_file: Option<String> =
                        domain::file::get_url_file_icon_path(&file_path)?;
                    metadatas.insert(
                        file_path.clone(),
                        domain::file::LnkMetadata {
                            path: file_path,
                            icon: icon_file.unwrap_or_default(),
                        },
                    );
                } else {
                    return Err(anyhow::anyhow!("{} is not end lnk|url", file_path));
                }
            }
        }
        Ok(metadatas)
    }

    fn execute_lnk<'a>(
        &self,
        lnk_path: &'a str,
        is_run_as_admin: bool,
    ) -> anyhow::Result<Option<u32>> {
        unsafe {
            let _scope = ComScope::sta()?;
            let mut sei = SHELLEXECUTEINFOW::default();
            let lp_file_w = (&lnk_path).to_wide_null_terminated();
            sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            sei.fMask = SEE_MASK_NOCLOSEPROCESS;
            sei.lpFile = PCWSTR::from_raw(lp_file_w.as_ptr());
            sei.nShow = SW_SHOWNORMAL.0 as i32;
            // ShellExecuteExW の呼び出しが終わるまで動詞の領域を保持する。
            if is_run_as_admin {
                sei.lpVerb = windows::core::w!("runas");
            }

            ShellExecuteExW(&mut sei as *mut SHELLEXECUTEINFOW)
                .map_err(|_| anyhow::anyhow!("ShellExecuteExW failed"))?;

            let h_process = sei.hProcess;
            if h_process.0 == 0 {
                return Ok(None);
            }
            let process_id = GetProcessId(h_process);
            let _ = CloseHandle(h_process);
            if process_id == 0 {
                Ok(None)
            } else {
                Ok(Some(process_id))
            }
        }
    }
}
