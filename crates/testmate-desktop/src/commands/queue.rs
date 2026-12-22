//! One capture at a time, in press order (AC-M05.1, EC-4.18; review F08-3,
//! F08-21). Every capture (Capture key, Region key, bar button, Fail panel)
//! runs on one worker thread, so the bar's hide and show and the region
//! freeze never overlap, and the figures follow the order of the presses.
//! A key held down sends auto-repeat presses; only the first one counts.

use super::*;
use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::OnceLock;
use std::time::Instant;

/// What a capture gives back: an outcome, or `None` when nothing was
/// captured (region cancelled, "Ask each time" asked instead).
pub(crate) type Answer = AppResult<Option<CaptureOutcome>>;

/// A capture waiting for its turn.
pub(crate) enum Job {
    /// The Capture key (`region: false`) or the Region key. The answer goes
    /// to the UI as the `capture-result` event.
    Hotkey { region: bool },
    /// `run_capture` from the UI; the answer goes back to the call.
    Ui {
        mode: Option<String>,
        reply: mpsc::Sender<Answer>,
    },
    /// An AI app's `run_capture` (section L, P4): the shot only; the
    /// dispatcher saves it after its gates.
    Agent {
        shot: crate::mcp::write_tools::Shot,
        reply: mpsc::Sender<super::capture::AgentShot>,
    },
}

/// Runs jobs one by one on its own thread, first in, first out.
pub(crate) struct Serial<J: Send + 'static> {
    tx: mpsc::Sender<J>,
}

impl<J: Send + 'static> Serial<J> {
    pub(crate) fn new(mut run: impl FnMut(J) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<J>();
        std::thread::spawn(move || {
            for job in rx {
                run(job);
            }
        });
        Self { tx }
    }

    /// Queue a job. `false` only if the worker is gone.
    pub(crate) fn send(&self, job: J) -> bool {
        self.tx.send(job).is_ok()
    }
}

/// A key still held after this long without a repeat counts as released,
/// in case the release event was lost (it never blocks the key for long).
const REPEAT_WINDOW: Duration = Duration::from_millis(1500);

/// Tells a new press from the auto-repeat of a key that is still down.
#[derive(Default)]
pub(crate) struct KeyGate {
    down: Mutex<HashMap<String, Instant>>,
}

impl KeyGate {
    /// `true` for a new press, `false` for an auto-repeat of a held key.
    pub(crate) fn press(&self, action: &str, now: Instant) -> bool {
        let mut down = self.down.lock().unwrap_or_else(|p| p.into_inner());
        match down.get_mut(action) {
            Some(at) if now.saturating_duration_since(*at) < REPEAT_WINDOW => {
                *at = now;
                false
            }
            _ => {
                down.insert(action.to_string(), now);
                true
            }
        }
    }

    pub(crate) fn release(&self, action: &str) {
        self.down.lock().unwrap_or_else(|p| p.into_inner()).remove(action);
    }
}

static QUEUE: OnceLock<Serial<Job>> = OnceLock::new();
static KEYS: OnceLock<KeyGate> = OnceLock::new();

pub(crate) fn keys() -> &'static KeyGate {
    KEYS.get_or_init(KeyGate::default)
}

fn queue(app: &AppHandle) -> &'static Serial<Job> {
    QUEUE.get_or_init(|| {
        let app = app.clone();
        Serial::new(move |job| run_job(&app, job))
    })
}

fn run_job(app: &AppHandle, job: Job) {
    match job {
        Job::Hotkey { region } => {
            let out = if region {
                region_by_setting(app)
            } else {
                do_capture(app, None)
            };
            log_failure(app, &out, region);
            if let Some(payload) = result_payload(out, region) {
                let _ = app.emit(CAPTURE_EVENT, payload);
            }
        }
        Job::Agent { shot, reply } => {
            let _ = reply.send(super::capture::agent_shot(app, shot));
        }
        Job::Ui { mode, reply } => {
            let out = do_capture(app, mode.as_deref());
            log_failure(app, &out, mode.as_deref() == Some("region"));
            let _ = reply.send(out);
        }
    }
}

/// The reason to write to the run log for a failed capture (EC-4.21):
/// the capture itself failed (OS error, permission, disk). Not when the
/// run refused it (no run, ended, busy) or the log write itself failed.
pub(crate) fn failure_to_log(e: &AppError) -> Option<String> {
    match e {
        AppError::Capture(_) | AppError::Storage(_) | AppError::DiskFull => Some(e.to_string()),
        _ => None,
    }
}

/// EC-4.21: a failed capture is written to the open run's log.
fn log_failure(app: &AppHandle, out: &Answer, region: bool) {
    let Err(e) = out else { return };
    let Some(reason) = failure_to_log(e) else { return };
    let st = app.state::<AppState>();
    let logged = lock(&st).log_capture_failed(&reason, region);
    if let Err(le) = logged {
        eprintln!("a failed capture could not be logged: {le}");
    }
}

