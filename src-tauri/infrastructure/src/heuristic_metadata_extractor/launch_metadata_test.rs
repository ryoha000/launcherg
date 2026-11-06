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
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            let _com = ComGuard(true);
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
