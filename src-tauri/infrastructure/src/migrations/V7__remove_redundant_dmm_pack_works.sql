-- 子作品が登録済みの DMM セット本体だけを整理する。
-- プレイ履歴・お気に入り・保存先・外部連携などがある作品は維持する。
CREATE TEMP TABLE redundant_dmm_pack_works AS
SELECT w.id
FROM works w
JOIN dmm_works d ON d.work_id = w.id
WHERE EXISTS (
    SELECT 1 FROM work_parent_packs p
    JOIN works child ON child.id = p.work_id
    WHERE p.parent_pack_store_id = d.store_id
      AND p.parent_pack_category = d.category
      AND p.parent_pack_subcategory = d.subcategory
      AND child.id <> w.id
)
  AND w.updated_at = w.created_at
  AND NOT EXISTS (SELECT 1 FROM dmm_works other WHERE other.work_id = w.id AND other.id <> d.id)
  AND NOT EXISTS (SELECT 1 FROM dlsite_works x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_erogamescape_map x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_parent_packs x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_download_paths x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_lnks x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_link_pending_exe x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_installs x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_plays x WHERE x.work_id = w.id)
  AND NOT EXISTS (SELECT 1 FROM work_likes x WHERE x.work_id = w.id);

-- マイグレーション接続の foreign_keys 設定に依存せず関連行を整理する。
DELETE FROM work_thumbnails WHERE work_id IN (SELECT id FROM redundant_dmm_pack_works);
DELETE FROM dmm_works WHERE work_id IN (SELECT id FROM redundant_dmm_pack_works);
DELETE FROM works WHERE id IN (SELECT id FROM redundant_dmm_pack_works);
DROP TABLE redundant_dmm_pack_works;
