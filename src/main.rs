mod app;
mod clicker;
mod event;
mod player;
mod preflight;
mod recorder;
mod storage;
mod ui;

use crate::app::{App, CLICKER_FIELDS, HOME_ITEMS, PLAY_CFG_FIELDS, PageId};
use crate::clicker::{ClickButton, parse_position, start_clicker};
use crate::event::{Macro, current_platform};
use crate::player::start_playback;
use crate::recorder::start_recording;
use crate::storage::{list_macros, load_macro, save_macro};
use anyhow::Result;
use crossterm::event as ct_event;
use crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::DefaultTerminal;
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    let mut terminal = ratatui::init();
    let result = run(&mut terminal);
    ratatui::restore();
    if let Err(e) = &result {
        eprintln!("error: {e:?}");
    }
    result
}

fn run(terminal: &mut DefaultTerminal) -> Result<()> {
    let notices = preflight::check();
    let env_summary = preflight::format_summary(&notices);
    let mut app = App {
        macro_list: list_macros().unwrap_or_default(),
        env_notices: notices,
        ..Default::default()
    };
    if let Some(s) = env_summary {
        app.set_status(s);
    }

    loop {
        update_state(&mut app);
        terminal.draw(|f| ui::render(f, &app))?;
        if ct_event::poll(Duration::from_millis(50))? {
            match ct_event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => handle_key(&mut app, k),
                _ => {}
            }
        }
        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn update_state(app: &mut App) {
    // 倒计时 → 启动录制
    if app.page == PageId::RecordCountdown
        && let Some(t) = app.countdown_target
        && Instant::now() >= t
    {
        let handle = start_recording(app.stop_hotkey);
        app.recording = Some(handle);
        app.recorded_events.clear();
        app.page = PageId::Recording;
        app.set_status("录制中…");
    }

    // 录制中：持续 drain 事件
    if app.page == PageId::Recording
        && let Some(rec) = &app.recording {
            while let Ok(ev) = rec.events_rx.try_recv() {
                app.recorded_events.push(ev);
            }
            if rec.is_stopped() {
                app.recording = None;
                let dur = app
                    .recorded_events
                    .last()
                    .map(|e| e.t_ms)
                    .unwrap_or(0);
                app.page = PageId::SaveMacro;
                app.save_name = format!("macro_{}", chrono::Local::now().format("%Y%m%d_%H%M%S"));
                app.set_status(format!(
                    "录制完成: {} 事件, 时长 {:.1}s",
                    app.recorded_events.len(),
                    dur as f64 / 1000.0
                ));
            }
        }

    // 回放中：检测完成
    if app.page == PageId::Playing {
        let mut errors: Vec<String> = Vec::new();
        let mut finished = false;
        if let Some(p) = &app.playing {
            while let Ok(err) = p.error_rx.try_recv() {
                errors.push(err);
            }
            finished = p.is_finished();
        }
        for err in errors {
            app.set_status(format!("回放错误: {err}"));
        }
        if finished {
            app.playing = None;
            app.page = PageId::Home;
            app.set_status("回放结束");
        }
    }

    // 连点中：检测完成
    if app.page == PageId::ClickerRunning
        && let Some(c) = &app.clicker_running
            && c.is_finished() {
                let total = c.count();
                app.clicker_running = None;
                app.page = PageId::Home;
                app.set_status(format!("连点结束: {total} 次"));
            }
}

fn handle_key(app: &mut App, k: crossterm::event::KeyEvent) {
    // 全局 Ctrl+C：紧急退出
    if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
        if let Some(rec) = &app.recording {
            rec.stop();
        }
        if let Some(p) = &app.playing {
            p.stop();
        }
        if let Some(c) = &app.clicker_running {
            c.stop();
        }
        app.should_quit = true;
        return;
    }

    match app.page {
        PageId::Home => handle_home(app, k),
        PageId::RecordCountdown => handle_countdown(app, k),
        PageId::Recording => handle_recording(app, k),
        PageId::SaveMacro => handle_save(app, k),
        PageId::PlayList => handle_play_list(app, k),
        PageId::PlayConfig => handle_play_config(app, k),
        PageId::Playing => handle_playing(app, k),
        PageId::ClickerConfig => handle_clicker_config(app, k),
        PageId::ClickerRunning => handle_clicker_running(app, k),
    }
}

