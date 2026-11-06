-- カタログ未確定でも、同じ保存先の再スキャンで重複登録しないための識別子。
CREATE TABLE work_local_sources (
    source_path TEXT PRIMARY KEY,
    work_id TEXT NOT NULL REFERENCES works(id) ON DELETE CASCADE
);
CREATE INDEX idx_work_local_sources_work_id ON work_local_sources(work_id);
