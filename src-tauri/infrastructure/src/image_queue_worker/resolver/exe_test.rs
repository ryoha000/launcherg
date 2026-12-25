use std::fs;
use std::path::Path;

use domain::service::save_path_resolver::DirsSavePathResolver;

use super::exe::resolve;
use crate::image_queue_worker::types::SourceDecision;

#[cfg(windows)]
#[test]
fn extract_同梱の抽出プログラムと画像を比較する() -> anyhow::Result<()> {
    use crate::image_queue_worker::sidecar::{ExtractIconRunner, ExtractIconRunnerImpl};
    crate::test_support::ensure_extract_icon_sidecar();
    let dir = tempfile::tempdir()?;
    let fixture = crate::test_support::icon_source_exe();
    let path = dir.path().join("日本語 path.exe");
    fs::copy(fixture, &path)?;
    let expected_file = dir.path().join("expected.png");
    let runner = ExtractIconRunnerImpl::new();
    assert!(runner.extract_icon(48, path.to_str().unwrap(), expected_file.to_str().unwrap())?);
    let expected = image::open(expected_file)?.into_rgba8();

    let actual = crate::windowsimpl::icon::extract(path.to_str().unwrap())?;

    assert_eq!(actual.dimensions(), expected.dimensions());
    assert!(
        actual.as_raw() == expected.as_raw(),
        "抽出した RGBA 画素が一致しません"
    );
    Ok(())
}

#[test]
fn exe_存在しない場合は_skip() {
    let resolver = DirsSavePathResolver::default();
    let res = resolve(&resolver, "C:/not-exists/app.exe").unwrap();
    match res {
        SourceDecision::FallbackDefaultAndSkip { .. } => {}
        _ => panic!("expected skip"),
    }
}

#[test]
fn exe_sidecar成功時_pngの一時パスが返る_クリーンアップ() {
    crate::test_support::ensure_extract_icon_sidecar();
    let exe = crate::test_support::icon_source_exe();

    let resolver = DirsSavePathResolver::default();

    // Act
    let res = resolve(&resolver, &exe.to_string_lossy()).unwrap();

    // Assert & cleanup
    match res {
        SourceDecision::Use(local) => {
            assert!(Path::new(local.path()).exists());
            let path = local.path().to_string();
            drop(local);
            assert!(!Path::new(&path).exists());
        }
        _ => panic!("expected Use(local)"),
    }
}
