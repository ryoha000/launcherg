use super::*;

struct TestPaths(PathBuf);

impl SavePathResolver for TestPaths {
    fn root_dir(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    fn image_storage_root_dir(&self) -> String {
        self.0.join("new").to_string_lossy().into_owned()
    }
}

#[test]
fn existing_個別確認と一括確認で保存先と画像形式の優先順が一致する() {
    struct Case {
        id: &'static str,
        files: &'static [&'static str],
        expected: Option<&'static str>,
    }
    let cases = [
        Case {
            id: "both",
            files: &["new/thumbnails/both.webp", "new/thumbnails/both.png"],
            expected: Some("new/thumbnails/both.webp"),
        },
        Case {
            id: "moved",
            files: &["thumbnails/moved.webp", "new/thumbnails/moved.png"],
            expected: Some("new/thumbnails/moved.png"),
        },
        Case {
            id: "old",
            files: &["thumbnails/old.png"],
            expected: Some("thumbnails/old.png"),
        },
        Case {
            id: "missing",
            files: &[],
            expected: None,
        },
    ];
    let root = tempfile::tempdir().unwrap();
    let resolver = TestPaths(root.path().to_owned());
    for case in &cases {
        for file in case.files {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"image").unwrap();
        }
    }
    std::fs::create_dir(root.path().join("new/thumbnails/missing.webp")).unwrap();
    std::fs::create_dir(root.path().join("game-icons")).unwrap();
    std::fs::write(root.path().join("game-icons/icon.png"), b"icon").unwrap();

    for count in [1, 10_000] {
        let thumbnails = ImagePaths::thumbnails(&resolver, count);
        let icons = ImagePaths::icons(&resolver, count);
        for case in &cases {
            let actual = thumbnails.existing(case.id);
            let from_index = thumbnails.existing_index(case.id).map(|index| {
                let (directory, extension) = thumbnails.locations().nth(index).unwrap();
                directory.join(format!("{}.{extension}", case.id))
            });
            assert_eq!(from_index, actual);
            assert_eq!(actual, case.expected.map(|p| root.path().join(p)));
            assert_eq!(
                actual.unwrap_or_else(|| thumbnails.destination(case.id)),
                PathBuf::from(resolver.thumbnail_path(case.id)),
            );
        }
        assert_eq!(
            icons.existing("icon"),
            Some(root.path().join("game-icons/icon.png"))
        );
        assert_eq!(icons.existing("other"), None);
    }
}

#[test]
fn existing_再読込すると新たに保存した画像が優先される() {
    let root = tempfile::tempdir().unwrap();
    let resolver = TestPaths(root.path().to_owned());
    let paths = ImagePaths::thumbnails(&resolver, 100);
    let path = paths.destination("new");
    assert!(paths.existing("new").is_none());
    std::fs::write(&path, b"image").unwrap();
    assert_eq!(
        ImagePaths::thumbnails(&resolver, 100).existing("new"),
        Some(path)
    );
}
