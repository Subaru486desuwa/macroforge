/// 启动时检测运行环境，返回需要提醒用户的事项
/// （不阻塞启动，仅作为警告提示）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warn,
    Critical,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "ℹ",
            Self::Warn => "⚠",
            Self::Critical => "✕",
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnvNotice {
    pub severity: Severity,
    pub title: String,
    pub message: String,
}

pub fn check() -> Vec<EnvNotice> {
    let mut out = Vec::new();

    #[cfg(target_os = "macos")]
    {
        out.push(EnvNotice {
            severity: Severity::Info,
            title: "macOS 权限".into(),
            message: "首次使用须授权: 系统设置 → 隐私与安全性 → 辅助功能 + 输入监控（添加当前终端）".into(),
        });
    }

    #[cfg(target_os = "linux")]
    {
        if is_wsl() {
            out.push(EnvNotice {
                severity: Severity::Critical,
                title: "WSL 环境".into(),
                message: "rdev 只能监听 WSLg 内部窗口事件，无法监听 Windows 主机键鼠".into(),
            });
        }
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let has_x11 = std::env::var_os("DISPLAY").is_some();
        if has_wayland && !has_x11 {
            out.push(EnvNotice {
                severity: Severity::Warn,
                title: "Wayland 会话".into(),
                message: "rdev 0.5 在 Wayland 下监听受限，建议切换 X11 会话或使用 XWayland".into(),
            });
        }
        if !has_x11 && !has_wayland {
            out.push(EnvNotice {
                severity: Severity::Critical,
                title: "无显示环境".into(),
                message: "未检测到 DISPLAY/WAYLAND_DISPLAY，rdev 无法监听全局事件".into(),
            });
        }
    }

    out
}

#[cfg(target_os = "linux")]
fn is_wsl() -> bool {
    if std::env::var_os("WSL_DISTRO_NAME").is_some()
        || std::env::var_os("WSL_INTEROP").is_some()
    {
        return true;
    }
    std::fs::read_to_string("/proc/version")
        .map(|s| s.to_lowercase().contains("microsoft"))
        .unwrap_or(false)
}

pub fn format_summary(notices: &[EnvNotice]) -> Option<String> {
    if notices.is_empty() {
        return None;
    }
    let critical = notices
        .iter()
        .filter(|n| n.severity == Severity::Critical)
        .count();
    let warn = notices
        .iter()
        .filter(|n| n.severity == Severity::Warn)
        .count();
    let info = notices.iter().filter(|n| n.severity == Severity::Info).count();

    let mut parts = Vec::new();
    if critical > 0 {
        parts.push(format!("{critical} 严重"));
    }
    if warn > 0 {
        parts.push(format!("{warn} 警告"));
    }
    if info > 0 {
        parts.push(format!("{info} 提示"));
    }
    Some(format!("环境检测: {}", parts.join(" · ")))
}
