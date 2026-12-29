use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum TabletAction {
    Status { work: Option<String> },
    Start,
    OpenSettings,
    Pair,
    CancelPair,
    Revoke,
    Refresh,
    Order { id: String, action: TabletOrder },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TabletOrder {
    Download,
    Pause,
    Resume,
    Cancel,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchWorkVm {
    pub pid: Option<u32>,
    pub hold: Option<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tablet_action_連携サービスのコマンドと引数を制限する() {
        let cases = [
            (r#"{"op":"status","work":"work-id"}"#, true),
            (r#"{"op":"order","id":"id","action":"resume"}"#, true),
            (r#"{"op":"shutdown"}"#, false),
            (r#"{"op":"before","link":1}"#, false),
            (r#"{"op":"order","id":"id","action":"install"}"#, false),
            (
                r#"{"op":"order","id":"id","action":"download","path":"x"}"#,
                false,
            ),
        ];
        for (raw, expected) in cases {
            let result = serde_json::from_str::<TabletAction>(raw);
            assert_eq!(result.is_ok(), expected, "{raw}");
        }
    }
}