fn handle_home(app: &mut App, k: crossterm::event::KeyEvent) {
    match k.code {
        KeyCode::Up => {
            if app.menu_index > 0 {
                app.menu_index -= 1;
            }
        }
        KeyCode::Down => {
            if app.menu_index + 1 < HOME_ITEMS.len() {
                app.menu_index += 1;
            }
        }
        KeyCode::Char('q') | KeyCode::Char('Q') => app.should_quit = true,
        KeyCode::Char('1') => enter_record_countdown(app),
        KeyCode::Char('2') => enter_play_list(app),
        KeyCode::Char('3') => {
            app.page = PageId::ClickerConfig;
            app.set_status("配置连点参数");
        }
        KeyCode::Char('4') => app.should_quit = true,
        KeyCode::Enter | KeyCode::Char(' ') => match app.menu_index {
            0 => enter_record_countdown(app),
            1 => enter_play_list(app),
            2 => {
                app.page = PageId::ClickerConfig;
                app.set_status("配置连点参数");
            }
            3 => app.should_quit = true,
            _ => {}
        },
        _ => {}
    }
}

fn enter_record_countdown(app: &mut App) {
    app.countdown_target = Some(Instant::now() + Duration::from_secs(3));
    app.page = PageId::RecordCountdown;
    app.set_status(format!(
        "3 秒后开始录制，请切换到目标窗口（停止热键: {:?}）",
        app.stop_hotkey
    ));
}

fn enter_play_list(app: &mut App) {
    app.macro_list = list_macros().unwrap_or_default();
    app.macro_idx = 0;
    app.page = PageId::PlayList;
    app.set_status(format!("发现 {} 个宏", app.macro_list.len()));
}

fn handle_countdown(app: &mut App, k: crossterm::event::KeyEvent) {
    if matches!(k.code, KeyCode::Esc) {
        app.countdown_target = None;
        app.page = PageId::Home;
        app.set_status("已取消录制");
    }
}

fn handle_recording(app: &mut App, k: crossterm::event::KeyEvent) {
    // 录制中只允许 ESC 紧急中断（仅在终端有焦点时生效）
    if matches!(k.code, KeyCode::Esc) {
        if let Some(rec) = &app.recording {
            rec.stop();
        }
        app.set_status("用户中断录制");
    }
}

fn handle_save(app: &mut App, k: crossterm::event::KeyEvent) {
    match k.code {
        KeyCode::Esc => {
            app.page = PageId::Home;
            app.recorded_events.clear();
            app.save_name.clear();
            app.set_status("已放弃保存");
        }
        KeyCode::Enter => {
            if app.save_name.trim().is_empty() {
                app.set_status("文件名不能为空");
                return;
            }
            let dur = app.recorded_events.last().map(|e| e.t_ms).unwrap_or(0);
            let m = Macro {
                name: app.save_name.trim().to_string(),
                schema_version: 1,
                platform: current_platform().to_string(),
                created_at: chrono::Local::now().to_rfc3339(),
                duration_ms: dur,
                events: std::mem::take(&mut app.recorded_events),
            };
            match save_macro(&m) {
                Ok(p) => {
                    app.set_status(format!("已保存: {}", p.display()));
                    app.macro_list = list_macros().unwrap_or_default();
                }
                Err(e) => app.set_status(format!("保存失败: {e}")),
            }
            app.save_name.clear();
            app.page = PageId::Home;
        }
        KeyCode::Backspace => {
            app.save_name.pop();
        }
        KeyCode::Char(c) => {
            if app.save_name.len() < 60 {
                app.save_name.push(c);
            }
        }
        _ => {}
    }
}

fn handle_play_list(app: &mut App, k: crossterm::event::KeyEvent) {
    match k.code {
        KeyCode::Esc => {
            app.page = PageId::Home;
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            app.macro_list = list_macros().unwrap_or_default();
            app.set_status("已刷新列表");
        }
        KeyCode::Up => {
            if app.macro_idx > 0 {
                app.macro_idx -= 1;
            }
        }
        KeyCode::Down => {
            if app.macro_idx + 1 < app.macro_list.len() {
                app.macro_idx += 1;
            }
        }
        KeyCode::Enter => {
            if let Some(p) = app.macro_list.get(app.macro_idx) {
                match load_macro(p) {
                    Ok(m) => {
                        app.play_macro = Some(m);
                        app.play_speed = 1.0;
                        app.play_loops = 1;
                        app.play_cfg_field = 0;
                        app.page = PageId::PlayConfig;
                        app.set_status("配置回放参数");
                    }
                    Err(e) => app.set_status(format!("加载失败: {e}")),
                }
            }
        }
        _ => {}
    }
}

