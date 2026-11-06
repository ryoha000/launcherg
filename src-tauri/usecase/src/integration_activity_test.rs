use super::*;

fn job(client: &str, phase: &str) -> InstallJob {
    InstallJob {
        id: format!("{client}:DLsite:RJ1:1"),
        client_id: client.into(),
        store: "DLsite".into(),
        store_id: "RJ1".into(),
        phase: phase.into(),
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
    assert_eq!(stored.error, blocked.error);
    assert!(request_retry(root.path(), &blocked.id).is_err());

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
    assert!(resumed.error.is_empty());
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
