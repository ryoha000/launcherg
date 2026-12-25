use super::{nearest_value, read_shortcut_target, resolve_open_folder_path};
use domain::{distance::get_comparable_distance, game_matcher::normalize};

#[test]
fn resolve_open_folder_path_ファイルやリンクの親とフォルダー自体を返す() {
    use domain::windows::shell_link::{CreateShortcutRequest, ShellLink};
    use domain::windows::WindowsExt;

    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("作品 フォルダー");
    std::fs::create_dir(&folder).unwrap();
    let target = folder.join("作品.exe");
    let link = temp.path().join("作品.LNK");
    let broken = folder.join("壊れた.lnk");
    std::fs::write(&target, []).unwrap();
    std::fs::write(&broken, b"invalid").unwrap();
    crate::infrastructure::windowsimpl::windows::Windows::new()
        .shell_link()
        .create_bulk(vec![CreateShortcutRequest {
            target_path: target.display().to_string(),
            dest_lnk_path: link.display().to_string(),
            working_dir: None,
            arguments: None,
            icon_path: None,
        }])
        .unwrap();

    struct Case<'a> {
        name: &'a str,
        path: &'a std::path::Path,
    }
    for case in [
        Case {
            name: "通常ファイル",
            path: &target,
        },
        Case {
            name: "フォルダー",
            path: &folder,
        },
        Case {
            name: "大文字のリンク",
            path: &link,
        },
        Case {
            name: "解決できないリンク",
            path: &broken,
        },
    ] {
        let actual = resolve_open_folder_path(case.path.display().to_string()).unwrap();
        assert_eq!(
            std::fs::canonicalize(actual).unwrap(),
            folder.canonicalize().unwrap(),
            "{}",
            case.name
        );
    }
    let path = read_shortcut_target(link.display().to_string()).unwrap();
    assert_eq!(
        std::fs::canonicalize(path).unwrap(),
        target.canonicalize().unwrap()
    );
}

fn original(key: &str, pairs: Vec<(String, String)>) -> Option<(String, f32)> {
    let key = normalize(key);
    let entries: Vec<_> = pairs
        .into_iter()
        .map(|(name, url)| (normalize(&name), normalize(&url)))
        .collect();
    if let Some((_, value)) = entries.iter().find(|(name, _)| name == &key) {
        return Some((value.clone(), 1.0));
    }
    let mut best = 0.0;
    let mut result = None;
    for (name, value) in entries {
        let score = get_comparable_distance(&key, &name);
        if score > best {
            best = score;
            result = Some((value, score));
        }
    }
    result
}

#[test]
fn nearest_value_全角英数や同点でも従来と同じ候補を選ぶ() {
    for (key, candidates) in [
        ("ＡＢＣ", vec!["abc", "ABC"]),
        ("物語1", vec!["物語１付録", "物語1追加"]),
        ("物語1", vec!["物語１付録", "物語1追加", "物語1"]),
        ("星", vec!["月", "空"]),
        ("", vec![""]),
        ("候補なし", vec![]),
    ] {
        let entries: Vec<_> = candidates
            .into_iter()
            .enumerate()
            .map(|(i, title)| (title.into(), format!("URL-{i}")))
            .collect();
        assert_eq!(
            nearest_value(key, entries.clone()),
            original(key, entries),
            "{key}"
        );
    }
}

#[test]
#[ignore = "task bench:tauri:library で明示的に実行する"]
fn bench_library_攻略一覧の候補一万件を検索する() {
    let entries: Vec<_> = (0..10000)
        .map(|i| {
            (
                format!("物語 第{i}巻 ～架空の作品タイトル～"),
                format!("https://example.invalid/game/{i}/game.html"),
            )
        })
        .collect();
    for key in [
        "物語 第9999巻 ～架空の作品タイトル～",
        "物語 第9999巻 ～架空の作品名～",
    ] {
        for _ in 0..5 {
            let pairs = entries.clone();
            let start = std::time::Instant::now();
            let expected = original(key, pairs);
            let before = start.elapsed();
            let pairs = entries.clone();
            let start = std::time::Instant::now();
            let actual = nearest_value(key, pairs);
            let after = start.elapsed();
            assert_eq!(actual, expected);
            println!(
                "nearest_10000 exact={} before={before:?} after={after:?}",
                expected.unwrap().1 == 1.0
            );
        }
    }
}
