-- UNIQUE(work_id) が生成する同じ列・照合順の索引を残し、二重の書き込みを解消する。
DROP INDEX IF EXISTS idx_work_egs_map_work_id;
DROP INDEX IF EXISTS idx_work_thumbnails_work_id;
DROP INDEX IF EXISTS idx_work_installs_work_id;
DROP INDEX IF EXISTS idx_work_plays_work_id;
DROP INDEX IF EXISTS idx_work_likes_work_id;
DROP INDEX IF EXISTS idx_work_parent_packs_work_id;
