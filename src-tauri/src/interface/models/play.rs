use domain::play::PlayRecord;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRecordVm {
    work_id: String,
    session: String,
    day: String,
    first: Option<String>,
    last: Option<String>,
    seconds: i64,
    active: bool,
    started: bool,
    legacy: bool,
}

impl From<PlayRecord> for PlayRecordVm {
    fn from(r: PlayRecord) -> Self {
        Self {
            work_id: r.work_id,
            session: r.session,
            day: r.day,
            first: r.first,
            last: r.last,
            seconds: r.seconds,
            active: r.active,
            started: r.started,
            legacy: r.legacy,
        }
    }
}
