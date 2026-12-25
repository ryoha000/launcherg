use super::*;

#[test]
#[ignore = "task bench:tauri:scan"]
fn bench_scan_同じフォルダーの候補に対してゲーム構成を調べる() {
    // フォルダーの再走査・各実行ファイルのバージョン確認のコストを測る。
    for (count, recognized) in [(128, false), (32, true)] {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..1000 {
            fs::write(dir.path().join(format!("resource{i}.bin")), []).unwrap();
        }
        if recognized {
            for name in ["script.arc", "voice.arc", "bgm.arc"] {
                fs::write(dir.path().join(name), []).unwrap();
            }
        }
        let candidates: Vec<_> = (0..count)
            .map(|i| {
                let path = dir.path().join(format!("ゲーム{i}.exe"));
                pe(&path);
                path
            })
            .collect();
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let scan = ScanInspections::default();
            let found = candidates
                .iter()
                .filter_map(|path| scan.inspect(path, ""))
                .map(|install| install.launch_candidates.len())
                .sum::<usize>();
            eprintln!("scan_folder_{count}={:?}", start.elapsed());
            assert_eq!(found, if recognized { count * count } else { 0 });
        }
    }
}

fn pe(path: &Path) {
    let mut bytes = vec![0u8; 88];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64u32.to_le_bytes());
    bytes[64..68].copy_from_slice(b"PE\0\0");
    bytes[86..88].copy_from_slice(&2u16.to_le_bytes());
    fs::write(path, bytes).unwrap();
}

#[test]
fn inspect_対応するゲームデータと実行可能な本体の組を必要とする() {
    struct Case {
        files: &'static [&'static str],
        exes: &'static [&'static str],
        expected: &'static [&'static str],
    }
    for case in [
        Case {
            files: &[],
            exes: &["Game.exe"],
            expected: &[],
        },
        Case {
            files: &["README.txt", "large.bin"],
            exes: &["Game.exe"],
            expected: &[],
        },
        Case {
            files: &["Game.pfs"],
            exes: &["Game.exe", "Updater.exe"],
            expected: &["Game.exe"],
        },
        Case {
            files: &["data.xp3", "voice.xp3"],
            exes: &["Main.exe", "SupportTools.exe"],
            expected: &["Main.exe"],
        },
        Case {
            files: &["data.xp3", "voice.xp3"],
            exes: &["Main.exe", "Second.exe"],
            expected: &["Main.exe", "Second.exe"],
        },
        Case {
            files: &["UnityPlayer.dll", "Game_Data/globalgamemanagers"],
            exes: &["Game.exe", "UnityCrashHandler64.exe"],
            expected: &["Game.exe"],
        },
        Case {
            files: &["UnityPlayer.dll", "Game_Data/random.bin"],
            exes: &["Game.exe"],
            expected: &[],
        },
        Case {
            files: &["script.arc", "voice.arc", "bgm.arc"],
            exes: &["AdvHD.exe", "setup.exe", "launcher.exe"],
            expected: &["AdvHD.exe"],
        },
        Case {
            files: &["Gameexe.dat", "Scene.pck"],
            exes: &["SiglusEngine.exe"],
            expected: &["SiglusEngine.exe"],
        },
    ] {
        let dir = tempfile::tempdir().unwrap();
        for file in case.files {
            let path = dir.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "data").unwrap();
        }
        for name in case.exes {
            pe(&dir.path().join(name));
        }
        let result = ScanInspections::default().inspect(&dir.path().join(case.exes[0]), "");
        let actual: Vec<_> = result
            .map(|r| {
                r.launch_candidates
                    .into_iter()
                    .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(actual, case.expected, "{:?}", case.files);
    }
}

