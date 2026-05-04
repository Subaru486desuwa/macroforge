use crate::event::{EventKind, TimedEvent, rdev_event_to_kind};
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Instant;

pub struct RecordingHandle {
    pub events_rx: Receiver<TimedEvent>,
    pub event_count: Arc<AtomicU64>,
    pub started_at: Instant,
    stop: Arc<AtomicBool>,
    stop_hotkey_label: String,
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

pub fn start_recording(stop_hotkey: rdev::Key) -> RecordingHandle {
    let (tx, rx): (Sender<TimedEvent>, Receiver<TimedEvent>) = unbounded();
    let stop = Arc::new(AtomicBool::new(false));
    let event_count = Arc::new(AtomicU64::new(0));
    let stop_clone = stop.clone();
    let count_clone = event_count.clone();
    let label = format!("{stop_hotkey:?}");
    let started_at = Instant::now();

    thread::spawn(move || {
        let start = Instant::now();
        let result = rdev::listen(move |event| {
            if stop_clone.load(Ordering::SeqCst) {
                return;
            }
            if let rdev::EventType::KeyPress(k) = event.event_type
                && k == stop_hotkey
            {
                stop_clone.store(true, Ordering::SeqCst);
                return;
            }
            if let Some(kind) = rdev_event_to_kind(&event.event_type) {
                if matches!(&kind, EventKind::MouseMove { .. }) {
                    // 高频 MouseMove 事件做轻量节流：每 8ms 至多发一条
                    static LAST_MOVE_MS: AtomicU64 = AtomicU64::new(0);
                    let now_ms = start.elapsed().as_millis() as u64;
                    let last = LAST_MOVE_MS.load(Ordering::Relaxed);
                    if now_ms.saturating_sub(last) < 8 {
                        return;
                    }
                    LAST_MOVE_MS.store(now_ms, Ordering::Relaxed);
                }
                let t_ms = start.elapsed().as_millis() as u64;
                if tx.send(TimedEvent { t_ms, kind }).is_ok() {
                    count_clone.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
        if let Err(e) = result {
            eprintln!("[recorder] rdev::listen error: {e:?}");
        }
    });

    RecordingHandle {
        events_rx: rx,
        event_count,
        started_at,
        stop,
        stop_hotkey_label: label,
    }
}
