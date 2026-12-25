use super::*;

#[test]
fn read_実際のリンクから安全な実行先だけを取得する() {
    struct Case {
        name: &'static str,
        target: PathBuf,
        arguments: &'static str,
        expected: bool,
    }
    let dir = tempfile::tempdir().unwrap();
    let document = dir.path().join("document.html");
    std::fs::write(&document, "document").unwrap();
    let fake_exe = dir.path().join("fake.exe");
    std::fs::write(&fake_exe, "not PE").unwrap();
    let cases = [
        Case {
            name: "valid",
            target: std::env::current_exe().unwrap(),
            arguments: "",
            expected: true,
        },
        Case {
            name: "arguments",
            target: std::env::current_exe().unwrap(),
            arguments: "--open another.exe",
            expected: true,
        },
        Case {
            name: "document",
            target: document,
            arguments: "",
            expected: false,
        },
        Case {
            name: "missing",
            target: dir.path().join("missing.exe"),
            arguments: "",
            expected: false,
        },
        Case {
            name: "invalid",
            target: fake_exe,
            arguments: "",
            expected: false,
        },
    ];
    for case in cases {
        let path = dir.path().join(format!("{}.lnk", case.name));
        unsafe {
            let _com = ComScope::for_reading().unwrap();
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let target = wide(&case.target.to_string_lossy());
            link.SetPath(PCWSTR(target.as_ptr())).unwrap();
            let args = wide(case.arguments);
            link.SetArguments(PCWSTR(args.as_ptr())).unwrap();
            let persist: IPersistFile = link.cast().unwrap();
            let path_wide = wide(&path.to_string_lossy());
            persist.Save(PCWSTR(path_wide.as_ptr()), true).unwrap();
        }
        // 同一スレッドで繰り返し読み、COM の初期化・解放の釣り合いも検証。
        for _ in 0..2 {
            let result = WindowsLaunchMetadataReader::default()
                .read(&WorkCandidate::new(path.clone(), CandidateKind::Shortcut));
            let actual = result.ok().flatten();
            assert_eq!(actual.is_some(), case.expected, "{}", case.name);
            if let Some(actual) = actual {
                assert_eq!(actual.target, case.target);
                assert_eq!(actual.has_arguments, !case.arguments.is_empty());
            }
        }
    }
}

#[test]
fn version_strings_実ファイルの翻訳テーブルから製品情報を読む() {
    let path = PathBuf::from(std::env::var_os("WINDIR").unwrap())
        .join("System32")
        .join("kernel32.dll");
    let (product, description) = version_strings(&path).unwrap();
    assert!(!product.is_empty());
    assert!(!description.is_empty());
}

#[test]
fn read_urlや不正リンクは採用しない() {
    let dir = tempfile::tempdir().unwrap();
    for filename in ["game.url", "game.lnk", "game.exe"] {
        let path = dir.path().join(filename);
        std::fs::write(&path, "[InternetShortcut]\nURL=https://example.com").unwrap();
        let result = WindowsLaunchMetadataReader::default()
            .read(&WorkCandidate::new(path, CandidateKind::Shortcut));
        assert!(result.ok().flatten().is_none());
    }
}

#[test]
fn read_targets_リンク切れや不正ファイルを挟んでも前後の起動先を混同しない() {
    use crate::windowsimpl::shell_link::ShellLinkImpl;
    use domain::windows::shell_link::{CreateShortcutRequest, ShellLink as _};
    let dir = tempfile::tempdir().unwrap();
    let target = std::env::current_exe().unwrap();
    let link = dir.path().join("日本語のリンク.lnk");
    let invalid = dir.path().join("壊れた.lnk");
    let missing = dir.path().join("不明.lnk");
    let text = dir.path().join("非実行.exe");
    std::fs::write(&invalid, b"invalid").unwrap();
    std::fs::write(&text, b"not executable").unwrap();
    ShellLinkImpl::new()
        .create_bulk(vec![CreateShortcutRequest {
            target_path: target.display().to_string(),
            dest_lnk_path: link.display().to_string(),
            working_dir: None,
            arguments: Some("--argument".into()),
            icon_path: None,
        }])
        .unwrap();
    let reader = WindowsLaunchMetadataReader::default();
    let cases = [
        (link.clone(), CandidateKind::Shortcut, Some(target.clone())),
        (invalid, CandidateKind::Shortcut, None),
        (missing, CandidateKind::Shortcut, None),
        (target.clone(), CandidateKind::Exe, Some(target.clone())),
        (text, CandidateKind::Exe, None),
        (link, CandidateKind::Shortcut, Some(target)),
    ];
    let empty = reader.read_targets(&[]);
    let items: Vec<_> = cases
        .iter()
        .map(|(path, kind, _)| WorkCandidate::new(path.clone(), kind.clone()))
        .collect();
    let actual = reader.read_targets(&items);
    assert!(empty.is_empty());
    assert_eq!(actual, cases.map(|(_, _, expected)| expected));
    assert_eq!(
        reader.read(&items[0]).unwrap().unwrap().arguments,
        "--argument"
    );
}

#[test]
#[ignore = "task bench:tauri:scan"]
fn bench_scan_登録済みの実行ファイルとショートカット各五百件の起動先を調べる() {
    use crate::windowsimpl::shell_link::ShellLinkImpl;
    use domain::windows::shell_link::{CreateShortcutRequest, ShellLink as _};

    let dir = tempfile::tempdir().unwrap();
    let mut shortcuts = Vec::new();
    let mut candidates = Vec::new();
    let mut expected = Vec::new();
    // 一時フォルダ内のテスト用実行ファイルを共有し、実行せず起動先の読み取りだけを行う。
    let fixture = dir.path().join("fixture.exe");
    std::fs::copy(crate::test_support::icon_source_exe(), &fixture).unwrap();
    for index in 0..500 {
        let target = dir.path().join(format!("ゲーム {index}.exe"));
        let path = dir.path().join(format!("ショートカット {index}.lnk"));
        std::fs::hard_link(&fixture, &target).unwrap();
        shortcuts.push(CreateShortcutRequest {
            target_path: target.display().to_string(),
            dest_lnk_path: path.display().to_string(),
            working_dir: None,
            arguments: Some(format!("--sample {index}")),
            icon_path: None,
        });
        candidates.push(WorkCandidate::new(target.clone(), CandidateKind::Exe));
        candidates.push(WorkCandidate::new(path, CandidateKind::Shortcut));
        expected.extend([Some(target.clone()), Some(target)]);
    }
    let start = std::time::Instant::now();
    ShellLinkImpl::new().create_bulk(shortcuts).unwrap();
    eprintln!("scan_create_500={:?}", start.elapsed());
    let reader = WindowsLaunchMetadataReader::default();
    for _ in 0..5 {
        let start = std::time::Instant::now();
        let targets = reader.read_targets(&candidates);
        eprintln!("scan_targets_1000={:?}", start.elapsed());
        assert_eq!(targets, expected);
    }
}
