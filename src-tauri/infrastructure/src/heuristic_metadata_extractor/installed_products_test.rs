use super::*;

#[test]
fn parse_保存先内のexeだけ採用して明記されたバージョンだけ分離する() {
    struct Case {
        title: &'static str,
        version: &'static str,
        location: &'static str,
        icon: &'static str,
        expected: Option<&'static str>,
    }
    for case in [
        Case {
            title: "作品　1.0.0",
            version: "1.0.0",
            location: r"G:\game\Work",
            icon: r"G:\game\Work\Main.exe",
            expected: Some("作品"),
        },
        Case {
            title: "作品1.0.0",
            version: "1.0.0",
            location: r"G:\game\Work",
            icon: r"G:\game\Work\Main.exe",
            expected: Some("作品"),
        },
        Case {
            title: "作品 1.00",
            version: "1.00",
            location: r"G:\game\Work\",
            icon: r"G:\game\Work\Main.exe",
            expected: Some("作品"),
        },
        Case {
            title: "作品2",
            version: "2",
            location: r"G:\game\Work",
            icon: r#""G:\game\Work\Main.exe",0"#,
            expected: Some("作品2"),
        },
        Case {
            title: "作品 1.00",
            version: "",
            location: r"G:\game\Work",
            icon: r"G:\game\Work\Main.exe,0",
            expected: Some("作品 1.00"),
        },
        Case {
            title: "作品",
            version: "",
            location: r"G:\game\Work",
            icon: r"G:\game\Work2\Main.exe",
            expected: None,
        },
        Case {
            title: "作品",
            version: "",
            location: r"G:\game\Work",
            icon: r"G:\game\Work\icon.ico",
            expected: None,
        },
        Case {
            title: "作品",
            version: "",
            location: "",
            icon: r"G:\game\Work\Main.exe",
            expected: None,
        },
    ] {
        let actual = parse(case.title, case.version, case.location, case.icon).map(|p| p.title);
        assert_eq!(actual.as_deref(), case.expected, "{}", case.icon);
    }
}
