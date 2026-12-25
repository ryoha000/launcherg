use super::extract_game_zip;
use std::{
    fs,
    io::{Cursor, Write},
};
use zip::{write::FileOptions, ZipWriter};

#[test]
fn extract_game_zip_日本語名や重複ファイルを順番通り展開し範囲外のパスを拒否する() {
    struct Case {
        name: &'static str,
        shift_jis: bool,
        accepted: bool,
    }
    for case in [
        Case {
            name: "日本語/本編.bin",
            shift_jis: false,
            accepted: true,
        },
        Case {
            name: r"ゲーム\設定.dat",
            shift_jis: true,
            accepted: true,
        },
        Case {
            name: "data/text.txt",
            shift_jis: false,
            accepted: true,
        },
        Case {
            name: "../outside.txt",
            shift_jis: false,
            accepted: false,
        },
        Case {
            name: r"dir\..\outside.txt",
            shift_jis: false,
            accepted: false,
        },
    ] {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("archive.zip");
        let destination = dir.path().join("output");
        let (encoded, _, _) = encoding_rs::SHIFT_JIS.encode(case.name);
        let filename = if case.shift_jis {
            "X".repeat(encoded.len())
        } else {
            case.name.into()
        };
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = FileOptions::default();
        zip.add_directory("data/", options).unwrap();
        let contents = vec![0xa5; 256 * 1024 + 7];
        for data in [b"first".as_slice(), contents.as_slice()] {
            zip.start_file(&filename, options).unwrap();
            zip.write_all(data).unwrap();
        }
        let mut bytes = zip.finish().unwrap().into_inner();
        if case.shift_jis {
            // ローカルヘッダーと中央ディレクトリの同じ長さの ASCII 名を CP932 に置き換える。
            let positions: Vec<_> = bytes
                .windows(filename.len())
                .enumerate()
                .filter_map(|(i, s)| (s == filename.as_bytes()).then_some(i))
                .collect();
            assert_eq!(positions.len(), 4);
            for index in positions {
                bytes[index..index + filename.len()].copy_from_slice(encoded.as_ref());
            }
        }
        fs::write(&source, bytes).unwrap();

        let result = extract_game_zip(&source, &destination);
        assert_eq!(result.is_ok(), case.accepted, "{} {result:?}", case.name);
        if case.accepted {
            assert_eq!(
                fs::read(destination.join(case.name.replace('\\', "/"))).unwrap(),
                contents
            );
        }
        assert!(!dir.path().join("outside.txt").exists());
    }
}
