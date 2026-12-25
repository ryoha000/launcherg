use std::path::PathBuf;

use crate::{scan::CandidateKind, works::Work, StrId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkLinkTask {
    pub work_id: StrId<Work>,
    pub kind: CandidateKind,
    pub src: PathBuf,
}

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait WorkLinker {
    /// リンクファイルを作成し、同一トランザクションでの保存に使う登録内容を返す。
    async fn create_links(
        &self,
        tasks: Vec<WorkLinkTask>,
    ) -> anyhow::Result<Vec<crate::repository::work_lnk::NewWorkLnk>>;
    async fn ensure_links(&self, tasks: Vec<WorkLinkTask>) -> anyhow::Result<()>;
}