/// The `capture-result` payload; `None` when nothing was captured (a
/// cancelled region, or "Ask each time", which sends `capture-ask`).
/// `region` says which key it was, so the UI's Retry repeats it.
pub(crate) fn result_payload(out: Answer, region: bool) -> Option<serde_json::Value> {
    match out {
        Ok(None) => None,
        Ok(Some(o)) => Some(serde_json::json!({ "ok": true, "region": region, "outcome": o })),
        Err(e) => Some(serde_json::json!({ "ok": false, "region": region, "error": e.to_string() })),
    }
}

/// A Capture or Region key press: queued behind any capture in progress.
pub(crate) fn hotkey(app: &AppHandle, region: bool) {
    if region && region_open(app) {
        // One overlay at a time: bring the open one forward instead.
        super::region::focus_overlay(app);
        return;
    }
    if !queue(app).send(Job::Hotkey { region }) {
        let _ = app.emit(
            CAPTURE_EVENT,
            serde_json::json!({ "ok": false, "error": "The capture worker stopped. Restart Testmate." }),
        );
    }
}

fn region_open(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .region
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .is_some()
}

/// A capture from the UI, queued like a key press; waits for its turn.
pub(crate) fn from_ui(app: &AppHandle, mode: Option<String>) -> Answer {
    let (reply, rx) = mpsc::channel();
    if !queue(app).send(Job::Ui { mode, reply }) {
        return Err(AppError::Other("The capture worker stopped. Restart Testmate.".into()));
    }
    rx.recv()
        .unwrap_or_else(|_| Err(AppError::Other("The capture worker stopped. Restart Testmate.".into())))
}

/// An AI app's shot, queued behind any capture in progress (F08-3).
pub(crate) fn from_agent(app: &AppHandle, shot: crate::mcp::write_tools::Shot) -> super::capture::AgentShot {
    let (reply, rx) = mpsc::channel();
    let stopped = || AppError::Other("The capture worker stopped. Restart Testmate.".into());
    if !queue(app).send(Job::Agent { shot, reply }) {
        return Err(stopped());
    }
    rx.recv_timeout(Duration::from_millis(testmate_core::mcp::wire::WRITE_MS))
        .unwrap_or_else(|_| Err(stopped()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// EC-4.18: separate presses are all handled, in the order sent, one
    /// at a time, even when an earlier one is slow.
    #[test]
    fn jobs_run_one_at_a_time_in_send_order() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let busy = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (done_tx, done_rx) = mpsc::channel();
        let serial = {
            let log = Arc::clone(&log);
            let busy = Arc::clone(&busy);
            Serial::new(move |n: u32| {
                use std::sync::atomic::Ordering::SeqCst;
                assert!(!busy.swap(true, SeqCst), "two jobs ran at once");
                // The first job is the slowest: a parallel runner would finish it last.
                std::thread::sleep(Duration::from_millis(u64::from(30 - n * 10)));
                log.lock().unwrap().push(n);
                busy.store(false, SeqCst);
                done_tx.send(()).unwrap();
            })
        };
        for n in 0..3 {
            assert!(serial.send(n));
        }
        for _ in 0..3 {
            done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert_eq!(*log.lock().unwrap(), vec![0, 1, 2]);
    }

    /// EC-4.18: auto-repeat while a key is held is ignored; a press after
    /// the release counts; each key is tracked on its own.
    #[test]
    fn held_key_repeats_are_ignored_until_release() {
        let gate = KeyGate::default();
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        assert!(gate.press("capture", t0), "first press");
        assert!(!gate.press("capture", ms(500)), "auto-repeat");
        assert!(!gate.press("capture", ms(530)), "auto-repeat");
        assert!(gate.press("region", ms(540)), "another key is not held");
        gate.release("capture");
        assert!(gate.press("capture", ms(600)), "a new press after the release");
    }

    /// A lost release never blocks the key for good.
    #[test]
    fn a_key_with_a_lost_release_counts_again_after_the_window() {
        let gate = KeyGate::default();
        let t0 = Instant::now();
        assert!(gate.press("capture", t0));
        assert!(!gate.press("capture", t0 + Duration::from_millis(1000)));
        // Held: each repeat moves the window on.
        assert!(!gate.press("capture", t0 + Duration::from_millis(2400)));
        assert!(gate.press("capture", t0 + Duration::from_millis(2400) + REPEAT_WINDOW));
    }

    /// EC-4.21: capture failures are logged; refusals by the run are not.
    #[test]
    fn only_capture_failures_are_written_to_the_run_log_ec_4_21() {
        let perm = AppError::Capture(CaptureError::PermissionMissing);
        assert!(failure_to_log(&perm).unwrap().contains("Screen Recording"));
        assert!(failure_to_log(&AppError::DiskFull).is_some());
        assert!(failure_to_log(&AppError::NoRun).is_none());
        assert!(failure_to_log(&AppError::SaveDiskFull).is_none());
    }

    /// The `capture-result` payloads the UI reads (ipc-contract).
    #[test]
    fn cancelled_captures_send_nothing_and_errors_send_their_text() {
        assert!(result_payload(Ok(None), false).is_none());
        let p = result_payload(Err(AppError::Capture(CaptureError::PermissionMissing)), true).unwrap();
        assert_eq!(p["ok"], false);
        assert_eq!(p["region"], true);
        assert!(p["error"].as_str().unwrap().contains("Screen Recording"));
    }
}
