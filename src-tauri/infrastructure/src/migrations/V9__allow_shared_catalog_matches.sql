-- 別の保存先が同じ作品情報へ仮に紐付いても、作品同士は統合しない。
-- ユーザーが片方の紐付けを修正しても、もう片方の登録は保持する。
CREATE TABLE work_erogamescape_map_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    work_id TEXT NOT NULL UNIQUE,
    erogamescape_id INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY(work_id) REFERENCES works(id) ON DELETE CASCADE
);
INSERT INTO work_erogamescape_map_new
    (id, work_id, erogamescape_id, created_at, updated_at)
SELECT id, work_id, erogamescape_id, created_at, updated_at FROM work_erogamescape_map;
DROP TABLE work_erogamescape_map;
ALTER TABLE work_erogamescape_map_new RENAME TO work_erogamescape_map;
CREATE INDEX idx_work_egs_map_work_id ON work_erogamescape_map(work_id);
CREATE INDEX idx_work_egs_map_egs_id ON work_erogamescape_map(erogamescape_id);
