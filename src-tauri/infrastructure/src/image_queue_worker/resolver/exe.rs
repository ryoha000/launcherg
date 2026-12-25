use crate::image_queue_worker::sidecar::{ExtractIconRunner, ExtractIconRunnerImpl};
use crate::image_queue_worker::types::{LocalSource, SourceDecision};
use domain::service::save_path_resolver::SavePathResolver;

pub fn resolve(resolver: &dyn SavePathResolver, exe_path: &str) -> anyhow::Result<SourceDecision> {
    let runner = ExtractIconRunnerImpl::new();
    let local = LocalSource::temporary(resolver.tmp_unique_path_with_ext("png"));
    match runner.extract_icon(48, exe_path, local.path()) {
        Ok(true) => Ok(SourceDecision::Use(local)),
        Ok(false) => {
            let reason = if !std::path::Path::new(exe_path).exists() {
                "exe not found".to_string()
            } else {
                "extract-icon sidecar failed or not available".to_string()
            };
            Ok(SourceDecision::FallbackDefaultAndSkip { reason })
        }
        Err(e) => Ok(SourceDecision::FallbackDefaultAndSkip {
            reason: format!("extract-icon error: {}", e),
        }),
    }
}
