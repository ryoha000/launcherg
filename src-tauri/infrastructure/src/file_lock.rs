use std::{fs::File, path::PathBuf};

/// 同じ DB を開くアプリと Native Host で共有する排他ロック。
/// 待機中に非同期ランタイムを塞がず、返したファイルの破棄で解放する。
pub(crate) async fn lock_exclusive(path: PathBuf) -> anyhow::Result<File> {
    tokio::task::spawn_blocking(move || {
        let file = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        fs2::FileExt::lock_exclusive(&file)?;
        Ok(file)
    })
    .await?
}
