use crate::app::{App, CLICKER_FIELDS, HOME_ITEMS, PLAY_CFG_FIELDS, PageId};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Gauge, List, ListItem, ListState, Paragraph, Wrap};
use std::time::Instant;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Fill(1),
        Constraint::Length(3),
    ])
    .areas(area);

    render_header(frame, header, app);
    match app.page {
        PageId::Home => render_home(frame, body, app),
        PageId::RecordCountdown => render_countdown(frame, body, app),
        PageId::Recording => render_recording(frame, body, app),
        PageId::SaveMacro => render_save(frame, body, app),
        PageId::PlayList => render_play_list(frame, body, app),
        PageId::PlayConfig => render_play_config(frame, body, app),
        PageId::Playing => render_playing(frame, body, app),
        PageId::ClickerConfig => render_clicker_config(frame, body, app),
        PageId::ClickerRunning => render_clicker_running(frame, body, app),
    }
    render_footer(frame, footer, app);
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let title = Line::from(vec![
        Span::styled(
            "macroforge ",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "· 终端宏锻造厂",
            Style::default().fg(Color::Gray),
        ),
    ]);
    let p = Paragraph::new(title)
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL).title(format!(
            " {} ",
            page_label(app.page)
        )));
    frame.render_widget(p, area);
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let hint = match app.page {
        PageId::Home => "↑/↓ 选择 · Enter 进入 · q 退出",
        PageId::RecordCountdown => "倒计时中 · 切换到目标窗口 · Esc 取消",
        PageId::Recording => "录制中 · 按设置的停止热键 (默认 F8) 结束 · 不要在终端按 ESC",
        PageId::SaveMacro => "输入文件名 · Enter 保存 · Esc 放弃",
        PageId::PlayList => "↑/↓ 选择 · Enter 配置 · r 刷新 · Esc 返回",
        PageId::PlayConfig => "Tab 切换字段 · ←/→ 调整 · Enter 开始回放 · Esc 返回",
        PageId::Playing => "回放中 · Esc 中止",
        PageId::ClickerConfig => "Tab 切换字段 · ←/→ 调整 · Enter 启动 · Esc 返回",
        PageId::ClickerRunning => "连点中 · Esc 停止",
    };
    let p = Paragraph::new(Line::from(vec![
        Span::styled(hint, Style::default().fg(Color::Yellow)),
        Span::raw("    "),
        Span::styled(&app.status_msg, Style::default().fg(Color::Gray)),
    ]))
    .block(Block::default().borders(Borders::ALL));
    frame.render_widget(p, area);
}

fn page_label(p: PageId) -> &'static str {
    match p {
        PageId::Home => "主菜单",
        PageId::RecordCountdown => "录制 - 准备",
        PageId::Recording => "录制 - 进行中",
        PageId::SaveMacro => "录制 - 保存",
        PageId::PlayList => "回放 - 选择宏",
        PageId::PlayConfig => "回放 - 配置",
        PageId::Playing => "回放 - 进行中",
        PageId::ClickerConfig => "连点器 - 配置",
        PageId::ClickerRunning => "连点器 - 进行中",
    }
}

fn render_home(frame: &mut Frame, area: Rect, app: &App) {
    let (menu_area, notices_area) = if app.env_notices.is_empty() {
        (area, None)
    } else {
        let notices_height = (app.env_notices.len() as u16 + 2).min(8);
        let [m, n] = Layout::vertical([
            Constraint::Min(6),
            Constraint::Length(notices_height),
        ])
        .areas(area);
        (m, Some(n))
    };

    let items: Vec<ListItem> = HOME_ITEMS
        .iter()
        .map(|s| ListItem::new(*s))
        .collect();
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" 操作 "))
        .highlight_style(
            Style::default()
                .bg(Color::Cyan)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");
    let mut state = ListState::default();
    state.select(Some(app.menu_index));
    frame.render_stateful_widget(list, menu_area, &mut state);

    if let Some(area) = notices_area {
        render_notices(frame, area, app);
    }
}

