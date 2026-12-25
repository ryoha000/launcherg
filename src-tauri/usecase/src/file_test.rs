use super::*;

struct Paths(String);
impl SavePathResolver for Paths {
    fn root_dir(&self) -> String {
        self.0.clone()
    }
}

#[tokio::test]
async fn get_play_time_minutes_空ファイルと壊れた行と長い履歴を読み込む() -> anyhow::Result<()> {
    struct Case {
        lines: usize,
        expected: f32,
    }
    let dir = tempfile::tempdir()?;
    let resolver = Arc::new(Paths(dir.path().to_string_lossy().into_owned()));
    let uc = FileUseCase::new(resolver.clone());
    let id = StrId::<Work>::new("example".into());
    assert_eq!(uc.get_play_time_minutes(id.clone()).await?, 0.0);
    for case in [
        Case {
            lines: 0,
            expected: 0.0,
        },
        Case {
            lines: 1,
            expected: 1.5,
        },
        Case {
            lines: 10_000,
            expected: 15_000.0,
        },
    ] {
        let data = "broken\n{\"minutes\":1.5,\"startDate\":\"2026-12-26\"}\r\n".repeat(case.lines);
        std::fs::write(
            resolver.play_history_jsonl_path(id.clone()),
            data.trim_end(),
        )?;

        let total = uc.get_play_time_minutes(id.clone()).await?;

        assert_eq!(total, case.expected);
    }
    Ok(())
}

#[tokio::test]
async fn upload_image_数値とuuidのメモを分離しパス指定を受け付けない() -> anyhow::Result<()> {
    struct Case {
        id: &'static str,
        valid: bool,
    }
    let dir = tempfile::tempdir()?;
    let uc = FileUseCase::new(Arc::new(Paths(dir.path().to_string_lossy().into_owned())));
    let bytes = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x00";
    for case in [
        Case {
            id: "12345",
            valid: true,
        },
        Case {
            id: "238fa76f-e064-4dcf-a41d-e110f4dcfc42",
            valid: true,
        },
        Case {
            id: "../unexpected",
            valid: false,
        },
        Case {
            id: "invalid\\sub",
            valid: false,
        },
        Case {
            id: "C:\\",
            valid: false,
        },
        Case {
            id: "",
            valid: false,
        },
    ] {
        let path = uc.upload_image(case.id, bytes).await;

        assert_eq!(path.is_ok(), case.valid, "{}", case.id);
        if let Ok(path) = path {
            assert!(std::path::Path::new(&path)
                .starts_with(dir.path().join("game-memos").join(case.id)));
            assert_eq!(std::fs::read(path)?, bytes);
        }
    }
    assert!(uc.upload_image("12345", b"text").await.is_err());
    Ok(())
}
