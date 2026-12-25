use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

use super::progress::{ImageProgress, ScanProgress};

use anyhow::Result;
use derive_new::new;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use domain::pubsub::{PubSubEvent, PubSubService};

#[derive(new, Clone)]
pub struct PubSub {
    handle: Arc<AppHandle>,
    #[new(default)]
    scan: Arc<Mutex<ScanProgress>>,
    #[new(default)]
    images: Arc<Mutex<ImageProgress>>,
}

pub trait PubSubExt {
    type PubSubService: PubSubService;
    fn pubsub(&self) -> &Self::PubSubService;
}

impl PubSubExt for PubSub {
    type PubSubService = PubSub;
    fn pubsub(&self) -> &Self::PubSubService {
        self
    }
}

impl PubSub {
    fn emit<T: Serialize + Clone>(&self, event: &str, payload: T) -> Result<()> {
        self.handle
            .emit(event, payload)
            .map_err(|e| anyhow::anyhow!("Failed to emit event {}: {}", event, e.to_string()))?;
        Ok(())
    }
}

impl PubSubService for PubSub {
    fn notify(&self, event: PubSubEvent) -> Result<()> {
        match event {
            PubSubEvent::Progress(payload) => self.emit("progress", payload),
            PubSubEvent::ProgressLive(payload) => self.emit("progresslive", payload),
            PubSubEvent::ScanCandidateDiscovered(payload) => {
                if self.scan.lock().unwrap().discovery_due(Instant::now()) {
                    self.emit("scanCandidateDiscovered", payload)?;
                }
                Ok(())
            }
            PubSubEvent::ScanExploreFinished(payload) => {
                self.scan
                    .lock()
                    .unwrap()
                    .finish_discovery(payload.total_candidates);
                self.emit("scanExploreFinished", payload)
            }
            PubSubEvent::ScanProgress(payload) => self.emit("scanProgress", payload),
            PubSubEvent::ScanLog(payload) => self.emit("scanLog", payload),
            PubSubEvent::ScanSummary(payload) => self.emit("scanSummary", payload),
            PubSubEvent::ScanPhaseTiming(payload) => self.emit("scanPhaseTiming", payload),
            PubSubEvent::ScanEnrichResult(payload) => {
                let progress = self.scan.lock().unwrap().judge(payload, Instant::now());
                if let Some(progress) = progress {
                    self.emit("scanJudgeProgress", progress)?;
                }
                Ok(())
            }
            PubSubEvent::ScanJudgeProgress(payload) => self.emit("scanJudgeProgress", payload),
            PubSubEvent::ScanDedup(payload) => {
                let progress = self.scan.lock().unwrap().finish();
                self.emit("scanJudgeProgress", progress)?;
                self.emit("scanDedup", payload)
            }
            PubSubEvent::ExtensionConnectionStatus(payload) => {
                self.emit("extension-connection-status", payload)
            }
            PubSubEvent::ImageQueueWorkerStarted(payload) => {
                *self.images.lock().unwrap() = ImageProgress::default();
                self.emit("imageQueueWorkerStarted", payload)
            }
            PubSubEvent::ImageQueueWorkerFinished(mut payload) => {
                payload.processed_count = self.images.lock().unwrap().finish();
                self.emit("imageQueueWorkerFinished", payload)
            }
            PubSubEvent::ImageQueueProgress(count) => self.emit("imageQueueProgress", count),
            PubSubEvent::ImageQueueItemStarted(_) => Ok(()),
            PubSubEvent::ImageQueueItemSucceeded(_) | PubSubEvent::ImageQueueItemFailed(_) => {
                let count = self.images.lock().unwrap().complete_item(Instant::now());
                if let Some(count) = count {
                    self.emit("imageQueueProgress", count)?;
                }
                Ok(())
            }
            PubSubEvent::AppSignal(payload) => self.emit("appSignal", payload),
            PubSubEvent::AppSignalShowMessage(payload) => {
                self.emit("appSignal:showMessage", payload)
            }
            PubSubEvent::AppSignalShowErrorMessage(payload) => {
                self.emit("appSignal:showErrorMessage", payload)
            }
            PubSubEvent::AppSignalRefetchWork(payload) => {
                self.emit("appSignal:refetchWork", payload)
            }
            PubSubEvent::AppSignalRefetchWorks(payload) => {
                self.emit("appSignal:refetchWorks", payload)
            }
        }
    }
}
