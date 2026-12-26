use super::*;

fn job(client: &str, phase: &str) -> InstallJob {
    InstallJob {
        id: format!("{client}:DLsite:RJ1:1"),
        client_id: client.into(),
        store: "DLsite".into(),
        store_id: "RJ1".into(),
        phase: phase.into(),
        hold_reason: None,
        completed: 1,
        expected: 1,
        received_bytes: 100.0,
        total_bytes: 100.0,
        error: if phase == "failed" {
            "展開失敗".into()
        } else {
            String::new()
        },
        updated_at: 0,
    }
}

#[test]
#[ignore = "task bench:tauri:activity で明示的に実行する"]
fn bench_activity_定期通信で履歴を更新する() -> anyhow::Result<()> {
    for count in [0, 30, 200] {
        let root = tempfile::tempdir()?;
        let jobs: Vec<_> = (0..count)
            .map(|i| {
                let mut j = job("browser", if i < 30 { "ready" } else { "downloading" });
                j.id = format!("browser:DLsite:RJ{i}:{i}");
                j.store_id = format!("RJ{i}");
                j
            })
            .collect();
        let mut last = Vec::new();
        for _ in 0..6 {
            let incoming = jobs.clone();
            let start = std::time::Instant::now();
            let retries = exchange(
                root.path(),
                "browser".into(),
                "1".into(),
                incoming,
                vec![],
                vec![],
            )?;
            let written = start.elapsed();
            let start = std::time::Instant::now();
            let state = read(root.path())?;
            let loaded = start.elapsed();
            assert!(retries.is_empty());
            assert_eq!(state.jobs.len(), count);
            let next = state
                .jobs
                .into_iter()
                .map(|job| (job.id, job.updated_at))
                .collect::<Vec<_>>();
            if !last.is_empty() || count == 0 {
                assert_eq!(last, next);
            }
            last = next;
            println!("activity_jobs={count} exchange={written:?} read={loaded:?}");
        }
    }
    Ok(())
}

#[test]
fn merge_jobs_同時刻の報告順と重複と別ブラウザの履歴を保つ() {
    let mut old = job("a", "ready");
    old.id = "a:old".to_owned();
    old.updated_at = 1;
    let mut other = job("b", "downloading");
    other.updated_at = 1;
    let mut first = job("a", "failed");
    first.id = "a:1".into();
    let mut second = job("a", "downloading");
    second.id = "a:2".into();
    let mut last = first.clone();
    last.phase = "ready".into();
    last.error.clear();
    let mut stored = vec![old, other, job("a", "blocked")];

    merge_jobs(&mut stored, vec![first, second, last], "a", 2);

    let actual = stored
        .iter()
        .map(|j| (j.id.as_str(), j.phase.as_str(), j.updated_at))
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        [
            ("a:2", "downloading", 2),
            ("a:1", "ready", 2),
            ("a:old", "ready", 1),
            ("b:DLsite:RJ1:1", "downloading", 1),
        ]
    );
}

#[test]
fn read_未設定なら書き込まず更新中は完成した状態だけ返す() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    assert!(read(root.path())?.clients.is_empty());
    assert!(!root.path().join("integration").exists());
    let write = || {
        exchange(
            root.path(),
            "a".into(),
            "1".into(),
            vec![job("a", "failed")],
            vec![],
            vec![],
        )
    };
    write()?;
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for _ in 0..12 {
                write().unwrap();
            }
        });
        for _ in 0..12 {
            let state = read(root.path()).unwrap();
            assert_eq!(state.clients.len(), 1);
            assert_eq!(state.jobs.len(), 1);
            assert_eq!(state.jobs[0].phase, "failed");
        }
        writer.join().unwrap();
    });
    Ok(())
}

#[test]
fn exchange_再試行は所有ブラウザにだけ渡され応答確認まで保持する() {
    let root = tempfile::tempdir().unwrap();
    let a = job("a", "failed");
    exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![a.clone()],
        vec![],
        vec![],
    )
    .unwrap();
    request_retry(root.path(), &a.id).unwrap();
    request_retry(root.path(), &a.id).unwrap();
    let other = exchange(root.path(), "b".into(), "1".into(), vec![], vec![], vec![]).unwrap();
    assert!(other.is_empty());
    let pending = exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![a.clone()],
        vec![],
        vec![],
    )
    .unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(read(root.path()).unwrap().retries.len(), 1);
    let acked = exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![job("a", "ready")],
        vec![],
        vec![pending[0].id.clone()],
    )
    .unwrap();
    assert!(acked.is_empty());
    assert_eq!(read(root.path()).unwrap().jobs[0].phase, "ready");
    assert!(request_retry(root.path(), &a.id).is_err());
}

