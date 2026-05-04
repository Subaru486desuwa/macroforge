use crate::event::{EventKind, Macro, string_to_enigo_button, string_to_enigo_key};
use anyhow::{Context, Result, anyhow};
use crossbeam_channel::{Receiver, Sender, unbounded};
use enigo::{
    Axis::{Horizontal, Vertical},
    Coordinate::Abs,
    Direction::{Press, Release},
    Enigo, Keyboard, Mouse, Settings,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub struct PlayHandle {
    pub current_idx: Arc<AtomicU64>,
    pub total: u64,
    pub finished: Arc<AtomicBool>,
    pub error_rx: Receiver<String>,
    stop: Arc<AtomicBool>,
}

impl PlayHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }
    pub fn progress(&self) -> (u64, u64) {
        (self.current_idx.load(Ordering::Relaxed), self.total)
    }
}

pub fn start_playback(macro_data: Macro, speed: f64, loops: u32) -> PlayHandle {
    let total = macro_data.events.len() as u64;
    let current_idx = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let (err_tx, err_rx): (Sender<String>, Receiver<String>) = unbounded();

    let cur_clone = current_idx.clone();
    let stop_clone = stop.clone();
    let fin_clone = finished.clone();

    thread::spawn(move || {
        let result = (|| -> Result<()> {
            let mut enigo = Enigo::new(&Settings::default())
                .map_err(|e| anyhow!("failed to init enigo: {e:?}"))?;
            let speed = if speed <= 0.0 { 1.0 } else { speed };
            let total_loops = loops.max(1);

            for _ in 0..total_loops {
                if stop_clone.load(Ordering::SeqCst) {
                    return Ok(());
                }
                let start = Instant::now();
                for (i, ev) in macro_data.events.iter().enumerate() {
                    if stop_clone.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    let target = Duration::from_micros((ev.t_ms as f64 * 1000.0 / speed) as u64);
                    loop {
                        if stop_clone.load(Ordering::SeqCst) {
                            return Ok(());
                        }
                        let elapsed = start.elapsed();
                        if elapsed >= target {
                            break;
                        }
                        let remaining = target - elapsed;
                        thread::sleep(remaining.min(Duration::from_millis(2)));
                    }
                    if let Err(e) = dispatch(&mut enigo, &ev.kind) {
                        eprintln!("[player] dispatch failed at #{i}: {e}");
                    }
                    cur_clone.store(i as u64 + 1, Ordering::Relaxed);
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            let _ = err_tx.send(format!("{e}"));
        }
        fin_clone.store(true, Ordering::SeqCst);
    });

    PlayHandle {
        current_idx,
        total,
        finished,
        error_rx: err_rx,
        stop,
    }
}

fn dispatch(enigo: &mut Enigo, kind: &EventKind) -> Result<()> {
    match kind {
        EventKind::KeyPress { key } => {
            if let Some(k) = string_to_enigo_key(key) {
                enigo
                    .key(k, Press)
                    .map_err(|e| anyhow!("key press failed: {e:?}"))?;
            }
        }
        EventKind::KeyRelease { key } => {
            if let Some(k) = string_to_enigo_key(key) {
                enigo
                    .key(k, Release)
                    .map_err(|e| anyhow!("key release failed: {e:?}"))?;
            }
        }
        EventKind::MouseMove { x, y } => {
            enigo
                .move_mouse(*x as i32, *y as i32, Abs)
                .map_err(|e| anyhow!("mouse move failed: {e:?}"))?;
        }
        EventKind::ButtonPress { button } => {
            let b = string_to_enigo_button(button).context("button press")?;
            enigo
                .button(b, Press)
                .map_err(|e| anyhow!("button press failed: {e:?}"))?;
        }
        EventKind::ButtonRelease { button } => {
            let b = string_to_enigo_button(button).context("button release")?;
            enigo
                .button(b, Release)
                .map_err(|e| anyhow!("button release failed: {e:?}"))?;
        }
        EventKind::Wheel { dx, dy } => {
            if *dy != 0 {
                enigo
                    .scroll(-(*dy as i32), Vertical)
                    .map_err(|e| anyhow!("scroll vertical failed: {e:?}"))?;
            }
            if *dx != 0 {
                enigo
                    .scroll(*dx as i32, Horizontal)
                    .map_err(|e| anyhow!("scroll horizontal failed: {e:?}"))?;
            }
        }
    }
    Ok(())
}
