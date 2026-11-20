CREATE VIEW work_registration_candidates AS
SELECT w.id AS work_id, w.title, m.erogamescape_id,
    EXISTS (SELECT 1 FROM dmm_works WHERE work_id = w.id)
      OR EXISTS (SELECT 1 FROM dlsite_works WHERE work_id = w.id) AS has_store,
    EXISTS (SELECT 1 FROM work_local_sources WHERE work_id = w.id)
      OR i.work_id IS NOT NULL
      OR EXISTS (SELECT 1 FROM work_lnks WHERE work_id = w.id)
      OR EXISTS (SELECT 1 FROM work_link_pending_exe WHERE work_id = w.id) AS has_local,
    (SELECT min(source_path) FROM work_local_sources WHERE work_id = w.id) AS local_source,
    i.original_path AS install_path
FROM work_erogamescape_map m
JOIN works w ON w.id = m.work_id
LEFT JOIN work_installs i ON i.work_id = w.id;

-- ローカル名の照合を行う修復処理が完了した時点で削除する。
CREATE TABLE pending_work_registration_repairs (
    erogamescape_id INTEGER PRIMARY KEY
);
INSERT INTO pending_work_registration_repairs
SELECT erogamescape_id
FROM work_registration_candidates
GROUP BY erogamescape_id
HAVING count(*) = 2
    AND sum(has_store AND NOT has_local) = 1
    AND sum(has_local AND NOT has_store) = 1;