#[test]
fn exchange_別ブラウザのジョブと不正な状態を拒否する() {
    let root = tempfile::tempdir().unwrap();
    for invalid in [job("b", "failed"), job("a", "unknown")] {
        assert!(exchange(
            root.path(),
            "a".into(),
            "1".into(),
            vec![invalid],
            vec![],
            vec![]
        )
        .is_err());
    }
    assert!(read(root.path()).unwrap().jobs.is_empty());
}

#[test]
fn exchange_ブラウザの保留を保持し再試行を拒否して解除を反映する() {
    let root = tempfile::tempdir().unwrap();
    let mut blocked = job("a", "blocked");
    blocked.completed = 0;
    blocked.error = "game.part1.exe\nブラウザで確認してください。".into();
    exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![blocked.clone()],
        vec![],
        vec![],
    )
    .unwrap();
    let stored = read(root.path()).unwrap().jobs.remove(0);
    assert_eq!(stored.phase, "blocked");
    assert_eq!(stored.hold_reason, None);
    assert_eq!(stored.error, blocked.error);
    assert!(request_retry(root.path(), &blocked.id).is_err());

    for reason in ["scanning", "review", "paused", "blocked"] {
        blocked.hold_reason = Some(reason.into());
        exchange(
            root.path(),
            "a".into(),
            "1".into(),
            vec![blocked.clone()],
            vec![],
            vec![],
        )
        .unwrap();
        let stored = read(root.path()).unwrap().jobs.remove(0);
        assert_eq!(stored.hold_reason.as_deref(), Some(reason));
        assert!(request_retry(root.path(), &blocked.id).is_err());
    }

    exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![job("a", "downloading")],
        vec![],
        vec![],
    )
    .unwrap();
    let resumed = read(root.path()).unwrap().jobs.remove(0);
    assert_eq!(resumed.phase, "downloading");
    assert!(resumed.hold_reason.is_none());
    assert!(resumed.error.is_empty());
}

#[test]
fn exchange_不正な保留理由や保留以外への理由の付与を拒否する() {
    let root = tempfile::tempdir().unwrap();
    for (phase, reason) in [("blocked", "unknown"), ("failed", "review")] {
        let mut invalid = job("a", phase);
        invalid.hold_reason = Some(reason.into());
        assert!(exchange(
            root.path(),
            "a".into(),
            "1".into(),
            vec![invalid],
            vec![],
            vec![]
        )
        .is_err());
    }
}

#[test]
fn exchange_ブラウザで解除した失敗と再試行依頼を片付ける() {
    let root = tempfile::tempdir().unwrap();
    let failed = job("a", "failed");
    exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![failed.clone()],
        vec![],
        vec![],
    )
    .unwrap();
    request_retry(root.path(), &failed.id).unwrap();
    exchange(root.path(), "a".into(), "1".into(), vec![], vec![], vec![]).unwrap();
    let state = read(root.path()).unwrap();
    assert!(state.jobs.is_empty());
    assert!(state.retries.is_empty());
}

#[test]
fn exchange_同じ状態の再送で履歴時刻を変えず完了履歴を制限する() {
    let root = tempfile::tempdir().unwrap();
    let failed = job("a", "failed");
    exchange(
        root.path(),
        "a".into(),
        "1".into(),
        vec![failed.clone()],
        vec![],
        vec![],
    )
    .unwrap();
    let at = read(root.path()).unwrap().jobs[0].updated_at;
    let mut jobs = (0..40)
        .map(|i| {
            let mut j = job("a", "ready");
            j.id = format!("a:{i}");
            j
        })
        .collect::<Vec<_>>();
    jobs.push(failed.clone());
    exchange(root.path(), "a".into(), "1".into(), jobs, vec![], vec![]).unwrap();
    let state = read(root.path()).unwrap();
    assert_eq!(state.jobs.len(), 31);
    assert_eq!(
        state
            .jobs
            .iter()
            .find(|j| j.id == failed.id)
            .unwrap()
            .updated_at,
        at
    );
}

