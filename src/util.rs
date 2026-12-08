use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local};

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

pub fn expand(path: &str) -> PathBuf {
    if path == "~" {
        return home();
    }
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(path),
    }
}

pub fn tilde(path: &Path) -> String {
    let home = home();
    match path.strip_prefix(&home) {
        Ok(rest) if !home.as_os_str().is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

pub fn state_dir() -> PathBuf {
    match std::env::var_os("SLEEPYTOKEN_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => home().join(".sleepytoken"),
    }
}

pub fn which(bin: &str) -> Option<PathBuf> {
    let candidate = Path::new(bin);
    if candidate.components().count() > 1 {
        return candidate.is_file().then(|| candidate.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let full = dir.join(bin);
        if full.is_file() {
            return Some(full);
        }
        if cfg!(windows) {
            for ext in ["exe", "cmd", "bat"] {
                let with = full.with_extension(ext);
                if with.is_file() {
                    return Some(with);
                }
            }
        }
    }
    None
}

pub fn mtime(path: &Path) -> Option<DateTime<Local>> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(DateTime::<Local>::from(modified))
}

pub fn age_days(when: DateTime<Local>) -> f64 {
    (Local::now() - when).num_seconds().max(0) as f64 / 86_400.0
}

pub fn modified_within(path: &Path, days: u32) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| {
            SystemTime::now()
                .duration_since(t)
                .map(|d| d.as_secs() <= u64::from(days) * 86_400)
                .unwrap_or(true)
        })
        .unwrap_or(false)
}
