use super::{ensure_started, installed, paired, ClientOptions, PIPE};
use anyhow::Result;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use tokio::time::{sleep, Instant};
use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        Pipes::GetNamedPipeServerProcessId,
        Threading::{
            GetExitCodeProcess, OpenProcess, WaitForSingleObject,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        },
    },
};

pub(super) fn missing(error: &anyhow::Error) -> bool {
    // ERROR_FILE_NOT_FOUND only. Busy pipes and timeouts don't imply a dead agent.
    error
        .downcast_ref::<std::io::Error>()
        .and_then(|e| e.raw_os_error())
        == Some(2)
}

struct Agent {
    pid: u32,
    process: OwnedHandle,
}

impl Agent {
    fn connect() -> Result<Option<Self>> {
        // Follow the actual pipe owner, including an agent started at Windows login.
        let pipe = match ClientOptions::new().security_qos_flags(0x10000).open(PIPE) {
            Ok(pipe) => pipe,
            Err(e) if e.raw_os_error() == Some(2) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let mut pid = 0;
        // Both handles stay alive through their Win32 calls. OpenProcess returns
        // a new handle whose ownership is transferred to OwnedHandle exactly once.
        let process = unsafe {
            GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle() as isize), &mut pid)?;
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )?;
            OwnedHandle::from_raw_handle(handle.0 as _)
        };
        Ok(Some(Self { pid, process }))
    }

    fn exit_code(&self) -> Result<Option<u32>> {
        let handle = HANDLE(self.process.as_raw_handle() as isize);
        unsafe {
            match WaitForSingleObject(handle, 0) {
                WAIT_TIMEOUT => Ok(None),
                WAIT_OBJECT_0 => {
                    let mut code = 0;
                    GetExitCodeProcess(handle, &mut code)?;
                    Ok(Some(code))
                }
                _ => Err(std::io::Error::last_os_error().into()),
            }
        }
    }
}

#[derive(Default)]
struct Retry {
    delay: u64,
}

impl Retry {
    fn next(&mut self) -> Duration {
        self.delay = (self.delay * 2).clamp(5, 60);
        Duration::from_secs(self.delay)
    }

    fn observed(&mut self, uptime: Duration) {
        // A successful handshake followed by an immediate crash is still a loop.
        if uptime >= Duration::from_secs(60) {
            self.delay = 0;
        }
    }
}

pub async fn watch_agent() {
    let mut retry = Retry::default();
    loop {
        if !paired() || !installed() {
            retry = Retry::default();
            sleep(Duration::from_secs(5)).await;
            continue;
        }
        match Agent::connect() {
            Ok(Some(agent)) => {
                let since = Instant::now();
                log::info!("tablet: watching agent pid={}", agent.pid);
                loop {
                    match agent.exit_code() {
                        Ok(None) => sleep(Duration::from_secs(2)).await,
                        Ok(Some(code)) => {
                            log::warn!(
                                "tablet: agent exited pid={} code=0x{code:08X} observed={}s",
                                agent.pid,
                                since.elapsed().as_secs()
                            );
                            break;
                        }
                        Err(e) => {
                            log::warn!("tablet: monitoring failed pid={} {e:#}", agent.pid);
                            sleep(retry.next()).await;
                            break;
                        }
                    }
                }
                retry.observed(since.elapsed());
            }
            Ok(None) => {
                // Give an in-progress upgrade a chance to replace and restart the agent.
                let delay = retry.next();
                log::warn!(
                    "tablet: agent pipe missing, checking again in {}s",
                    delay.as_secs()
                );
                sleep(delay).await;
                if paired() && installed() {
                    if let Err(e) = ensure_started(true).await {
                        log::warn!("tablet: automatic restart failed: {e:#}");
                    }
                }
            }
            Err(e) => {
                log::warn!("tablet: cannot monitor agent: {e:#}");
                sleep(retry.next()).await;
            }
        }
    }
}

#[cfg(test)]
mod tests;
