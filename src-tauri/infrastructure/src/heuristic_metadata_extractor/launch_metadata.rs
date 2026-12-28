use crate::windowsimpl::com::{batch_workers, read_wide_buffer, ComScope};
use domain::scan::{
    CandidateKind, LaunchMetadata, LaunchMetadataReader, RegistrationScope, WorkCandidate,
};
use std::{
    collections::HashMap,
    ffi::c_void,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use windows::{
    core::{ComInterface, PCWSTR},
    Win32::{
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
        UI::Shell::{IShellLinkW, ShellLink},
    },
};

#[derive(Default)]
pub(super) struct WindowsLaunchMetadataReader {
    inspections: super::installation::ScanInspections,
    installed: std::sync::Mutex<Option<(std::time::Instant, HashMap<String, String>)>>,
}

fn resolve_target(
    candidate: &WorkCandidate,
    reader: &mut ShortcutReader,
    scope: Option<&RegistrationScope>,
) -> anyhow::Result<Option<(PathBuf, String)>> {
    let (target, arguments) = match candidate.kind {
        CandidateKind::Exe if extension_is(&candidate.path, "exe") => {
            (candidate.path.clone(), String::new())
        }
        CandidateKind::Shortcut if extension_is(&candidate.path, "lnk") => {
            reader.read(&candidate.path, scope.is_none())?
        }
        _ => return Ok(None),
    };
    if !extension_is(&target, "exe")
        || !target.is_absolute()
        || scope.is_some_and(|s| !s.needs_validation(&candidate.path, &target))
        || !is_pe_executable(&target)?
    {
        return Ok(None);
    }
    Ok(Some((target, arguments)))
}

fn resolve_chunk(
    candidates: &[WorkCandidate],
    output: &mut [Option<PathBuf>],
    filter: &RegistrationScope,
) {
    let mut reader = ShortcutReader::default();
    for (item, target) in candidates.iter().zip(output) {
        *target = resolve_target(item, &mut reader, Some(filter))
            .ok()
            .flatten()
            .map(|(path, _)| path);
    }
}

fn resolve_targets(
    candidates: &[WorkCandidate],
    filter: &RegistrationScope,
) -> Vec<Option<PathBuf>> {
    // 分割した出力領域に直接書き込み、起動先を解決できない場合も登録順を維持する。
    let mut targets = vec![None; candidates.len()];
    let threads = batch_workers(candidates.len());
    if threads == 1 {
        resolve_chunk(candidates, &mut targets, filter);
    } else {
        let size = candidates.len().div_ceil(threads);
        std::thread::scope(|scope| {
            for (chunk, output) in candidates.chunks(size).zip(targets.chunks_mut(size)) {
                scope.spawn(move || resolve_chunk(chunk, output, filter));
            }
        });
    }
    targets
}

impl LaunchMetadataReader for WindowsLaunchMetadataReader {
    fn read_targets(
        &self,
        candidates: &[WorkCandidate],
        scope: &RegistrationScope,
    ) -> Vec<Option<PathBuf>> {
        resolve_targets(candidates, scope)
    }

    fn read(&self, candidate: &WorkCandidate) -> anyhow::Result<Option<LaunchMetadata>> {
        let Some((target, arguments)) =
            resolve_target(candidate, &mut ShortcutReader::default(), None)?
        else {
            return Ok(None);
        };
        let (product_name, file_description) = version_strings(&target).unwrap_or_default();
        let target_key = target.to_string_lossy().to_ascii_lowercase();
        let installed_product_name = self.installed.lock().ok().and_then(|mut cache| {
            if cache
                .as_ref()
                .is_none_or(|(at, _)| at.elapsed().as_secs() >= 30)
            {
                let mut titles = HashMap::new();
                for product in super::installed_products::read() {
                    titles
                        .entry(product.executable.to_string_lossy().to_ascii_lowercase())
                        .or_insert(product.title);
                }
                *cache = Some((std::time::Instant::now(), titles));
            }
            cache.as_ref()?.1.get(&target_key).cloned()
        });
        Ok(Some(LaunchMetadata {
            installation: self.inspections.inspect(&target, &product_name),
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

/// 同じスレッドで多数のショートカットを読む間、COM と UTF-16 バッファを共有する。
#[derive(Default)]
struct ShortcutReader {
    scope: Option<ComScope>,
    buffer: Vec<u16>,
}

impl ShortcutReader {
    fn read(&mut self, path: &Path, with_arguments: bool) -> anyhow::Result<(PathBuf, String)> {
        if self.scope.is_none() {
            self.scope = Some(ComScope::for_reading()?);
            self.buffer.resize(32768, 0);
        }
        // SAFETY: COM の初期化済みスレッドで、入力の終端と出力の長さを保証する。
        // 前のリンクの情報を流用しないよう IShellLinkW 自体は毎回作成する。
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let persist: IPersistFile = link.cast()?;
            let path = wide(&path.to_string_lossy());
            persist.Load(PCWSTR(path.as_ptr()), STGM_READ)?;
            self.buffer[0] = 0;
            // リンク先のファイル属性は不要。照合に必要な本体だけを後で開く。
            link.GetPath(&mut self.buffer, std::ptr::null_mut(), 0)?;
            let target = read_wide_buffer(&self.buffer)?;
            let arguments = if with_arguments {
                self.buffer[0] = 0;
                link.GetArguments(&mut self.buffer)?;
                read_wide_buffer(&self.buffer)?
            } else {
                String::new()
            };
            Ok((target.into(), arguments))
        }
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
