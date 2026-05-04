use crate::clicker::{ClickerConfig, ClickerHandle};
use crate::event::{Macro, TimedEvent, current_platform};
use crate::player::PlayHandle;
use crate::preflight::EnvNotice;
use crate::recorder::RecordingHandle;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageId {
    Home,
    RecordCountdown,
    Recording,
    SaveMacro,
    PlayList,
    PlayConfig,
    Playing,
    ClickerConfig,
    ClickerRunning,
}

pub const HOME_ITEMS: &[&str] = &[
    "录制宏 (Forge)",
    "回放宏 (Replay)",
    "连点器 (Hammer)",
    "退出 (Quit)",
];

pub struct App {
    pub page: PageId,
    pub menu_index: usize,
    pub status_msg: String,
    pub should_quit: bool,
    pub stop_hotkey: rdev::Key,
    pub env_notices: Vec<EnvNotice>,
    // 录制
    pub countdown_target: Option<Instant>,
    pub recording: Option<RecordingHandle>,
    pub recorded_events: Vec<TimedEvent>,
    pub save_name: String,
    // 回放
    pub macro_list: Vec<PathBuf>,
    pub macro_idx: usize,
    pub play_macro: Option<Macro>,
    pub play_speed: f64,
    pub play_loops: u32,
    pub play_cfg_field: usize,
    pub playing: Option<PlayHandle>,
    pub playing_name: String,
    // 连点器
    pub clicker_cfg: ClickerConfig,
    pub clicker_field: usize,
    pub clicker_pos_input: String,
    pub clicker_running: Option<ClickerHandle>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            page: PageId::Home,
            menu_index: 0,
            status_msg: format!("平台: {} · 默认停止热键: F8", current_platform()),
            should_quit: false,
            stop_hotkey: rdev::Key::F8,
            env_notices: Vec::new(),
            countdown_target: None,
            recording: None,
            recorded_events: Vec::new(),
            save_name: String::new(),
            macro_list: Vec::new(),
            macro_idx: 0,
            play_macro: None,
            play_speed: 1.0,
            play_loops: 1,
            play_cfg_field: 0,
            playing: None,
            playing_name: String::new(),
            clicker_cfg: ClickerConfig::default(),
            clicker_field: 0,
            clicker_pos_input: String::new(),
            clicker_running: None,
        }
    }
}

impl App {
    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
    }
}

pub const PLAY_CFG_FIELDS: &[&str] = &["速度倍数 (speed)", "循环次数 (loops)"];
pub const CLICKER_FIELDS: &[&str] = &[
    "鼠标按键 (button)",
    "点击间隔 ms (interval)",
    "随机抖动 ms (jitter)",
    "固定坐标 x,y / 留空跟随光标",
    "最大点击次数 / 0=无限",
];