#[test]
fn exchange_同じ報告だけ接続時刻を分離し進捗や期限の変化は即座に保存する() -> anyhow::Result<()> {
    struct Case {
        name: &'static str,
        elapsed_ms: i64,
        change: fn(&mut InstallJob),
        snapshot: bool,
    }
    for case in [
        Case {
            name: "同じ進捗",
            elapsed_ms: 3000,
            change: |_| (),
            snapshot: false,
        },
        Case {
            name: "接続時刻の定期保存",
            elapsed_ms: SNAPSHOT_INTERVAL_MS,
            change: |_| (),
            snapshot: true,
        },
        Case {
            name: "件数の変化",
            elapsed_ms: 3000,
            change: |job| job.expected += 1,
            snapshot: true,
        },
        Case {
            name: "容量の変化",
            elapsed_ms: 3000,
            change: |job| job.total_bytes += 50.0,
            snapshot: true,
        },
        Case {
            name: "エラー通知",
            elapsed_ms: 3000,
            change: |job| job.phase = "failed".into(),
            snapshot: true,
        },
    ] {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("integration");
        fs::create_dir_all(&dir)?;
        let path = dir.join("activity.json");
        let stored = job("a", "downloading");
        let now = chrono::Utc::now().timestamp_millis();
        let original = serde_json::to_vec(&ActivityState {
            clients: vec![BrowserClient {
                id: "a".into(),
                version: "1".into(),
                last_seen: now - case.elapsed_ms,
            }],
            jobs: vec![stored.clone()],
            ..Default::default()
        })?;
        fs::write(&path, &original)?;
        let mut reported = stored;
        (case.change)(&mut reported);

        exchange(
            root.path(),
            "a".into(),
            "1".into(),
            vec![reported.clone()],
            vec![],
            vec![],
        )?;
        let state = read(root.path())?;

        assert_eq!(fs::read(&path)? != original, case.snapshot, "{}", case.name);
        assert!(state.clients[0].last_seen >= now, "{}", case.name);
        reported.updated_at = state.jobs[0].updated_at;
        assert_eq!(state.jobs, vec![reported], "{}", case.name);
        if !case.snapshot {
            assert!(fs::metadata(dir.join("activity.lock"))?.len() < 128);
            exchange(root.path(), "b".into(), "1".into(), vec![], vec![], vec![])?;
            let merged = read(root.path())?;
            assert_eq!(merged.clients.len(), 2);
            assert_eq!(merged.clients[0].last_seen, state.clients[0].last_seen);
            assert_eq!(merged.jobs, state.jobs);
        }
    }
    Ok(())
}

#[test]
fn apply_heartbeat_不完全な記録や別世代の時刻を無視する() -> anyhow::Result<()> {
    struct Case {
        record: &'static [u8],
        seen: i64,
    }
    for case in [
        Case {
            record: b"",
            seen: 100,
        },
        Case {
            record: br#"{"client":"a","snapshot":100,"seen":"#,
            seen: 100,
        },
        Case {
            record: br#"{"client":"a","snapshot":100,"seen":500}"#,
            seen: 500,
        },
        Case {
            record: br#"{"client":"a","snapshot":101,"seen":500}"#,
            seen: 100,
        },
        Case {
            record: br#"{"client":"b","snapshot":100,"seen":500}"#,
            seen: 100,
        },
        Case {
            record: br#"{"client":"a","snapshot":100,"seen":99}"#,
            seen: 100,
        },
        Case {
            record: br#"{"client":"a","snapshot":100,"seen":9100}"#,
            seen: 100,
        },
    ] {
        let root = tempfile::tempdir()?;
        let path = root.path().join("activity.lock");
        fs::write(&path, case.record)?;
        let mut state = ActivityState {
            clients: vec![BrowserClient {
                id: "a".into(),
                version: "1".into(),
                last_seen: 100,
            }],
            ..Default::default()
        };

        apply_heartbeat(&mut state, &fs::File::open(path)?)?;

        assert_eq!(state.clients[0].last_seen, case.seen, "{:?}", case.record);
    }
    Ok(())
}
