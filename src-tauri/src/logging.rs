use tauri_plugin_log::{Builder, RotationStrategy, Target, TargetKind};

const WATCHDOG_LOG: &str = "tablet-watchdog";
const ROTATE_BYTES: u128 = 256 * 1024;
const KEEP_FILES: usize = 5;

pub fn record_lifecycle(event: &str) {
    log::info!(target: WATCHDOG_LOG, "tablet: Launcherg {event} launcher_pid={}", std::process::id());
}

pub fn file_logs(file: impl Fn(Option<String>) -> TargetKind) -> Builder {
    // Keep the low-volume monitor history independent of SQL and other app logs.
    Builder::new()
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_FILES))
        .max_file_size(ROTATE_BYTES)
        .targets([
            Target::new(file(None)),
            Target::new(file(Some(WATCHDOG_LOG.into()))).filter(|metadata| {
                matches!(
                    metadata.target(),
                    WATCHDOG_LOG | "infrastructure::tablet" | "infrastructure::tablet::watchdog"
                )
            }),
        ])
}

#[cfg(test)]
mod tests;
