use crate::{
    save_image_queue::{ImagePreprocess, ImageSaveQueueRow, ImageSrcType},
    Id,
};

#[trait_variant::make(Send)]
#[mockall::automock]
pub trait ImageSaveQueueRepository {
    /// (取得元URL, 保存先) のうち、同一の未処理ジョブがないものを一括登録する。
    async fn ensure_catalog_thumbnails(
        &mut self,
        images: Vec<(String, String)>,
    ) -> anyhow::Result<()>;
    /// 登録時に発生したジョブを入力順のまままとめて保存する。
    async fn enqueue_batch(
        &mut self,
        jobs: Vec<crate::save_image_queue::NewImageSave>,
    ) -> anyhow::Result<()>;
    async fn enqueue(
        &mut self,
        src: &str,
        src_type: ImageSrcType,
        dst_path: &str,
        preprocess: ImagePreprocess,
    ) -> anyhow::Result<Id<ImageSaveQueueRow>>;
    async fn latest_thumbnail_url(&mut self, work_id: &str) -> anyhow::Result<Option<String>>;
    async fn list(
        &mut self,
        unfinished: bool,
        limit: i64,
    ) -> anyhow::Result<Vec<ImageSaveQueueRow>>;
    async fn count(&mut self, unfinished: bool) -> anyhow::Result<i64>;
    /// 完了順のバッチに含まれる項目だけを履歴に移す。エラーなしは成功。
    async fn mark_results(
        &mut self,
        rows: &[(ImageSaveQueueRow, Option<String>)],
    ) -> anyhow::Result<()>;
    async fn mark_finished(&mut self, id: Id<ImageSaveQueueRow>) -> anyhow::Result<()>;
    async fn mark_failed(&mut self, id: Id<ImageSaveQueueRow>, error: &str) -> anyhow::Result<()>;
}
