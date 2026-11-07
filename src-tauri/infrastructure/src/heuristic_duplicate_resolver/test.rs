use super::*;
use domain::scan::WorkCandidate;
use std::path::PathBuf;

fn item(root: &str, file: &str, id: Option<i32>, score: f32) -> ResolvedWork {
    let root = PathBuf::from(root);
    let mut work = ResolvedWork::new(
        WorkCandidate::new(root.join(file), CandidateKind::Exe),
        format!("作品{id:?}"),
        id.unwrap_or(0),
        score,
    );
    work.egs_id = id;
    work.launch_target = Some(root.join(file));
    work.installation_root = Some(root);
    work
}

#[test]
fn resolve_カタログが同じでも保存先が異なれば統合しない() {
    for ids in [[Some(1), Some(1)], [None, None], [Some(1), None]] {
        let result = HeuristicDuplicateResolver.resolve(vec![
            item("C:/games/A", "a.exe", ids[0], 1.0),
            item("C:/games/B", "b.exe", ids[1], 1.0),
        ]);
        assert_eq!(result.len(), 2);
    }
}

#[test]
fn resolve_同じ保存先の発見経路をまとめて完全一致を優先する() {
    let inputs = vec![
        item("C:/games/A", "a.exe", Some(1), 1.0),
        item("c:/GAMES/a", "b.exe", Some(2), 0.95),
        item("C:/games/A", "c.exe", None, 0.0),
    ];
    for rows in [inputs.clone(), inputs.into_iter().rev().collect()] {
        let result = HeuristicDuplicateResolver.resolve(rows);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].egs_id, Some(1));
    }
}

#[test]
fn resolve_同じ保存先で同程度の候補が競合しても最上位を紐付ける() {
    let result = HeuristicDuplicateResolver.resolve(vec![
        item("C:/games/A", "a.exe", Some(1), 1.0),
        item("C:/games/A", "b.exe", Some(2), 1.0),
    ]);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].egs_id, Some(1));
    assert_eq!(result[0].title, "作品Some(1)");
    assert_eq!(
        result[0].review_reason.as_deref(),
        Some("provisional_catalog")
    );
    assert_eq!(result[0].catalog_candidates.len(), 2);
    assert!(result[0].launch_target.is_some());
}
