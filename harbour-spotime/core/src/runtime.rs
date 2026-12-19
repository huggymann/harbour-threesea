// SPDX-License-Identifier: GPL-3.0-only
//! The core thread: a single-threaded tokio runtime owning the [`App`]. The bridge talks to it
//! only via a channel of JSON strings and a callback, as Threesea's core does (ADR 0001).

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use serde_json::json;
use tokio::sync::mpsc;
use zeroize::Zeroizing;

use crate::app::{App, StartConfig};

/// A request for the core thread: JSON plus binary attachments (the offline store's reads,
/// Phase 4; none yet).
pub struct CoreRequest {
    json: Zeroizing<String>,
    #[allow(dead_code)]
    attachments: Vec<Zeroizing<Vec<u8>>>,
}

/// Receives every JSON message (replies and events) from the core thread.
pub type Emit = Box<dyn Fn(String) + Send>;

/// How long [`CoreHandle::quit`] lets the core finish what it is doing and what is queued.
const QUIT_GRACE: Duration = Duration::from_secs(2);
/// After the queue has ended, how long the end of the loop waits for what a command still runs
/// (the network, the player): a request that was cut off stays without a reply, which the bridge
/// then treats as unanswered (`docs/ffi.md`).
const DRAIN: Duration = Duration::from_millis(500);

/// Handle to a running core thread. Dropping it stops the core and joins the thread.
pub struct CoreHandle {
    tx: Option<mpsc::UnboundedSender<CoreRequest>>,
    thread: Option<JoinHandle<()>>,
    quitting: Arc<AtomicBool>,
}

impl CoreHandle {
    /// Start the core. It emits `{"event": "started", "version": …}` once the app is open, or
    /// `{"event": "fatal", "kind": …, "message": …}` if it couldn't.
    pub fn start(config: StartConfig, emit: Emit) -> std::io::Result<Self> {
        let (tx, mut rx) = mpsc::unbounded_channel::<CoreRequest>();
        let quitting = Arc::new(AtomicBool::new(false));
        let core_quitting = Arc::clone(&quitting);
        let thread = std::thread::Builder::new()
            .name("spotime-core".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        emit(
                            json!({"event": "fatal", "kind": "internal", "message": error.to_string()})
                                .to_string(),
                        );
                        return;
                    }
                };
                let mut app = match App::open(config) {
                    Ok(app) => app,
                    Err(error) => {
                        tracing::error!(kind = error.kind().as_str(), "could not open the app");
                        emit(json!({"event": "fatal", "kind": error.kind().as_str(), "message": error.code()}).to_string());
                        return;
                    }
                };
                emit(json!({"event": "started", "version": crate::VERSION}).to_string());
                runtime.block_on(run_until_quit(&mut app, &mut rx, &emit, &core_quitting));
                if core_quitting.load(Ordering::SeqCst) {
                    runtime.shutdown_timeout(Duration::from_millis(500));
                }
            })?;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
            quitting,
        })
    }

    /// Stop the core for the end of the process: what is running and queued gets [`QUIT_GRACE`].
    /// Returns whether the thread has ended; if not, it still runs and can still emit, so the
    /// caller leaves the process at once.
    pub fn quit(mut self) -> bool {
        self.quitting.store(true, Ordering::SeqCst);
        drop(self.tx.take());
        let Some(thread) = self.thread.take() else {
            return true;
        };
        finished_within(&thread, QUIT_GRACE)
    }

    /// Queue a JSON request for the core.
    pub fn send(&self, request: String) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(CoreRequest {
                json: Zeroizing::new(request),
                attachments: Vec::new(),
            });
        }
    }

    /// Queue a JSON request with binary attachments (the offline store's audio reads).
    pub fn send_with(&self, request: String, attachments: Vec<Zeroizing<Vec<u8>>>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(CoreRequest {
                json: Zeroizing::new(request),
                attachments,
            });
        }
    }
}

impl Drop for CoreHandle {
    fn drop(&mut self) {
        self.quitting.store(true, Ordering::SeqCst);
        drop(self.tx.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn finished_within(thread: &JoinHandle<()>, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while !thread.is_finished() {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// The command loop: each request is answered on this thread; later phases run the network and
/// the player beside it (ADR 0028's pattern).
async fn run_until_quit(
    app: &mut App,
    rx: &mut mpsc::UnboundedReceiver<CoreRequest>,
    emit: &Emit,
    quitting: &AtomicBool,
) {
    loop {
        let request = tokio::select! {
            // Biased: a request that is already there goes first, also when a quit was signalled
            // in the same moment (it would otherwise be left without an answer).
            biased;
            request = rx.recv() => request,
            () = quit_notified(quitting) => break,
        };
        let Some(request) = request else { break };
        emit(app.handle(&request.json).to_string());
    }
    // The requests already in the queue get to run, then what they started.
    while let Ok(request) = rx.try_recv() {
        emit(app.handle(&request.json).to_string());
    }
    tokio::time::sleep(DRAIN).await;
}

/// Resolves once the process is quitting (a polling wait: a quit doesn't wait for the queue).
async fn quit_notified(quitting: &AtomicBool) {
    while !quitting.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A line from the bridge (Qt/QML warnings), into the core's outputs.
pub fn log_bridge(level: &str, message: &str) {
    match level {
        "debug" => tracing::debug!(target: "bridge", "{message}"),
        "info" => tracing::info!(target: "bridge", "{message}"),
        _ => tracing::warn!(target: "bridge", "{message}"),
    }
}

/// Logging: stderr (the journal) at the chosen level. Phase 0 keeps it simple; the in-app log
/// file and its rotation come with the Settings page (Phase 2/5).
pub fn init_logging(level: &str) {
    let level = match level {
        "debug" => tracing::Level::DEBUG,
        "info" => tracing::Level::INFO,
        "error" => tracing::Level::ERROR,
        _ => tracing::Level::WARN,
    };
    let _ = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_target(false)
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn start_replies_to_status_and_quit_ends_the_thread() {
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen_core = Arc::clone(&seen);
        let emit: Emit = Box::new(move |message| seen_core.lock().unwrap().push(message));
        let dir = std::env::temp_dir().join(format!("spotime-runtime-{}", std::process::id()));
        let handle = CoreHandle::start(
            StartConfig {
                data_dir: dir.clone(),
                ..StartConfig::default()
            },
            emit,
        )
        .expect("start");
        handle.send(r#"{"id": 1, "cmd": "status"}"#.into());
        assert!(handle.quit());
        let seen = seen.lock().unwrap();
        assert_eq!(
            seen.first().map(String::as_str),
            Some(r#"{"event":"started","version":"0.1.0"}"#)
        );
        assert!(seen.iter().any(|message| message.contains(r#""reply":1"#)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
