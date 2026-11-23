use domain::scan::{CandidateKind, LaunchMetadata, LaunchMetadataReader, WorkCandidate};
use std::{
    ffi::c_void,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use windows::{
    core::{ComInterface, PCWSTR},
    Win32::{
        Foundation::RPC_E_CHANGED_MODE,
        Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, WIN32_FIND_DATAW,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED, STGM_READ,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
};

#[derive(Default)]
pub(super) struct WindowsLaunchMetadataReader {
    installed: std::sync::Mutex<
        Option<(
            std::time::Instant,
            Vec<super::installed_products::InstalledProduct>,
        )>,
    >,
}

impl LaunchMetadataReader for WindowsLaunchMetadataReader {
    fn read(&self, candidate: &WorkCandidate) -> anyhow::Result<Option<LaunchMetadata>> {
        if !candidate.path.is_file() {
            return Ok(None);
        }
        let (target, arguments) = match candidate.kind {
            CandidateKind::Exe => (candidate.path.clone(), String::new()),
            CandidateKind::Shortcut => {
                if !extension_is(&candidate.path, "lnk") {
                    return Ok(None);
                }
                let (target, arguments) = read_shortcut(&candidate.path)?;
                (target, arguments)
            }
            _ => return Ok(None),
        };
        if !extension_is(&target, "exe") || !target.is_absolute() || !is_pe_executable(&target)? {
            return Ok(None);
        }
        let (product_name, file_description) = version_strings(&target).unwrap_or_default();
        let installed_product_name = self.installed.lock().ok().and_then(|mut cache| {
            if cache
                .as_ref()
                .is_none_or(|(at, _)| at.elapsed().as_secs() >= 30)
            {
                *cache = Some((std::time::Instant::now(), super::installed_products::read()));
            }
            cache
                .as_ref()?
                .1
                .iter()
                .find(|p| {
                    p.executable
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&target.to_string_lossy())
                })
                .map(|p| p.title.clone())
        });
        Ok(Some(LaunchMetadata {
            installation: super::installation::inspect(&target, &product_name),
            target,
            product_name,
            file_description,
            has_arguments: !arguments.trim().is_empty(),
            arguments,
            installed_product_name,
        }))
    }
}

fn extension_is(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|part| part.to_str())
        .is_some_and(|part| part.eq_ignore_ascii_case(extension))
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

struct ComGuard(bool);
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn read_shortcut(path: &Path) -> anyhow::Result<(PathBuf, String)> {
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _com = match initialized {
            Ok(()) => ComGuard(true),
            Err(error) if error.code() == RPC_E_CHANGED_MODE => ComGuard(false),
            Err(error) => return Err(error.into()),
        };
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let persist: IPersistFile = link.cast()?;
        let path = wide(&path.to_string_lossy());
        persist.Load(PCWSTR(path.as_ptr()), STGM_READ)?;
        let mut target = vec![0u16; 32768];
        let mut arguments = vec![0u16; 32768];
        link.GetPath(&mut target, &mut WIN32_FIND_DATAW::default(), 0)?;
        link.GetArguments(&mut arguments)?;
        let target = String::from_utf16(
            &target[..target
                .iter()
                .position(|ch| *ch == 0)
                .unwrap_or(target.len())],
        )?;
        let arguments = String::from_utf16(
            &arguments[..arguments
                .iter()
                .position(|ch| *ch == 0)
                .unwrap_or(arguments.len())],
        )?;
        Ok((target.into(), arguments))
    }
}

pub(super) fn is_pe_executable(path: &Path) -> anyhow::Result<bool> {
    let mut file = File::open(path)?;
    let mut dos = [0u8; 64];
    if file.read_exact(&mut dos).is_err() || &dos[..2] != b"MZ" {
        return Ok(false);
    }
    let offset = u32::from_le_bytes(dos[60..64].try_into()?);
    file.seek(SeekFrom::Start(offset as u64))?;
    let mut header = [0u8; 24];
    if file.read_exact(&mut header).is_err() || &header[..4] != b"PE\0\0" {
        return Ok(false);
    }
    let flags = u16::from_le_bytes([header[22], header[23]]);
    Ok(flags & 0x0002 != 0 && flags & 0x2000 == 0) // executable image, not DLL
}

pub(crate) fn version_strings(path: &Path) -> anyhow::Result<(String, String)> {
    // API が返すポインタは data の生存中のみ使用。長さと領域内を毎回検証する。
    unsafe {
        let path = wide(&path.to_string_lossy());
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 || size > 16 * 1024 * 1024 {
            return Ok(Default::default());
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), 0, size, data.as_mut_ptr().cast())?;
        let translations =
            query_value(&data, "\\VarFileInfo\\Translation", false).unwrap_or_default();
        let mut result = (String::new(), String::new());
        for translation in translations.chunks_exact(4) {
            let language = u16::from_le_bytes([translation[0], translation[1]]);
            let codepage = u16::from_le_bytes([translation[2], translation[3]]);
            for (name, output) in [
                ("ProductName", &mut result.0),
                ("FileDescription", &mut result.1),
            ] {
                if !output.is_empty() {
                    continue;
                }
                let key = format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\{name}");
                if let Some(bytes) = query_value(&data, &key, true) {
                    let chars: Vec<_> = bytes
                        .chunks_exact(2)
                        .map(|b| u16::from_le_bytes([b[0], b[1]]))
                        .take_while(|ch| *ch != 0)
                        .collect();
                    *output = String::from_utf16_lossy(&chars).trim().to_owned();
                }
            }
        }
        Ok(result)
    }
}

unsafe fn query_value<'a>(data: &'a [u8], key: &str, string: bool) -> Option<&'a [u8]> {
    let mut pointer: *mut c_void = std::ptr::null_mut();
    let mut length = 0u32;
    let key = wide(key);
    if !VerQueryValueW(
        data.as_ptr().cast(),
        PCWSTR(key.as_ptr()),
        &mut pointer,
        &mut length,
    )
    .as_bool()
    {
        return None;
    }
    let start = (pointer as usize).checked_sub(data.as_ptr() as usize)?;
    let bytes = (length as usize).checked_mul(if string { 2 } else { 1 })?;
    data.get(start..start.checked_add(bytes)?)
}

#[cfg(test)]
#[path = "launch_metadata_test.rs"]
mod tests;
