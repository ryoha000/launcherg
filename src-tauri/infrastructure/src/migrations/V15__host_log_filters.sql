-- 時刻・IDの降順で直近のログを取り、大きなメッセージ本体を開く前に条件を判定する。
-- 総件数の集計でもこの索引だけを読めるようにする。
CREATE INDEX idx_native_host_logs_time_filter
  ON native_messaging_host_logs(created_at, id, level, type);
DROP INDEX IF EXISTS idx_native_host_logs_created_at;
