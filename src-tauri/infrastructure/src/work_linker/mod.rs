use std::collections::HashSet;
use std::marker::PhantomData;
use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use domain::repository::manager::RepositoryManager;
use domain::repository::work_lnk::NewWorkLnk;
use domain::repository::{work_lnk::WorkLnkRepository as _, RepositoriesExt};
use domain::scan::CandidateKind;
use domain::service::save_path_resolver::SavePathResolver;
use domain::service::work_linker::{WorkLinkTask, WorkLinker};
use domain::windows::shell_link::CreateShortcutRequest;
use domain::windows::WindowsExt;

pub struct WorkLinkerImpl<M, R, W>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt,
{
    manager: Arc<M>,
    resolver: Arc<dyn SavePathResolver>,
    windows: Arc<W>,
    _marker: PhantomData<R>,
}

impl<M, R, W> WorkLinkerImpl<M, R, W>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt,
{
    pub fn new(manager: Arc<M>, resolver: Arc<dyn SavePathResolver>, windows: Arc<W>) -> Self {
        Self {
            manager,
            resolver,
            windows,
            _marker: PhantomData,
        }
    }
}

fn create_link_files(
    tasks: Vec<WorkLinkTask>,
    resolver: &dyn SavePathResolver,
    shell: &impl domain::windows::shell_link::ShellLink,
) -> Result<Vec<NewWorkLnk>> {
    let mut seen = HashSet::new();
    let mut directories = HashSet::new();
    let mut shortcuts = Vec::new();
    let mut executables = Vec::new();
    let mut requests = Vec::new();
    for task in tasks {
        if !matches!(task.kind, CandidateKind::Exe | CandidateKind::Shortcut)
            || !seen.insert(task.work_id.value.clone())
        {
            continue;
        }
        let path = resolver.lnk_new_path(&task.work_id.value);
        if let Some(parent) = Path::new(&path).parent() {
            if directories.insert(parent.to_owned()) {
                std::fs::create_dir_all(parent)?;
            }
        }
        let link = NewWorkLnk {
            work_id: task.work_id,
            lnk_path: path,
        };
        match task.kind {
            CandidateKind::Shortcut => {
                if std::fs::copy(&task.src, &link.lnk_path).is_ok() {
                    shortcuts.push(link);
                }
            }
            CandidateKind::Exe => {
                requests.push(CreateShortcutRequest {
                    target_path: task.src.display().to_string(),
                    dest_lnk_path: link.lnk_path.clone(),
                    working_dir: task.src.parent().map(|p| p.display().to_string()),
                    arguments: None,
                    icon_path: None,
                });
                executables.push(link);
            }
            _ => {}
        }
    }
    if !requests.is_empty() {
        shell.create_bulk(requests)?;
        shortcuts.extend(executables);
    }
    Ok(shortcuts)
}

impl<M, R, W> WorkLinker for WorkLinkerImpl<M, R, W>
where
    M: RepositoryManager<R> + Send + Sync + 'static,
    R: RepositoriesExt + Send + Sync + 'static,
    W: WindowsExt + Send + Sync + 'static,
{
    async fn create_links(&self, tasks: Vec<WorkLinkTask>) -> Result<Vec<NewWorkLnk>> {
        if tasks.is_empty() {
            return Ok(Vec::new());
        }
        let windows = self.windows.clone();
        let resolver = self.resolver.clone();
        tokio::task::spawn_blocking(move || {
            create_link_files(tasks, resolver.as_ref(), windows.shell_link())
        })
        .await?
    }

    async fn ensure_links(&self, tasks: Vec<WorkLinkTask>) -> Result<()> {
        let links = self.create_links(tasks).await?;
        if links.is_empty() {
            return Ok(());
        }
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move {
                    let mut repo = repos.work_lnk();
                    for link in links {
                        repo.insert(&link).await?;
                    }
                    Ok(())
                })
            })
            .await
    }
}

#[cfg(test)]
mod pending_test;

#[cfg(test)]
mod tests {
    use super::*;
    use domain::repository::mock::{TestRepositories, TestRepositoryManager};
    use domain::service::save_path_resolver::SavePathResolver;
    use domain::windows::{process::MockProcessWindows, shell_link::MockShellLink, WindowsExt};
    use tempfile::TempDir;

    #[derive(Clone)]
    struct TestResolver {
        root: String,
    }

    impl TestResolver {
        fn new(root: String) -> Self {
            Self { root }
        }
    }

    impl SavePathResolver for TestResolver {
        fn root_dir(&self) -> String {
            self.root.clone()
        }
    }

    struct TestWindows {
        process: MockProcessWindows,
        shell_link: MockShellLink,
    }

    impl TestWindows {
        fn new(shell_link: MockShellLink) -> Self {
            Self {
                process: MockProcessWindows::new(),
                shell_link,
            }
        }
    }

    impl WindowsExt for TestWindows {
        type ProcessWindows = MockProcessWindows;
        type ShellLink = MockShellLink;

        fn process(&self) -> &Self::ProcessWindows {
            &self.process
        }
        fn shell_link(&self) -> &Self::ShellLink {
            &self.shell_link
        }
    }

    #[tokio::test]
    async fn ensure_links_creates_shortcut_for_exe() {
        let tmp = TempDir::new().unwrap();
        let exe_path = tmp.path().join("game.exe");
        std::fs::write(&exe_path, b"dummy").unwrap();

        let repos = TestRepositories::default();
        {
            let mut work_lnk = repos.work_lnk.lock().await;
            work_lnk
                .expect_insert()
                .returning(|_| Box::pin(async { Ok::<_, anyhow::Error>(domain::Id::new(1)) }));
        }
        let manager = Arc::new(TestRepositoryManager::new(repos.clone()));

        let resolver = Arc::new(TestResolver::new(tmp.path().to_string_lossy().to_string()));
        let expected_working_dir = tmp.path().display().to_string();

        let mut shell = MockShellLink::new();
        shell
            .expect_create_bulk()
            .withf(move |reqs| {
                reqs.len() == 1
                    && reqs[0].target_path.ends_with("game.exe")
                    && reqs[0].working_dir.as_deref() == Some(expected_working_dir.as_str())
            })
            .returning(|_| Ok(()));
        let windows = Arc::new(TestWindows::new(shell));

        let linker: WorkLinkerImpl<_, _, _> = WorkLinkerImpl::new(manager, resolver, windows);
        let task = WorkLinkTask {
            work_id: domain::StrId::new("10".to_string()),
            kind: CandidateKind::Exe,
            src: exe_path.clone(),
        };

        let res = linker.ensure_links(vec![task]).await;
        assert!(res.is_ok());
    }
}