fn render_notices(frame: &mut Frame, area: Rect, app: &App) {
    use crate::preflight::Severity;
    let lines: Vec<Line> = app
        .env_notices
        .iter()
        .map(|n| {
            let (sym_color, text_color) = match n.severity {
                Severity::Info => (Color::Cyan, Color::Gray),
                Severity::Warn => (Color::Yellow, Color::Yellow),
                Severity::Critical => (Color::Red, Color::Red),
            };
            Line::from(vec![
                Span::styled(
                    format!(" {} ", n.severity.label()),
                    Style::default().fg(sym_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}: ", n.title),
                    Style::default().fg(text_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(n.message.clone(), Style::default().fg(Color::Gray)),
            ])
        })
        .collect();
    let p = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::ALL).title(" 环境检测 "));
    frame.render_widget(p, area);
}

fn render_countdown(frame: &mut Frame, area: Rect, app: &App) {
    let remaining = app
        .countdown_target
        .map(|t| t.saturating_duration_since(Instant::now()))
        .unwrap_or_default();
    let secs = remaining.as_secs_f64().ceil() as u64;
    let big = format!("\n\n  {}  \n", if secs == 0 { "GO!".to_string() } else { secs.to_string() });
    let p = Paragraph::new(big)
        .alignment(Alignment::Center)
        .style(
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        )
        .block(Block::default().borders(Borders::ALL).title(" 准备录制 · 切换到目标窗口 "));
    frame.render_widget(p, area);
}

fn render_recording(frame: &mut Frame, area: Rect, app: &App) {
    let (count, elapsed) = if let Some(rec) = &app.recording {
        (
            rec.event_count.load(std::sync::atomic::Ordering::Relaxed),
            rec.started_at.elapsed(),
        )
    } else {
        (0, std::time::Duration::ZERO)
    };
    let stop_label = app
        .recording
        .as_ref()
        .map(|r| r.stop_hotkey_label().to_string())
        .unwrap_or_else(|| format!("{:?}", app.stop_hotkey));
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::raw("  录制时长: "),
            Span::styled(
                format!("{:>5.1}s", elapsed.as_secs_f64()),
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::raw("  事件计数: "),
            Span::styled(
                format!("{count}"),
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::raw("  停止热键: "),
            Span::styled(
                stop_label.to_string(),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "  ⚠ 在 macOS 首次使用需要授予 \"辅助功能\" 与 \"输入监控\" 权限",
            Style::default().fg(Color::Red),
        )),
    ];
    let p = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::ALL).title(" 录制中 "));
    frame.render_widget(p, area);
}

fn render_save(frame: &mut Frame, area: Rect, app: &App) {
    let lines = vec![
        Line::from(format!(
            "已捕获 {} 条事件，时长 ~{:.1}s",
            app.recorded_events.len(),
            app.recorded_events
                .last()
                .map(|e| e.t_ms as f64 / 1000.0)
                .unwrap_or(0.0)
        ))
        .style(Style::default().fg(Color::Cyan)),
        Line::from(""),
        Line::from("请输入宏名称（不含扩展名）："),
        Line::from(vec![
            Span::raw("  > "),
            Span::styled(
                &app.save_name,
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("█", Style::default().fg(Color::White)),
        ]),
    ];
    let p = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(" 保存宏 "));
    frame.render_widget(p, area);
}

