use super::WorkPathInput;

#[test]
fn work_path_input_画面から渡されるパスを読み込める() {
    let cases = [
        (
            serde_json::json!({ "type": "exe", "exePath": "C:\\game\\game.exe" }),
            "C:\\game\\game.exe",
        ),
        (
            serde_json::json!({ "type": "lnk", "lnkPath": "C:\\game\\game.lnk" }),
            "C:\\game\\game.lnk",
        ),
    ];

    for (input, expected) in cases {
        let parsed: WorkPathInput = serde_json::from_value(input.clone()).unwrap();
        let actual = match &parsed {
            WorkPathInput::Exe { exe_path } => exe_path,
            WorkPathInput::Lnk { lnk_path } => lnk_path,
        };
        assert_eq!(actual, expected);
        assert_eq!(serde_json::to_value(parsed).unwrap(), input);
    }
}
