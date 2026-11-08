use domain::{
    file::LnkMetadata,
    service::save_path_resolver::SavePathResolver,
    windows::{shell_link::ShellLink, WindowsExt},
};
use infrastructure::{
    image_queue_worker::{resolver::shortcut::decision_from_metadata, types::SourceDecision},
    windowsimpl::windows::Windows,
};
use std::{collections::HashMap, path::PathBuf};

struct TempPaths(PathBuf);
impl SavePathResolver for TempPaths {
    fn root_dir(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
    fn tmp_unique_path_with_ext(&self, extension: &str) -> String {
        self.0
            .join(format!("{}.{}", uuid::Uuid::new_v4(), extension))
            .to_string_lossy()
            .into_owned()
    }
}

fn main() -> anyhow::Result<()> {
    let input = std::env::args_os()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("paths JSON required"))?;
    let paths: Vec<String> = serde_json::from_slice(&std::fs::read(input)?)?;
    let temporary = tempfile::tempdir()?;
    let resolver = TempPaths(temporary.path().into());
    let windows = Windows::new();
    for src in paths
        .into_iter()
        .filter(|p| p.to_lowercase().ends_with(".lnk"))
    {
        let metas = match windows.shell_link().get_lnk_metadatas(vec![src.clone()]) {
            Ok(value) => value,
            Err(error) => {
                println!(
                    "{}",
                    serde_json::json!({"path":src,"readError":error.to_string()})
                );
                continue;
            }
        };
        let Some(meta) = metas.get(&src) else {
            continue;
        };
        let baseline = matches!(
            decision_from_metadata(&resolver, &src, &metas),
            Ok(SourceDecision::Use(_))
        );
        let mut alternate = HashMap::new();
        alternate.insert(
            src.clone(),
            LnkMetadata {
                path: meta.path.clone(),
                icon: String::new(),
            },
        );
        // 元のアイコンが使える場合はそのまま使い、失敗時だけ起動先を試す。
        let fallback = baseline
            || matches!(
                decision_from_metadata(&resolver, &src, &alternate),
                Ok(SourceDecision::Use(_))
            );
        println!(
            "{}",
            serde_json::json!({"path":src,"baseline":baseline,"fallback":fallback,"icon":meta.icon,"target":meta.path})
        );
    }
    Ok(())
}
