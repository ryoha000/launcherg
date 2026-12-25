use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

use domain::pubsub::{EnrichResultPayload, ScanJudgeProgressPayload};

// WebViewへ全件のパスや判定結果を一斉に送ると、完了通知まで欠落し得る。
// 画面が使う累計だけを間引き、各工程の終了時には必ず最終値を送る。
#[derive(Default)]
struct Interval(Option<Instant>);

impl Interval {
    fn due(&mut self, now: Instant) -> bool {
        if self
            .0
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(40))
        {
            return false;
        }
        self.0 = Some(now);
        true
    }
}

#[derive(Default)]
pub(super) struct ScanProgress {
    discovery_interval: Interval,
    judge_interval: Interval,
    discovered: i32,
    judged: i32,
    roots: HashSet<String>,
}

impl ScanProgress {
    pub(super) fn discovery_due(&mut self, now: Instant) -> bool {
        self.discovery_interval.due(now)
    }

    pub(super) fn finish_discovery(&mut self, total: i32) {
        self.discovered = total;
    }

    pub(super) fn judge(
        &mut self,
        payload: EnrichResultPayload,
        now: Instant,
    ) -> Option<ScanJudgeProgressPayload> {
        match payload.status.as_str() {
            "resolved" => {
                let path = payload.installation_root.unwrap_or(payload.path);
                self.roots.insert(path.replace('/', "\\").to_lowercase());
            }
            "candidate" | "recognized" => {}
            // 保存時の再通知は判定件数に加算しない。
            _ => return None,
        }
        self.judged += 1;
        self.judge_interval.due(now).then(|| self.snapshot())
    }

    pub(super) fn finish(&mut self) -> ScanJudgeProgressPayload {
        // 重複排除の開始時には、メタデータの読取エラーを含め全候補の処理が完了している。
        self.judged = self.judged.max(self.discovered);
        let result = self.snapshot();
        *self = Self::default();
        result
    }

    fn snapshot(&self) -> ScanJudgeProgressPayload {
        ScanJudgeProgressPayload::new(self.judged, self.roots.len() as i32)
    }
}

#[derive(Default)]
pub(super) struct ImageProgress {
    interval: Interval,
    processed: i32,
}

impl ImageProgress {
    pub(super) fn complete_item(&mut self, now: Instant) -> Option<i32> {
        self.processed += 1;
        self.interval.due(now).then_some(self.processed)
    }

    pub(super) fn finish(&mut self) -> i32 {
        std::mem::take(self).processed
    }
}
