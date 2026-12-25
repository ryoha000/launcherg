use std::sync::Arc;

use derive_new::new;
use domain::repository::{manager::RepositoryManager, RepositoriesExt};
use domain::scan::CandidateKind;
use domain::service::work_linker::{WorkLinkTask, WorkLinker};
use domain::work_link_pending_exe::WorkLinkPendingExeRepository;
use std::marker::PhantomData;

#[derive(new)]
pub struct WorkLinkPendingExeUseCase<M, R, WL>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    WL: WorkLinker + Send + Sync + 'static,
{
    manager: Arc<M>,
    linker: Arc<WL>,
    #[new(default)]
    _marker: PhantomData<R>,
}

impl<M, R, WL> WorkLinkPendingExeUseCase<M, R, WL>
where
    M: RepositoryManager<R>,
    R: RepositoriesExt + Send + Sync + 'static,
    WL: WorkLinker + Send + Sync + 'static,
{
    /// work_link_pending_exe テーブルからレコードを取得し、.lnk を作成して登録後、テーブルから削除
    pub async fn process_pending_exe_links(&self) -> anyhow::Result<()> {
        // 普段は読み取りだけで終了し、Windows がファイルを作る間も書き込みロックを取らない。
        let pending = self
            .manager
            .run(|repos| Box::pin(async move { repos.work_link_pending_exe().list_all().await }))
            .await?;
        if pending.is_empty() {
            return Ok(());
        }
        let tasks = pending
            .into_iter()
            .map(|row| WorkLinkTask {
                work_id: row.work_id,
                kind: CandidateKind::Exe,
                src: std::path::PathBuf::from(row.exe_path),
            })
            .collect();
        let links = self.linker.create_links(tasks).await?;
        self.manager
            .run_in_transaction(move |repos| {
                Box::pin(async move { repos.work_link_pending_exe().complete_links(links).await })
            })
            .await
    }
}