fn handle_play_config(app: &mut App, k: crossterm::event::KeyEvent) {
    match k.code {
        KeyCode::Esc => {
            app.page = PageId::PlayList;
        }
        KeyCode::Tab | KeyCode::Down => {
            app.play_cfg_field = (app.play_cfg_field + 1) % PLAY_CFG_FIELDS.len();
        }
        KeyCode::BackTab | KeyCode::Up => {
            app.play_cfg_field = (app.play_cfg_field + PLAY_CFG_FIELDS.len() - 1) % PLAY_CFG_FIELDS.len();
        }
        KeyCode::Left => match app.play_cfg_field {
            0 => app.play_speed = (app.play_speed - 0.1).max(0.1),
            1 => app.play_loops = app.play_loops.saturating_sub(1).max(1),
            _ => {}
        },
        KeyCode::Right => match app.play_cfg_field {
            0 => app.play_speed = (app.play_speed + 0.1).min(10.0),
            1 => app.play_loops = (app.play_loops + 1).min(9999),
            _ => {}
        },
        KeyCode::Enter => {
            if let Some(m) = app.play_macro.clone() {
                let name = m.name.clone();
                let h = start_playback(m, app.play_speed, app.play_loops);
                app.playing = Some(h);
                app.playing_name = name;
                app.page = PageId::Playing;
                app.set_status("回放开始");
            }
        }
        _ => {}
    }
}

fn handle_playing(app: &mut App, k: crossterm::event::KeyEvent) {
    if matches!(k.code, KeyCode::Esc) {
        if let Some(p) = &app.playing {
            p.stop();
        }
        app.set_status("用户中断回放");
    }
}

fn handle_clicker_config(app: &mut App, k: crossterm::event::KeyEvent) {
    match k.code {
        KeyCode::Esc => {
            app.page = PageId::Home;
        }
        KeyCode::Tab | KeyCode::Down => {
            app.clicker_field = (app.clicker_field + 1) % CLICKER_FIELDS.len();
        }
        KeyCode::BackTab | KeyCode::Up => {
            app.clicker_field =
                (app.clicker_field + CLICKER_FIELDS.len() - 1) % CLICKER_FIELDS.len();
        }
        KeyCode::Left => clicker_adjust(app, -1),
        KeyCode::Right => clicker_adjust(app, 1),
        KeyCode::Backspace => {
            if app.clicker_field == 3 {
                app.clicker_pos_input.pop();
                refresh_clicker_position(app);
            }
        }
        KeyCode::Char(c) => {
            if app.clicker_field == 3
                && (c.is_ascii_digit() || c == ',' || c == ' ' || c == '-')
            {
                app.clicker_pos_input.push(c);
                refresh_clicker_position(app);
            }
        }
        KeyCode::Enter => match start_clicker(app.clicker_cfg.clone()) {
            Ok(h) => {
                app.clicker_running = Some(h);
                app.page = PageId::ClickerRunning;
                app.set_status("连点开始");
            }
            Err(e) => app.set_status(format!("启动失败: {e}")),
        },
        _ => {}
    }
}

fn refresh_clicker_position(app: &mut App) {
    if app.clicker_pos_input.trim().is_empty() {
        app.clicker_cfg.fixed_position = None;
    } else if let Ok(pos) = parse_position(&app.clicker_pos_input) {
        app.clicker_cfg.fixed_position = Some(pos);
    }
}

fn clicker_adjust(app: &mut App, sign: i64) {
    match app.clicker_field {
        0 => {
            if sign > 0 {
                app.clicker_cfg.button = app.clicker_cfg.button.cycle();
            } else {
                app.clicker_cfg.button = match app.clicker_cfg.button {
                    ClickButton::Left => ClickButton::Middle,
                    ClickButton::Middle => ClickButton::Right,
                    ClickButton::Right => ClickButton::Left,
                };
            }
        }
        1 => {
            let step = if app.clicker_cfg.interval_ms <= 50 { 5 } else { 25 };
            if sign > 0 {
                app.clicker_cfg.interval_ms = (app.clicker_cfg.interval_ms + step).min(60_000);
            } else {
                app.clicker_cfg.interval_ms =
                    app.clicker_cfg.interval_ms.saturating_sub(step).max(5);
            }
        }
        2 => {
            let step = 5;
            if sign > 0 {
                app.clicker_cfg.jitter_ms = (app.clicker_cfg.jitter_ms + step).min(10_000);
            } else {
                app.clicker_cfg.jitter_ms = app.clicker_cfg.jitter_ms.saturating_sub(step);
            }
        }
        4 => {
            let cur = app.clicker_cfg.max_clicks.unwrap_or(0);
            let step = if cur < 100 { 10 } else { 100 };
            if sign > 0 {
                let next = cur + step;
                app.clicker_cfg.max_clicks = Some(next);
            } else if cur <= step {
                app.clicker_cfg.max_clicks = None;
            } else {
                app.clicker_cfg.max_clicks = Some(cur - step);
            }
        }
        _ => {}
    }
}

fn handle_clicker_running(app: &mut App, k: crossterm::event::KeyEvent) {
    if matches!(k.code, KeyCode::Esc) {
        if let Some(c) = &app.clicker_running {
            c.stop();
        }
        app.set_status("用户停止连点");
    }
}
