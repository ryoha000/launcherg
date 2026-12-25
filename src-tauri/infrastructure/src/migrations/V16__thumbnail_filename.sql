-- 保存先が変更されても、成功した URL 由来の表紙だけをファイル名で探せるようにする。
-- 末尾 12 文字だけを索引化する。短い ID は区切り文字以外を rtrim し、残ったディレクトリを除く。
-- 同じ末尾の作品は検索時にパスと ID 全体で区別する。
-- src_type=1 は URL、preprocess=2 は幅 400 の表紙。最新の ID を返すため行 ID の順を使う。
CREATE INDEX idx_save_image_queue_thumbnail_filename
    ON save_image_queue(
        substr(
            substr(dst_path, -12),
            length(rtrim(substr(dst_path, -12), replace(replace(substr(dst_path, -12), '\', ''), '/', ''))) + 1
        )
    )
    WHERE finished_at IS NOT NULL AND last_error IS NULL AND src_type = 1 AND preprocess = 2;
