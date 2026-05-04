use crate::event::{EventKind, Macro, string_to_enigo_button, string_to_enigo_key};
use anyhow::{Context, Result, anyhow};
use crossbeam_channel::{Receiver, Sender, unbounded};
use enigo::{
    Axis::{Horizontal, Vertical},
    Coordinate::Abs,
    Direction::{Press, Release},
    Enigo, Keyboard, Mouse, Settings,
};
use std::collections::HashSet;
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

#[derive(Default)]
struct PlaybackState {
    held_keys: HashSet<String>,
    held_buttons: HashSet<String>,
    unsupported: HashSet<String>,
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
    let err_tx_outer = err_tx.clone();

    thread::spawn(move || {
        let mut enigo = match Enigo::new(&Settings::default()) {
            Ok(e) => e,
            Err(e) => {
                let _ = err_tx_outer.send(format!("enigo init failed: {e:?}"));
                fin_clone.store(true, Ordering::SeqCst);
                return;
            }
        };
        let speed = speed.clamp(0.1, 10.0);
        let total_loops = loops.max(1);
        let mut state = PlaybackState::default();

        let result = play_loop(
            &mut enigo,
            &macro_data,
            speed,
            total_loops,
            &cur_clone,
            &stop_clone,
            &mut state,
            &err_tx_outer,
        );

        // 出错或停止时确保所有按下的键/按钮都被释放
        release_all(&mut enigo, &mut state);

        if !state.unsupported.is_empty() {
            let mut samples: Vec<String> = state.unsupported.iter().take(5).cloned().collect();
            samples.sort();
            let list = samples.join(", ");
            let suffix = if state.unsupported.len() > 5 {
                format!(", … +{} 个", state.unsupported.len() - 5)
            } else {
                String::new()
            };
            let _ = err_tx_outer.send(format!(
                "跳过未支持的键 ({} 个): {list}{suffix}",
                state.unsupported.len()
            ));
        }

        if let Err(e) = result {
            let _ = err_tx_outer.send(format!("{e}"));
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

#[allow(clippy::too_many_arguments)]
fn play_loop(
    enigo: &mut Enigo,
    macro_data: &Macro,
    speed: f64,
    total_loops: u32,
    cur: &Arc<AtomicU64>,
    stop: &Arc<AtomicBool>,
    state: &mut PlaybackState,
    err_tx: &Sender<String>,
) -> Result<()> {
    for _ in 0..total_loops {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        let start = Instant::now();
        for (i, ev) in macro_data.events.iter().enumerate() {
            if stop.load(Ordering::SeqCst) {
                return Ok(());
            }
            let target = Duration::from_micros((ev.t_ms as f64 * 1000.0 / speed) as u64);
            loop {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                let elapsed = start.elapsed();
                if elapsed >= target {
                    break;
                }
                let remaining = target - elapsed;
                thread::sleep(remaining.min(Duration::from_millis(2)));
            }
            if let Err(e) = dispatch(enigo, &ev.kind, state) {
                let _ = err_tx.send(format!("事件 #{i} 失败: {e}"));
            }
            cur.store(i as u64 + 1, Ordering::Relaxed);
        }
    }
    Ok(())
}

fn dispatch(enigo: &mut Enigo, kind: &EventKind, st: &mut PlaybackState) -> Result<()> {
    match kind {
        EventKind::KeyPress { key } => {
            if let Some(k) = string_to_enigo_key(key) {
                enigo
                    .key(k, Press)
                    .map_err(|e| anyhow!("key press {key}: {e:?}"))?;
                st.held_keys.insert(key.clone());
            } else {
                st.unsupported.insert(key.clone());
            }
        }
        EventKind::KeyRelease { key } => {
            if let Some(k) = string_to_enigo_key(key) {
                enigo
                    .key(k, Release)
                    .map_err(|e| anyhow!("key release {key}: {e:?}"))?;
                st.held_keys.remove(key);
            } else {
                st.unsupported.insert(key.clone());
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
            st.held_buttons.insert(button.clone());
        }
        EventKind::ButtonRelease { button } => {
            let b = string_to_enigo_button(button).context("button release")?;
            enigo
                .button(b, Release)
                .map_err(|e| anyhow!("button release failed: {e:?}"))?;
            st.held_buttons.remove(button);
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

fn release_all(enigo: &mut Enigo, st: &mut PlaybackState) {
    let keys: Vec<String> = st.held_keys.drain().collect();
    for key in keys {
        if let Some(k) = string_to_enigo_key(&key) {
            let _ = enigo.key(k, Release);
        }
    }
    let buttons: Vec<String> = st.held_buttons.drain().collect();
    for button in buttons {
        if let Ok(b) = string_to_enigo_button(&button) {
            let _ = enigo.button(b, Release);
        }
    }
}
