-- 未完了の先頭50件と完了履歴の両方を、並べ替えずに取得する。
CREATE INDEX idx_save_image_queue_status_order ON save_image_queue(finished_at, created_at);

-- 同一保存先への重複登録は未処理の行だけを照合する。
CREATE INDEX idx_save_image_queue_pending_dst ON save_image_queue(dst_path) WHERE finished_at IS NULL;

DROP INDEX IF EXISTS idx_save_image_queue_unfinished;
DROP INDEX IF EXISTS idx_save_image_queue_created_at;
