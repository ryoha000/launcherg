use super::*;

#[test]
fn descendants_終了した中継や孫を追跡し既存プロセスは除く() {
    let mut ids = HashSet::from([1]);
    let before = HashSet::from([10]);
    descendants(
        &mut ids,
        &HashMap::from([(2, 1), (3, 2), (10, 1), (11, 10)]),
        &before,
    );
    descendants(&mut ids, &HashMap::from([(4, 3), (6, 8)]), &before);
    assert_eq!(ids, HashSet::from([1, 2, 3, 4]));
}

#[test]
fn rank_ランチャーと本体と別経路の候補を区別する() {
    struct Case {
        name: &'static str,
        root: bool,
        child: bool,
        local: bool,
        accept: bool,
    }
    for c in [
        Case {
            name: "Launcher.exe",
            root: true,
            child: false,
            local: true,
            accept: false,
        },
        Case {
            name: "game.exe",
            root: true,
            child: false,
            local: true,
            accept: true,
        },
        Case {
            name: "Game.exe",
            root: false,
            child: true,
            local: false,
            accept: true,
        },
        Case {
            name: "Config.exe",
            root: false,
            child: true,
            local: true,
            accept: false,
        },
        Case {
            name: "msedge.exe",
            root: false,
            child: true,
            local: false,
            accept: false,
        },
        Case {
            name: "game.exe",
            root: false,
            child: false,
            local: true,
            accept: true,
        },
        Case {
            name: "unrelated.exe",
            root: false,
            child: false,
            local: false,
            accept: false,
        },
    ] {
        let result = Candidate {
            path: Some(Path::new(c.name)),
            root: c.root,
            related: c.child,
            new_process: true,
            in_directory: c.local,
            remembered: false,
            has_main_window: true,
        }
        .rank();
        assert_eq!(result.is_some(), c.accept, "{}", c.name);
    }
}
