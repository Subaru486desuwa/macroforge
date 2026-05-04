use crate::event::Macro;
use anyhow::{Context, Result, anyhow};
use std::fs;
use std::path::{Path, PathBuf};

pub fn macros_dir() -> Result<PathBuf> {
    let base = dirs::config_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| anyhow!("no config/home directory available"))?;
    let dir = base.join("macroforge").join("macros");
    fs::create_dir_all(&dir)
        .with_context(|| format!("creating macros dir {}", dir.display()))?;
    Ok(dir)
}

pub fn save_macro(m: &Macro) -> Result<PathBuf> {
    let dir = macros_dir()?;
    let mut name = sanitize_filename(&m.name);
    if name.is_empty() {
        name = format!("macro_{}", chrono::Local::now().format("%Y%m%d_%H%M%S"));
    }
    let path = unique_path(&dir, &name);
    let json = serde_json::to_string_pretty(m).context("serializing macro")?;
    fs::write(&path, json).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let primary = dir.join(format!("{name}.json"));
    if !primary.exists() {
        return primary;
    }
    for i in 1..10_000 {
        let candidate = dir.join(format!("{name}_{i}.json"));
        if !candidate.exists() {
            return candidate;
        }
    }
    primary
}

pub fn load_macro(path: &Path) -> Result<Macro> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    let m: Macro = serde_json::from_str(&raw)
        .with_context(|| format!("parsing {}", path.display()))?;
    Ok(m)
}

pub fn list_macros() -> Result<Vec<PathBuf>> {
    let dir = macros_dir()?;
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("json") {
                out.push(p);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn sanitize_filename(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}
