use super::extract_game_zip;
use std::{
    fs,
    io::{Read, Write},
    time::Instant,
};
use zip::{write::FileOptions, CompressionMethod, ZipWriter};

#[test]
#[ignore = "task bench:tauri:archive"]
fn bench_archive_多数の小ファイルと大きなファイルを一時フォルダへ展開する() {
    let root = tempfile::tempdir().unwrap();
    let block: Vec<u8> = (0..65536_u32)
        .map(|i| (i.wrapping_mul(7919) >> 8) as u8)
        .collect();
    for (name, count, size, method) in [
        ("small", 1000, 8192, CompressionMethod::Deflated),
        ("large", 4, 16 * 1024 * 1024, CompressionMethod::Stored),
        (
            "compressed",
            4,
            16 * 1024 * 1024,
            CompressionMethod::Deflated,
        ),
    ] {
        let path = root.path().join(format!("{name}.zip"));
        let mut writer = ZipWriter::new(std::io::BufWriter::new(fs::File::create(&path).unwrap()));
        let filename = |i| format!("作品/data{}/ファイル{i}.bin", i / 100);
        for i in 0..count {
            writer
                .start_file(
                    filename(i),
                    FileOptions::default().compression_method(method),
                )
                .unwrap();
            for n in (0..size).step_by(block.len()) {
                writer
                    .write_all(&block[..block.len().min(size - n)])
                    .unwrap();
            }
        }
        writer.finish().unwrap().flush().unwrap();
        for _ in 0..5 {
            let out = tempfile::tempdir_in(root.path()).unwrap();
            let start = Instant::now();
            extract_game_zip(&path, out.path()).unwrap();
            eprintln!("extract_{name}={:?}", start.elapsed());
            for i in 0..count {
                let mut file = fs::File::open(out.path().join(filename(i))).unwrap();
                let mut buffer = vec![0u8; size.min(block.len())];
                assert_eq!(file.metadata().unwrap().len(), size as u64);
                for _ in (0..size).step_by(block.len()) {
                    file.read_exact(&mut buffer).unwrap();
                    assert_eq!(buffer, block[..buffer.len()]);
                }
            }
        }
    }
}