#[test]
fn inspect_同じフォルダーの並列検査結果はスキャンをまたいで使わない() {
    struct Case {
        installed: bool,
    }
    for case in [Case { installed: true }, Case { installed: false }] {
        // Arrange
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("本体.exe");
        let other = dir.path().join("別.exe");
        let data = dir.path().join("本体.pfs");
        pe(&target);
        pe(&other);
        if case.installed {
            fs::write(&data, []).unwrap();
        }
        let scan = ScanInspections::default();

        // Act
        let found = std::thread::scope(|scope| {
            let first = scope.spawn(|| scan.inspect(&target, ""));
            let second = scan.inspect(&other, "");
            [first.join().unwrap(), second]
        });
        if case.installed {
            fs::remove_file(&data).unwrap();
        } else {
            fs::write(&data, []).unwrap();
        }

        // Assert
        assert_eq!(scan.folders.lock().unwrap().len(), 1);
        for install in found.into_iter().chain([scan.inspect(&other, "")]) {
            assert_eq!(install.is_some(), case.installed);
            if let Some(result) = install {
                assert_eq!(result.launch_candidates, std::slice::from_ref(&target));
            }
        }
        let next = ScanInspections::default().inspect(&target, "");
        assert_ne!(next.is_some(), case.installed);
    }
}

#[test]
fn inspect_拡張子だけexeのファイルを本体にしない() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Fake.exe"), "not an executable").unwrap();
    fs::write(dir.path().join("Fake.pfs"), "data").unwrap();
    assert!(ScanInspections::default()
        .inspect(&dir.path().join("Fake.exe"), "")
        .is_none());
}

#[test]
fn inspect_siglusのランチャー配下で同じ本体のデータと設定を集める() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = dir.path().join("起動する.exe");
    pe(&launcher);
    let data = dir.path().join("renamed/a/b/files");
    let settings = dir.path().join("options");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir(&settings).unwrap();
    let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode("#GAME_TITLE = \"モザイクの天使\"\r\n");
    fs::write(settings.join("日本語.INI"), sjis).unwrap();
    fs::write(data.join("Gameexe.dat"), []).unwrap();
    fs::write(settings.join("Scene.pck"), []).unwrap();
    assert!(ScanInspections::default()
        .inspect(&launcher, "SiglusStart")
        .is_none());

    fs::write(data.join("Scene.pck"), []).unwrap();
    let scan = ScanInspections::default();
    assert!(scan.inspect(&launcher, "別のランチャー").is_none());
    let install = scan.inspect(&launcher, "SiglusStart").unwrap();
    assert_eq!(install.config_titles, ["モザイクの天使"]);
    assert_eq!(install.root, dir.path());
    assert_eq!(install.launch_candidates, [launcher.clone()]);

    fs::write(settings.join("Gameexe.dat"), []).unwrap();
    assert!(ScanInspections::default()
        .inspect(&launcher, "SiglusStart")
        .is_none());
}

#[test]
fn is_helper_補助ツールとゲーム本体を区別する() {
    for (name, expected) in [
        ("FileCheck.exe", true),
        ("Filechk.exe", true),
        ("EngineSetting.exe", true),
        ("DXSETUP.exe", true),
        ("vc_redist.x86.exe", true),
        ("_uninst.exe", true),
        ("updchk.exe", true),
        ("ゲームの設定.lnk", true),
        ("Game.exe", false),
        ("setup.exe", false),
        ("FileCheckerAdventure.exe", false),
    ] {
        assert_eq!(is_helper(name), expected, "{name}");
    }
}

#[test]
fn inspect_補助ツールを候補から外して同じフォルダの本体を見つける() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["script.arc", "voice.arc", "bgm.arc"] {
        fs::write(dir.path().join(name), b"data").unwrap();
    }
    for name in [
        "Game.exe",
        "FileCheck.exe",
        "DXSETUP.exe",
        "vc_redist.x86.exe",
    ] {
        pe(&dir.path().join(name));
    }
    let result = ScanInspections::default()
        .inspect(&dir.path().join("FileCheck.exe"), "")
        .unwrap();
    assert_eq!(result.launch_candidates, vec![dir.path().join("Game.exe")]);
}
