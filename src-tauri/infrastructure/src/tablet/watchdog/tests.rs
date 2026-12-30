use super::*;

#[test]
fn retry_連続停止しても上限間隔で再試行を続け安定稼働でリセットする() {
    let mut retry = Retry::default();
    for (uptime, expected) in [
        (0, 5),
        (1, 10),
        (0, 20),
        (59, 40),
        (0, 60),
        (1, 60),
        (60, 5),
        (70, 5),
    ] {
        retry.observed(Duration::from_secs(uptime));
        assert_eq!(retry.next().as_secs(), expected);
    }
}

#[test]
fn missing_パイプの混雑や権限エラーでは起動しない() {
    for (code, expected) in [(2, true), (5, false), (231, false), (109, false)] {
        let error = anyhow::Error::from(std::io::Error::from_raw_os_error(code)).context("pipe");
        assert_eq!(missing(&error), expected);
    }
    assert!(!missing(&anyhow::anyhow!("timeout")));
}