fn render_play_list(frame: &mut Frame, area: Rect, app: &App) {
    if app.macro_list.is_empty() {
        let p = Paragraph::new("尚未保存任何宏。先回主菜单录制一个吧。")
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title(" 宏列表 "));
        frame.render_widget(p, area);
        return;
    }
    let items: Vec<ListItem> = app
        .macro_list
        .iter()
        .map(|p| {
            let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
            ListItem::new(name.to_string())
        })
        .collect();
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(" 宏列表 "))
        .highlight_style(
            Style::default()
                .bg(Color::Cyan)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶ ");
    let mut state = ListState::default();
    state.select(Some(app.macro_idx));
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_play_config(frame: &mut Frame, area: Rect, app: &App) {
    let name = app
        .play_macro
        .as_ref()
        .map(|m| m.name.clone())
        .unwrap_or_default();
    let total = app.play_macro.as_ref().map(|m| m.events.len()).unwrap_or(0);
    let dur = app
        .play_macro
        .as_ref()
        .map(|m| m.duration_ms)
        .unwrap_or(0);
    let mut lines = vec![
        Line::from(vec![
            Span::raw("宏: "),
            Span::styled(
                name,
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("  事件 {}  时长 {:.1}s", total, dur as f64 / 1000.0)),
        ]),
        Line::from(""),
    ];
    for (i, label) in PLAY_CFG_FIELDS.iter().enumerate() {
        let val = match i {
            0 => format!("{:.2}x", app.play_speed),
            1 => format!("{}", app.play_loops),
            _ => String::new(),
        };
        let style = if i == app.play_cfg_field {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        lines.push(Line::from(vec![
            Span::raw(format!("  {label}: ")),
            Span::styled(val, style),
        ]));
    }
    let p = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(" 回放配置 "));
    frame.render_widget(p, area);
}

fn render_playing(frame: &mut Frame, area: Rect, app: &App) {
    let [info, gauge_area] =
        Layout::vertical([Constraint::Length(4), Constraint::Length(3)]).areas(area);
    let (cur, total) = app.playing.as_ref().map(|p| p.progress()).unwrap_or((0, 0));
    let p = Paragraph::new(vec![
        Line::from(""),
        Line::from(format!("  正在回放: {}", app.playing_name)),
        Line::from(format!("  事件 {}/{}", cur, total)),
    ])
    .block(Block::default().borders(Borders::ALL).title(" 回放中 "));
    frame.render_widget(p, info);
    let ratio = if total == 0 {
        0.0
    } else {
        (cur as f64 / total as f64).clamp(0.0, 1.0)
    };
    let g = Gauge::default()
        .block(Block::default().borders(Borders::ALL))
        .gauge_style(Style::default().fg(Color::Green))
        .ratio(ratio);
    frame.render_widget(g, gauge_area);
}

fn render_clicker_config(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines = vec![Line::from("")];
    for (i, label) in CLICKER_FIELDS.iter().enumerate() {
        let val = match i {
            0 => app.clicker_cfg.button.label().to_string(),
            1 => format!("{} ms", app.clicker_cfg.interval_ms),
            2 => format!("{} ms", app.clicker_cfg.jitter_ms),
            3 => match app.clicker_cfg.fixed_position {
                Some((x, y)) => format!("{x},{y}"),
                None if app.clicker_pos_input.is_empty() => "跟随光标".to_string(),
                None => format!("{}_  (无效坐标→跟随光标)", app.clicker_pos_input),
            },
            4 => match app.clicker_cfg.max_clicks {
                Some(n) => format!("{n}"),
                None => "无限".to_string(),
            },
            _ => String::new(),
        };
        let style = if i == app.clicker_field {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        lines.push(Line::from(vec![
            Span::raw(format!("  {label}: ")),
            Span::styled(val, style),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(
        Span::styled(
            "  提示：interval 决定 CPS（CPS = 1000/interval）；jitter 让间隔在 ±jitter 内随机抖动",
            Style::default().fg(Color::Gray),
        ),
    ));
    let p = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::ALL).title(" 连点器配置 "));
    frame.render_widget(p, area);
}

fn render_clicker_running(frame: &mut Frame, area: Rect, app: &App) {
    let count = app
        .clicker_running
        .as_ref()
        .map(|h| h.count())
        .unwrap_or(0);
    let cps = 1000.0 / app.clicker_cfg.interval_ms.max(1) as f64;
    let lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::raw("  已点击: "),
            Span::styled(
                format!("{count}"),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(format!("  目标 CPS: {:.1}", cps)),
        Line::from(format!("  按键: {}", app.clicker_cfg.button.label())),
        Line::from(format!(
            "  位置: {}",
            match app.clicker_cfg.fixed_position {
                Some((x, y)) => format!("固定 ({x}, {y})"),
                None => "跟随光标".into(),
            }
        )),
    ];
    let p = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(" 连点中 "));
    frame.render_widget(p, area);
}

#[allow(dead_code)]
fn dim<'a>(s: &'a str) -> Span<'a> {
    Span::styled(s, Style::default().fg(Color::DarkGray)).dim()
}
