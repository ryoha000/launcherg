use chrono::Local;
use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use domain::{
    game_matcher::config::{
        is_helper_executable, INSTALL_EXCLUDE_DIR_NAMES, INSTALL_PRIORITY_NAMES,
    },
    repository::{
        manager::RepositoryManager,
        work_download_path::WorkDownloadPathRepository,
        works::{DlsiteWorkRepository, DmmWorkRepository, WorkRepository},
        RepositoriesExt,
    },
    scan::FileSystem,
    service::{
        save_path_resolver::SavePathResolver,
        work_linker::{WorkLinkTask, WorkLinker},
    },
    StrId,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InstallCandidateRank {
    kind_score: i32,
    exact_name_score: i32,
    stem_len: Reverse<usize>,
    path: Reverse<String>,
}

pub struct DownloadsUseCase<U, R, FS, WL>
where
    U: RepositoryManager<R> + Send + Sync + 'static,
    R: RepositoriesExt + Send + Sync + 'static,
    FS: FileSystem,
    WL: WorkLinker,
{
    pub manager: Arc<U>,
    pub resolver: Arc<dyn SavePathResolver>,
    fs: Arc<FS>,
    linker: Arc<WL>,
    _marker: std::marker::PhantomData<R>,
}

impl<U, R, FS, WL> DownloadsUseCase<U, R, FS, WL>
where
    U: RepositoryManager<R> + Send + Sync + 'static,
    R: RepositoriesExt + Send + Sync + 'static,
    FS: FileSystem + Send + Sync + 'static,
    WL: WorkLinker + Send + Sync + 'static,
{
    /// DownloadsUseCase を生成する。
    ///
    /// - manager: リポジトリ操作を仲介するマネージャ
    /// - resolver: ダウンロード先ディレクトリを解決するサービス
    pub fn new(
        manager: Arc<U>,
        resolver: Arc<dyn SavePathResolver>,
        fs: Arc<FS>,
        linker: Arc<WL>,
    ) -> Self {
        Self {
            manager,
            resolver,
            fs,
            linker,
            _marker: std::marker::PhantomData,
        }
    }
    /// DMM の `store_id` から、対応する作品 (`Work`) の ID を検索して返す。
    /// 見つからない場合はエラーを返す。
    pub async fn resolve_dmm_work_id(
        &self,
        store_id: &str,
    ) -> anyhow::Result<StrId<domain::works::Work>> {
        let maybe = self
            .manager
            .run(|repos| {
                let sid = store_id.to_string();
                Box::pin(async move {
                    Ok::<_, anyhow::Error>(
                        repos
                            .dmm_work()
                            .find_by_store_id(&sid)
                            .await?
                            .map(|w| w.work_id),
                    )
                })
            })
            .await?;
        if let Some(id) = maybe {
            Ok(id)
        } else {
            anyhow::bail!(format!("dmm work not found: store_id={}", store_id))
        }
    }

    /// DLsite の `store_id` から対応する作品 ID を検索して返す。
    /// 見つからない場合はエラーを返す。
    pub async fn resolve_dlsite_work_id(
        &self,
        store_id: &str,
    ) -> anyhow::Result<StrId<domain::works::Work>> {
        let sid = store_id.to_string();
        let maybe = self
            .manager
            .run(move |repos| {
                Box::pin(async move {
                    Ok::<_, anyhow::Error>(
                        repos
                            .dlsite_work()
                            .find_by_store_id(&sid)
                            .await?
                            .map(|w| w.work_id),
                    )
                })
            })
            .await?;
        if let Some(id) = maybe {
            Ok(id)
        } else {
            anyhow::bail!(format!("dlsite work not found: store_id={}", store_id))
        }
    }

    /// ダウンロードした作品の保存先パスを記録する。
    /// `work_id` が `None` の場合は何もせず成功として返す。
    pub async fn save_download_path(
        &self,
        work_id: StrId<domain::works::Work>,
        path: &str,
    ) -> anyhow::Result<()> {
        let p = path.to_string();
        self.manager
            .run(|repos| {
                let p2 = p.clone();
                Box::pin(async move { repos.work_download_path().add(work_id, &p2).await })
            })
            .await?;
        Ok(())
    }

    /// ダウンロード済みゲームのルートディレクトリの絶対パスを返す。
    pub fn downloaded_games_dir(&self) -> String {
        self.resolver.downloaded_games_dir()
    }

    /// Retrying an acknowledged request never installs it twice. Original archives are retained.
    pub async fn handle_completed(
        &self,
        request_id: &str,
        items: &[String],
        work_id: StrId<domain::works::Work>,
    ) -> anyhow::Result<PathBuf> {
        let mut job = super::download_job::DownloadJob::open(
            Path::new(&self.resolver.root_dir()),
            request_id,
            &work_id.value,
            items,
        )?;
        if let Some(path) = job.completed_path() {
            return Ok(path);
        }
        let result = if items.len() == 1 {
            self.handle_single(&items[0], work_id).await
        } else {
            self.handle_split(items, work_id).await
        };
        job.record(&result)?;
        result
    }

    /// 単一ファイル（例: `.zip`）またはディレクトリを取り込み、
    /// 必要に応じて展開または移動して保存先を記録する。
    ///
    /// - `.zip` の場合: UTF-8 / Windows日本語のファイル名を保持して展開
    /// - ディレクトリの場合: ルート直下に移動
    /// - それ以外のファイルはエラー
    pub async fn handle_single(
        &self,
        filename: &str,
        work_id: StrId<domain::works::Work>,
    ) -> anyhow::Result<PathBuf> {
        let dst_root = PathBuf::from(self.downloaded_games_dir());
        let src = Path::new(filename);
        let name = src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download");
        let lower = name.to_lowercase();
        // 決定: 保存先は `${work_id}_yyyymmddhhmmss`（存在時は `_2` 以降）
        let dst_dir = self
            .make_unique_work_subdir(&dst_root, work_id.clone())
            .await?;
        if lower.ends_with(".zip") {
            let source = src.to_path_buf();
            let destination = dst_dir.clone();
            tokio::task::spawn_blocking(move || {
                std::fs::create_dir_all(&destination)?;
                extract_game_zip(&source, &destination)
            })
            .await??;
        } else if src.is_dir() {
            std::fs::create_dir_all(&dst_root)?;
            std::fs::rename(src, &dst_dir)?;
        } else {
            anyhow::bail!("unsupported file: {}", name);
        }
        self.save_download_path(work_id.clone(), &dst_dir.to_string_lossy())
            .await?;
        self.register_installed_work(work_id, &dst_dir).await?;
        Ok(dst_dir)
    }

    /// 分割アーカイブ等を想定し、項目リストから自己解凍 `exe` を探して実行し展開する。
    /// 実行時は `-d<展開先>` と `-s` を付与（Windows 限定）。
    /// 実行可能ファイルが見つからない場合はエラーを返す。
    pub async fn handle_split(
        &self,
        items: &[String],
        work_id: StrId<domain::works::Work>,
    ) -> anyhow::Result<PathBuf> {
        let dst_root = PathBuf::from(self.downloaded_games_dir());
        std::fs::create_dir_all(&dst_root)?;
        // 保存先は `${work_id}_yyyymmddhhmmss`（存在時は `_2` 以降）
        let dst_dir = self
            .make_unique_work_subdir(&dst_root, work_id.clone())
            .await?;
        std::fs::create_dir_all(&dst_dir)?;
        if let Some(exe) = items.iter().find(|p| p.to_lowercase().ends_with(".exe")) {
            let mut command = std::process::Command::new(exe);
            command
                .args([&format!("-d{}", dst_dir.display()), "-s"])
                .current_dir(Path::new(exe).parent().unwrap_or(Path::new(".")));
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            let output = tokio::task::spawn_blocking(move || command.output()).await??;
            anyhow::ensure!(
                output.status.success(),
                "アーカイブの展開に失敗しました ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            self.save_download_path(work_id.clone(), &dst_dir.to_string_lossy())
                .await?;
            self.register_installed_work(work_id, &dst_dir).await?;
            Ok(dst_dir)
        } else {
            anyhow::bail!("no executable found")
        }
    }

    /// `${work_id}_yyyymmddhhmmss` 形式のサブディレクトリを作成し、既存時は `_2`, `_3` ... を付けて一意化して返す。
    async fn make_unique_work_subdir(
        &self,
        dst_root: &Path,
        work_id: StrId<domain::works::Work>,
    ) -> anyhow::Result<PathBuf> {
        let wid = work_id.value;
        let now = Local::now();
        let ts = now.format("%Y%m%d%H%M%S").to_string();
        let base_name = format!("{}_{}", wid, ts);
        let mut candidate = dst_root.join(&base_name);
        if !candidate.exists() {
            return Ok(candidate);
        }
        let mut suffix = 2;
        loop {
            let name = format!("{}_{}", base_name, suffix);
            candidate = dst_root.join(&name);
            if !candidate.exists() {
                return Ok(candidate);
            }
            suffix += 1;
        }
    }

    pub async fn register_installed_work(
        &self,
        work_id: StrId<domain::works::Work>,
        install_dir: &Path,
    ) -> anyhow::Result<()> {
        let fs = self.fs.clone();
        let root = install_dir.to_owned();
        let selected = tokio::task::spawn_blocking(move || {
            let iter = fs
                .walk_dir(vec![root.clone()], None, None)
                .inspect_err(|err| {
                    log::warn!(
                        "failed to enumerate candidates: {} ({})",
                        root.display(),
                        err
                    );
                })?;
            let folder = root
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_lowercase();
            let mut best = None;
            let mut best_rank = None;
            for candidate in iter {
                if !matches!(
                    candidate.kind,
                    domain::scan::CandidateKind::Exe | domain::scan::CandidateKind::Shortcut
                ) || Self::is_excluded_install_candidate(&candidate.path)
                {
                    continue;
                }
                let rank = Self::rank_install_candidate(&folder, &candidate.kind, &candidate.path);
                if best_rank.as_ref().is_none_or(|current| rank > *current) {
                    best_rank = Some(rank);
                    best = Some(candidate);
                }
            }
            Ok::<_, anyhow::Error>(best)
        })
        .await??;
        let Some(candidate) = selected else {
            log::warn!(
                "no executable candidates found in {}",
                install_dir.display()
            );
            anyhow::bail!(
                "展開先に起動可能なゲームが見つかりません: {}",
                install_dir.display()
            );
        };

        self.record_install_metadata(work_id.clone(), &candidate.path)
            .await?;
        self.linker
            .ensure_links(vec![WorkLinkTask {
                work_id,
                kind: candidate.kind,
                src: candidate.path,
            }])
            .await
    }

    fn rank_install_candidate(
        install_dir_name: &str,
        kind: &domain::scan::CandidateKind,
        path: &Path,
    ) -> InstallCandidateRank {
        let kind_score = match kind {
            domain::scan::CandidateKind::Exe => 2,
            domain::scan::CandidateKind::Shortcut => 1,
            _ => 0,
        };

        let path_string = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let stem = path
            .file_stem()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let parent = path
            .parent()
            .and_then(|v| v.file_name())
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let file_name_is_priority = INSTALL_PRIORITY_NAMES.iter().any(|name| file_name == *name);

        // 主exeは「インストール先ディレクトリ名」またはその直下の親フォルダ名と
        // 名前が近いことが多い。helper や補助ツールは名前がずれやすいので、
        // ここではディレクトリ名/親フォルダ名と一致する候補を優先する。
        // さらに、既知の主 exe 名は完全一致で強く優先する。
        let exact_name_score = if file_name_is_priority {
            2
        } else if !install_dir_name.is_empty()
            && (stem.contains(install_dir_name) || install_dir_name.contains(&stem))
        {
            1
        } else if !parent.is_empty() && (stem.contains(&parent) || parent.contains(&stem)) {
            1
        } else {
            0
        };

        InstallCandidateRank {
            kind_score,
            exact_name_score,
            stem_len: Reverse(stem.len()),
            path: Reverse(path_string),
        }
    }

    fn is_excluded_install_candidate(path: &Path) -> bool {
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_helper_executable)
        {
            return true;
        }
        path.ancestors()
            .filter_map(|ancestor| ancestor.file_name())
            .filter_map(|name| name.to_str())
            .map(|name| name.to_lowercase())
            .any(|name| {
                INSTALL_EXCLUDE_DIR_NAMES
                    .iter()
                    .any(|exclude| name == *exclude)
            })
    }

    async fn record_install_metadata(
        &self,
        work_id: StrId<domain::works::Work>,
        original_path: &Path,
    ) -> anyhow::Result<()> {
        let meta = std::fs::metadata(original_path)?;
        let timestamp = meta.modified().or_else(|_| meta.created())?;
        let installed_at =
            chrono::DateTime::<chrono::Utc>::from(timestamp).with_timezone(&chrono::Local);
        let original_path = original_path.to_string_lossy().to_string();
        self.manager
            .run(|repos| {
                let original_path = original_path.clone();
                let work_id = work_id.clone();
                Box::pin(async move {
                    repos
                        .work()
                        .update_install_by_work_id(work_id, installed_at, original_path)
                        .await
                })
            })
            .await
    }
}

fn extract_game_zip(source: &Path, destination: &Path) -> anyhow::Result<()> {
    use std::io::{BufReader, BufWriter, Write};
    let mut archive = zip::ZipArchive::new(BufReader::new(std::fs::File::open(source)?))?;
    let mut last_dir = PathBuf::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        // Legacy Japanese Windows archives often omit UTF-8 and use CP932.
        let name = match std::str::from_utf8(entry.name_raw()) {
            Ok(name) => std::borrow::Cow::Borrowed(name),
            Err(_) => {
                let (name, _, invalid) = encoding_rs::SHIFT_JIS.decode(entry.name_raw());
                anyhow::ensure!(!invalid, "ZIP内のファイル名を読み取れません");
                name
            }
        };
        let name = if name.contains('\\') {
            std::borrow::Cow::Owned(name.replace('\\', "/"))
        } else {
            name
        };
        let relative = Path::new(name.as_ref());
        anyhow::ensure!(
            !name.contains([':', '\0'])
                && relative.components().all(|part| matches!(
                    part,
                    std::path::Component::Normal(_) | std::path::Component::CurDir
                )),
            "ZIP内に不正なパスがあります: {name}"
        );
        let target = destination.join(relative);
        if name.ends_with('/') {
            std::fs::create_dir_all(&target)?;
            last_dir = target;
        } else {
            if let Some(parent) = target.parent().filter(|path| *path != last_dir) {
                std::fs::create_dir_all(parent)?;
                last_dir.clear();
                last_dir.push(parent);
            }
            let mut file = std::fs::File::create(target)?;
            if entry.size() > 8192 {
                let mut writer = BufWriter::with_capacity(128 * 1024, file);
                std::io::copy(&mut entry, &mut writer)?;
                writer.flush()?;
            } else {
                std::io::copy(&mut entry, &mut file)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "downloads_test.rs"]
mod archive_test;

#[cfg(test)]
#[path = "downloads_bench.rs"]
mod bench;

#[cfg(test)]
mod tests {
    use super::*;
    use domain::repository::mock::{TestRepositories, TestRepositoryManager};
    use domain::scan::{CandidateKind, MockFileSystem, WorkCandidate};
    use domain::service::save_path_resolver::SavePathResolver;
    use domain::service::work_linker::MockWorkLinker;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    #[derive(Clone)]
    struct TestResolver {
        root: PathBuf,
    }

    impl TestResolver {
        fn new(root: PathBuf) -> Self {
            Self { root }
        }
    }

    impl SavePathResolver for TestResolver {
        fn root_dir(&self) -> String {
            self.root.to_string_lossy().to_string()
        }
    }

    #[tokio::test]
    async fn handle_single_展開後にリンク登録される() {
        let temp = TempDir::new().unwrap();
        let resolver_impl = Arc::new(TestResolver::new(temp.path().to_path_buf()));
        let resolver: Arc<dyn SavePathResolver> = resolver_impl.clone();

        let repos = TestRepositories::default();
        {
            let mut work_repo = repos.work.lock().await;
            work_repo
                .expect_update_install_by_work_id()
                .returning(|_, _, original_path| {
                    assert!(original_path.ends_with("game.exe"));
                    Box::pin(async { Ok::<_, anyhow::Error>(()) })
                });
        }
        {
            let mut work_download_path = repos.work_download_path.lock().await;
            work_download_path
                .expect_add()
                .returning(|_, _| Box::pin(async { Ok::<_, anyhow::Error>(()) }));
        }
        let manager = Arc::new(TestRepositoryManager::new(repos));

        let mut fs = MockFileSystem::new();
        fs.expect_walk_dir().returning(|roots, _, _| {
            assert_eq!(roots.len(), 1);
            let candidate = WorkCandidate::new(roots[0].join("game.exe"), CandidateKind::Exe);
            Ok(Box::new(vec![candidate].into_iter()))
        });
        let fs = Arc::new(fs);
        let mut linker = MockWorkLinker::new();
        linker.expect_ensure_links().times(1).returning(|tasks| {
            assert_eq!(tasks.len(), 1);
            assert!(tasks[0].src.ends_with("game.exe"));
            Box::pin(async { Ok(()) })
        });
        let linker = Arc::new(linker);

        let uc = DownloadsUseCase::new(manager, resolver, fs, linker);

        let source_dir = TempDir::new().unwrap();
        let exe_path = source_dir.path().join("game.exe");
        std::fs::write(&exe_path, b"dummy").unwrap();

        let result_path = uc
            .handle_single(
                source_dir.path().to_string_lossy().as_ref(),
                StrId::new("42".to_string()),
            )
            .await
            .unwrap();
        assert!(result_path.starts_with(temp.path()));
        assert!(result_path.join("game.exe").exists());
    }

    #[tokio::test]
    async fn register_installed_work_候補選定テーブルテスト() {
        struct Case<'a> {
            name: &'a str,
            candidates: Vec<(&'a str, CandidateKind)>,
            expected_file_name: Option<&'a str>,
        }

        let cases = vec![
            Case {
                name: "単一 exe はそのまま採用する",
                candidates: vec![("game.exe", CandidateKind::Exe)],
                expected_file_name: Some("game.exe"),
            },
            Case {
                name: "helper より main exe を優先する",
                candidates: vec![
                    ("notification_helper.exe", CandidateKind::Exe),
                    ("Game.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("Game.exe"),
            },
            Case {
                name: "主 exe 名を完全一致で優先する",
                candidates: vec![
                    ("notification_helper.exe", CandidateKind::Exe),
                    ("Game.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("Game.exe"),
            },
            Case {
                name: "WOLF RPG Editor の設定ツールより GamePro.exe を優先する",
                candidates: vec![
                    ("作品名/Config.exe", CandidateKind::Exe),
                    ("作品名/GamePro.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("GamePro.exe"),
            },
            Case {
                name: "短い名前の別ツールがあっても GamePro.exe を優先する",
                candidates: vec![
                    ("作品名/Tool.exe", CandidateKind::Exe),
                    ("作品名/GamePro.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("GamePro.exe"),
            },
            Case {
                name: "設定ツールと名前が部分一致するゲーム本体は除外しない",
                candidates: vec![
                    ("CONFIG.EXE", CandidateKind::Exe),
                    ("ConfigQuest.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("ConfigQuest.exe"),
            },
            Case {
                name: "設定ツールとそのショートカットだけなら登録しない",
                candidates: vec![
                    ("Config.exe", CandidateKind::Exe),
                    ("config.lnk", CandidateKind::Shortcut),
                ],
                expected_file_name: None,
            },
            Case {
                name: "Start 系の候補群では Start.exe を採用する",
                candidates: vec![
                    ("Start.exe", CandidateKind::Exe),
                    ("StartData/Config.exe", CandidateKind::Exe),
                    ("StartData/StartMenu.exe", CandidateKind::Exe),
                    ("StartData/TraceLog.exe", CandidateKind::Exe),
                    ("StartData/GameData/SiglusEngine.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("Start.exe"),
            },
            Case {
                name: "UnityCrashHandler64.exe は helper として後回しにする",
                candidates: vec![
                    ("CYANBRAIN.exe", CandidateKind::Exe),
                    ("UnityCrashHandler64.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("CYANBRAIN.exe"),
            },
            Case {
                name: "エンジン設定.exe は helper として後回しにする",
                candidates: vec![
                    ("lol.exe", CandidateKind::Exe),
                    ("エンジン設定.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("lol.exe"),
            },
            Case {
                name: "startup.exe は主 exe として優先する",
                candidates: vec![
                    ("startup.exe", CandidateKind::Exe),
                    ("SupportTools.exe", CandidateKind::Exe),
                    ("ハロー・レディ！/hellolady_srp.exe", CandidateKind::Exe),
                    ("ハロー・レディ！/hellolady.exe", CandidateKind::Exe),
                    ("ハロー・レディ！/ハロー・レディ！.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("startup.exe"),
            },
            Case {
                name: "SETUP 配下の候補は除外する",
                candidates: vec![
                    ("Setup.exe", CandidateKind::Exe),
                    ("SETUP/もも☆プラ.eXe", CandidateKind::Exe),
                    ("Game.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("Game.exe"),
            },
            Case {
                name: "setup.exe は主候補として優先する",
                candidates: vec![
                    ("setup.exe", CandidateKind::Exe),
                    ("files/uninst.exe", CandidateKind::Exe),
                    ("files/zombie.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("setup.exe"),
            },
            Case {
                name: "SupportTools.exe は helper として後回しにする",
                candidates: vec![
                    ("realsister_.exe", CandidateKind::Exe),
                    ("SupportTools.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("realsister_.exe"),
            },
            Case {
                name: "診断やセットアップ補助ツールは本体にしない",
                candidates: vec![
                    ("FileCheck.exe", CandidateKind::Exe),
                    ("DXSETUP.exe", CandidateKind::Exe),
                    ("vc_redist.x86.exe", CandidateKind::Exe),
                    ("Game.exe", CandidateKind::Exe),
                ],
                expected_file_name: Some("Game.exe"),
            },
            Case {
                name: "補助ツールだけなら起動先を登録しない",
                candidates: vec![
                    ("FileCheck.exe", CandidateKind::Exe),
                    ("DXSETUP.exe", CandidateKind::Exe),
                ],
                expected_file_name: None,
            },
        ];

        for case in cases {
            let case_name = case.name;
            let candidates = case.candidates.clone();
            let expected_file_name = case.expected_file_name;
            let temp = TempDir::new().unwrap();
            let resolver_impl = Arc::new(TestResolver::new(temp.path().to_path_buf()));
            let resolver: Arc<dyn SavePathResolver> = resolver_impl.clone();
            let repos = TestRepositories::default();

            if let Some(expected_file_name) = expected_file_name {
                let mut work_repo = repos.work.lock().await;
                work_repo.expect_update_install_by_work_id().returning(
                    move |_, _, original_path| {
                        let actual = Path::new(&original_path)
                            .file_name()
                            .and_then(|v| v.to_str())
                            .unwrap_or_default();
                        assert_eq!(actual, expected_file_name, "case: {}", case_name);
                        Box::pin(async { Ok::<_, anyhow::Error>(()) })
                    },
                );
            }
            let manager = Arc::new(TestRepositoryManager::new(repos));

            let mut fs = MockFileSystem::new();
            fs.expect_walk_dir().returning(move |roots, _, _| {
                assert_eq!(roots.len(), 1, "case: {}", case_name);
                let items = candidates
                    .iter()
                    .map(|(rel, kind)| WorkCandidate::new(roots[0].join(rel), kind.clone()))
                    .collect::<Vec<_>>();
                Ok(Box::new(items.into_iter()))
            });
            let fs = Arc::new(fs);

            let mut linker = MockWorkLinker::new();
            if let Some(expected_file_name) = expected_file_name {
                linker
                    .expect_ensure_links()
                    .times(1)
                    .returning(move |tasks| {
                        assert_eq!(tasks.len(), 1, "case: {}", case_name);
                        let actual = tasks[0]
                            .src
                            .file_name()
                            .and_then(|v| v.to_str())
                            .unwrap_or_default();
                        assert_eq!(actual, expected_file_name, "case: {}", case_name);
                        Box::pin(async { Ok(()) })
                    });
            }
            let linker = Arc::new(linker);

            let uc = DownloadsUseCase::new(manager, resolver, fs, linker);
            let install_dir = temp.path().join("installed");
            std::fs::create_dir_all(&install_dir).unwrap();

            for (relative, _) in &case.candidates {
                let path = install_dir.join(relative);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, b"test").unwrap();
            }
            let result = uc
                .register_installed_work(StrId::new("10".to_string()), &install_dir)
                .await;
            assert_eq!(
                result.is_ok(),
                expected_file_name.is_some(),
                "case: {}",
                case_name
            );
        }
    }
}
