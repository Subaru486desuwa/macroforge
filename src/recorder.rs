use crate::event::{EventKind, TimedEvent, rdev_event_to_kind};
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Instant;

/// 单例 listener：进程启动后只 spawn 一次 rdev::listen 线程
/// 多次录制通过切换 `session` 实现，listen 线程不退出
static RECORDER: OnceLock<Arc<RecorderShared>> = OnceLock::new();

struct RecorderShared {
    session: Mutex<Option<RecordingSession>>,
}

struct RecordingSession {
    start: Instant,
    sender: Sender<TimedEvent>,
    event_count: Arc<AtomicU64>,
    stop_hotkey: rdev::Key,
    stop_flag: Arc<AtomicBool>,
    last_move_ms: u64,
}

pub struct RecordingHandle {
    pub events_rx: Receiver<TimedEvent>,
    pub event_count: Arc<AtomicU64>,
    pub started_at: Instant,
    stop: Arc<AtomicBool>,
    stop_hotkey_label: String,
    shared: Arc<RecorderShared>,
}

impl RecordingHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
    pub fn stop_hotkey_label(&self) -> &str {
        &self.stop_hotkey_label
    }
}

impl Drop for RecordingHandle {
    fn drop(&mut self) {
        // handle 被 drop = 录制会话结束，清空 session 让 listener callback 早退
        if let Ok(mut guard) = self.shared.session.lock() {
            *guard = None;
        }
    }
}

fn ensure_listener() -> Arc<RecorderShared> {
    RECORDER
        .get_or_init(|| {
            let shared = Arc::new(RecorderShared {
                session: Mutex::new(None),
            });
            let listener_shared = shared.clone();
            thread::spawn(move || {
                let result = rdev::listen(move |event| {
                    let Ok(mut guard) = listener_shared.session.lock() else {
                        return;
                    };
                    let Some(session) = guard.as_mut() else {
                        return;
                    };

                    if let rdev::EventType::KeyPress(k) = event.event_type
                        && k == session.stop_hotkey
                    {
                        session.stop_flag.store(true, Ordering::SeqCst);
                        return;
                    }

                    let Some(kind) = rdev_event_to_kind(&event.event_type) else {
                        return;
                    };

                    if matches!(&kind, EventKind::MouseMove { .. }) {
                        let now_ms = session.start.elapsed().as_millis() as u64;
                        if now_ms.saturating_sub(session.last_move_ms) < 8 {
                            return;
                        }
                        session.last_move_ms = now_ms;
                    }

                    let t_ms = session.start.elapsed().as_millis() as u64;
                    if session.sender.send(TimedEvent { t_ms, kind }).is_ok() {
                        session.event_count.fetch_add(1, Ordering::Relaxed);
                    }
                });
                if let Err(e) = result {
                    eprintln!("[recorder] rdev::listen error: {e:?}");
                }
            });
            shared
        })
        .clone()
}

pub fn start_recording(stop_hotkey: rdev::Key) -> RecordingHandle {
    let shared = ensure_listener();
    let (tx, rx): (Sender<TimedEvent>, Receiver<TimedEvent>) = unbounded();
    let stop = Arc::new(AtomicBool::new(false));
    let event_count = Arc::new(AtomicU64::new(0));
    let started_at = Instant::now();
    let label = format!("{stop_hotkey:?}");

    if let Ok(mut guard) = shared.session.lock() {
        *guard = Some(RecordingSession {
            start: started_at,
            sender: tx,
            event_count: event_count.clone(),
            stop_hotkey,
            stop_flag: stop.clone(),
            last_move_ms: 0,
        });
    }

    RecordingHandle {
        events_rx: rx,
        event_count,
        started_at,
        stop,
        stop_hotkey_label: label,
        shared,
    }
}
