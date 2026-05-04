use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub schema_version: u32,
    pub platform: String,
    pub created_at: String,
    pub duration_ms: u64,
    pub events: Vec<TimedEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimedEvent {
    pub t_ms: u64,
    pub kind: EventKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    KeyPress { key: String },
    KeyRelease { key: String },
    MouseMove { x: f64, y: f64 },
    ButtonPress { button: String },
    ButtonRelease { button: String },
    Wheel { dx: i64, dy: i64 },
}

pub fn rdev_event_to_kind(ev: &rdev::EventType) -> Option<EventKind> {
    match ev {
        rdev::EventType::KeyPress(k) => Some(EventKind::KeyPress {
            key: rdev_key_to_string(k),
        }),
        rdev::EventType::KeyRelease(k) => Some(EventKind::KeyRelease {
            key: rdev_key_to_string(k),
        }),
        rdev::EventType::MouseMove { x, y } => Some(EventKind::MouseMove { x: *x, y: *y }),
        rdev::EventType::ButtonPress(b) => Some(EventKind::ButtonPress {
            button: rdev_button_to_string(b),
        }),
        rdev::EventType::ButtonRelease(b) => Some(EventKind::ButtonRelease {
            button: rdev_button_to_string(b),
        }),
        rdev::EventType::Wheel { delta_x, delta_y } => Some(EventKind::Wheel {
            dx: *delta_x,
            dy: *delta_y,
        }),
    }
}

fn rdev_button_to_string(b: &rdev::Button) -> String {
    match b {
        rdev::Button::Left => "left".into(),
        rdev::Button::Right => "right".into(),
        rdev::Button::Middle => "middle".into(),
        rdev::Button::Unknown(n) => format!("unknown_{n}"),
    }
}

pub fn string_to_enigo_button(s: &str) -> Result<enigo::Button> {
    Ok(match s {
        "left" => enigo::Button::Left,
        "right" => enigo::Button::Right,
        "middle" => enigo::Button::Middle,
        other => return Err(anyhow!("unsupported mouse button: {other}")),
    })
}

fn rdev_key_to_string(k: &rdev::Key) -> String {
    format!("{k:?}")
}

pub fn string_to_enigo_key(s: &str) -> Option<enigo::Key> {
    use enigo::Key;
    let k = match s {
        // 修饰键
        "Alt" | "AltGr" => Key::Alt,
        "ShiftLeft" | "ShiftRight" => Key::Shift,
        "ControlLeft" | "ControlRight" => Key::Control,
        "MetaLeft" | "MetaRight" => Key::Meta,
        "CapsLock" => Key::CapsLock,
        // 编辑键
        "Backspace" => Key::Backspace,
        "Tab" => Key::Tab,
        "Return" => Key::Return,
        "Escape" => Key::Escape,
        "Space" => Key::Space,
        "Delete" => Key::Delete,
        "Insert" => Key::Other(0xFFFF),
        // 方向键
        "UpArrow" => Key::UpArrow,
        "DownArrow" => Key::DownArrow,
        "LeftArrow" => Key::LeftArrow,
        "RightArrow" => Key::RightArrow,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Home" => Key::Home,
        "End" => Key::End,
        // F 键
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        // 字母 A-Z (rdev 形如 KeyA / KeyZ)
        s if s.starts_with("Key") && s.len() == 4 => {
            let c = s.chars().nth(3)?.to_ascii_lowercase();
            Key::Unicode(c)
        }
        // 数字 0-9 (rdev 形如 Num0 / Num9)
        s if s.starts_with("Num") && s.len() == 4 => {
            let c = s.chars().nth(3)?;
            Key::Unicode(c)
        }
        // 小键盘 Kp0-Kp9
        s if s.starts_with("Kp") => {
            let rest = &s[2..];
            if let Ok(d) = rest.parse::<u8>() {
                if d <= 9 {
                    Key::Unicode((b'0' + d) as char)
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
        // 常见标点
        "Minus" => Key::Unicode('-'),
        "Equal" => Key::Unicode('='),
        "LeftBracket" => Key::Unicode('['),
        "RightBracket" => Key::Unicode(']'),
        "BackSlash" => Key::Unicode('\\'),
        "SemiColon" => Key::Unicode(';'),
        "Quote" => Key::Unicode('\''),
        "BackQuote" => Key::Unicode('`'),
        "Comma" => Key::Unicode(','),
        "Dot" => Key::Unicode('.'),
        "Slash" => Key::Unicode('/'),
        _ => return None,
    };
    Some(k)
}

pub fn current_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}
