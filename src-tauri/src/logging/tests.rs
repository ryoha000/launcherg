use super::*;
use std::{fs, path::Path};

fn open_logs(dir: &Path) -> Box<dyn log::Log> {
    let app = tauri::test::mock_app();
    let (_, _, logger) = file_logs(|file_name| TargetKind::Folder {
        path: dir.to_owned(),
        file_name: Some(file_name.unwrap_or_else(|| "Launcherg".into())),
    })
    .split(app.handle())
    .unwrap();
    logger
}

fn write(logger: &dyn log::Log, target: &str, message: &str) {
    logger.log(
        &log::Record::builder()
            .level(log::Level::Info)
            .target(target)
            .args(format_args!("{message}"))
            .build(),
    );
}

#[test]
fn file_logs_通常ログが大きくても再起動後に終了コードと再起動履歴を追える() {
    const CHILD_SIZE: &str = "LAUNCHERG_TEST_LOG_CHILD_SIZE";
    if let Ok(size) = std::env::var(CHILD_SIZE) {
        let logger = open_logs(Path::new("."));
        write(&*logger, WATCHDOG_LOG, "Launcherg start launcher_pid=100");
        write(&*logger, "sqlx::query", &"x".repeat(size.parse().unwrap()));
        write(
            &*logger,
            "infrastructure::tablet::watchdog",
            "agent exited pid=123 code=0x00000011",
        );
        // Do not flush or run the logger's destructor before the next process opens the files.
        std::process::exit(17);
    }

    for size in [40_001, ROTATE_BYTES as usize + 1] {
        let dir = tempfile::tempdir().unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .current_dir(dir.path())
            .arg("logging::tests::file_logs_通常ログ")
            .env(CHILD_SIZE, size.to_string())
            .output()
            .unwrap();
        assert_eq!(child.status.code(), Some(17), "{child:?}");
        let logger = open_logs(dir.path());
        write(&*logger, WATCHDOG_LOG, "Launcherg start launcher_pid=200");
        write(&*logger, "infrastructure::tablet", "agent ready pid=456");
        drop(logger);

        let text = fs::read_to_string(dir.path().join("tablet-watchdog.log")).unwrap();
        assert!(text.contains("launcher_pid=100"));
        assert!(text.contains("agent exited pid=123 code=0x00000011"));
        assert!(text.contains("launcher_pid=200"));
        assert!(text.contains("agent ready pid=456"));
        assert!(!text.contains("sqlx::query"));
        assert_eq!(text.lines().count(), 4);
        let previous = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("Launcherg_"));
        assert_eq!(previous.is_some(), size > ROTATE_BYTES as usize);
        if let Some(previous) = previous {
            assert!(fs::read_to_string(previous.path())
                .unwrap()
                .contains("pid=123"));
        }
    }
}

#[test]
fn file_logs_監視ログの世代交代で最も古い履歴だけを削除する() {
    let dir = tempfile::tempdir().unwrap();
    for n in 1..KEEP_FILES {
        fs::write(
            dir.path().join(format!("tablet-watchdog_2000-01-0{n}.log")),
            "old",
        )
        .unwrap();
    }
    let logger = open_logs(dir.path());
    write(&*logger, WATCHDOG_LOG, &"z".repeat(ROTATE_BYTES as usize));
    write(&*logger, "infrastructure::tablet::watchdog", "exit code=17");
    drop(logger);

    let logger = open_logs(dir.path());
    write(&*logger, WATCHDOG_LOG, "new start");
    drop(logger);

    let files: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter(|f| {
            f.file_name()
                .to_string_lossy()
                .starts_with("tablet-watchdog")
        })
        .collect();
    assert_eq!(files.len(), KEEP_FILES);
    assert!(!dir.path().join("tablet-watchdog_2000-01-01.log").exists());
    assert!(dir.path().join("tablet-watchdog_2000-01-02.log").exists());
    assert!(files.iter().any(|f| fs::read_to_string(f.path())
        .unwrap()
        .contains("exit code=17")));
    let current = fs::read_to_string(dir.path().join("tablet-watchdog.log")).unwrap();
    assert!(current.contains("new start"));
    assert!(!current.contains("exit code=17"));
}
