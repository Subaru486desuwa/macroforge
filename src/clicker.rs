use anyhow::{Result, anyhow};
use enigo::{
    Coordinate::Abs,
    Direction::Click,
    Enigo, Mouse, Settings,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClickButton {
    Left,
    Right,
    Middle,
}

impl ClickButton {
    fn to_enigo(self) -> enigo::Button {
        match self {
            Self::Left => enigo::Button::Left,
            Self::Right => enigo::Button::Right,
            Self::Middle => enigo::Button::Middle,
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Middle => "Middle",
        }
    }
    pub fn cycle(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Middle,
            Self::Middle => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClickerConfig {
    pub button: ClickButton,
    pub interval_ms: u64,
    pub jitter_ms: u64,
    pub fixed_position: Option<(i32, i32)>,
    pub max_clicks: Option<u64>,
}

impl Default for ClickerConfig {
    fn default() -> Self {
        Self {
            button: ClickButton::Left,
            interval_ms: 100,
            jitter_ms: 0,
            fixed_position: None,
            max_clicks: None,
        }
    }
}

pub struct ClickerHandle {
    pub click_count: Arc<AtomicU64>,
    pub finished: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl ClickerHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
    pub fn count(&self) -> u64 {
        self.click_count.load(Ordering::Relaxed)
    }
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }
}

pub fn start_clicker(cfg: ClickerConfig) -> Result<ClickerHandle> {
    let stop = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let count = Arc::new(AtomicU64::new(0));

    let stop_clone = stop.clone();
    let fin_clone = finished.clone();
    let count_clone = count.clone();

    thread::spawn(move || {
        let mut enigo = match Enigo::new(&Settings::default()) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("[clicker] enigo init failed: {e:?}");
                fin_clone.store(true, Ordering::SeqCst);
                return;
            }
        };

        let button = cfg.button.to_enigo();
        let mut rng_state: u64 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            | 1;

        loop {
            if stop_clone.load(Ordering::SeqCst) {
                break;
            }
            if let Some(max) = cfg.max_clicks
                && count_clone.load(Ordering::Relaxed) >= max
            {
                break;
            }

            if let Some((x, y)) = cfg.fixed_position
                && let Err(e) = enigo.move_mouse(x, y, Abs)
            {
                eprintln!("[clicker] move_mouse failed: {e:?}");
            }

            if let Err(e) = enigo.button(button, Click) {
                eprintln!("[clicker] button click failed: {e:?}");
            } else {
                count_clone.fetch_add(1, Ordering::Relaxed);
            }

            let interval = if cfg.jitter_ms == 0 {
                cfg.interval_ms
            } else {
                let r = xorshift(&mut rng_state) % (cfg.jitter_ms * 2 + 1);
                cfg.interval_ms.saturating_sub(cfg.jitter_ms) + r
            };
            sleep_chunked(Duration::from_millis(interval), &stop_clone);
        }

        fin_clone.store(true, Ordering::SeqCst);
    });

    Ok(ClickerHandle {
        click_count: count,
        finished,
        stop,
    })
}

fn sleep_chunked(total: Duration, stop: &Arc<AtomicBool>) {
    let chunk = Duration::from_millis(20);
    let mut remaining = total;
    while remaining > Duration::ZERO {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let s = remaining.min(chunk);
        thread::sleep(s);
        remaining = remaining.saturating_sub(s);
    }
}

fn xorshift(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

pub fn parse_position(s: &str) -> Result<(i32, i32)> {
    let parts: Vec<&str> = s.split(&[',', ' ', 'x']).filter(|p| !p.is_empty()).collect();
    if parts.len() != 2 {
        return Err(anyhow!("position must be 'x,y' (e.g. '500,300')"));
    }
    let x: i32 = parts[0].trim().parse()?;
    let y: i32 = parts[1].trim().parse()?;
    Ok((x, y))
}
