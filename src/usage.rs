use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;
use walkdir::WalkDir;

use crate::agents::{Agent, UsageKind};
use crate::limits;
use crate::util;

#[derive(Debug, Clone, Default)]
pub struct Usage {
    pub left_percent: Option<f64>,
    pub resets_at: Option<DateTime<Local>>,
    pub weekly_left_percent: Option<f64>,
    pub blocked_until: Option<DateTime<Local>>,
    pub note: Option<String>,
}

pub fn read(agent: &Agent) -> Usage {
    match agent.usage {
        UsageKind::Codex => codex(agent),
        UsageKind::Claude => claude(agent),
        UsageKind::None => Usage::default(),
    }
}

fn newest_files(agent: &Agent, count: usize, days: u32) -> Vec<PathBuf> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for dir in &agent.sessions {
        let root = util::expand(&dir.dir);
        for entry in WalkDir::new(&root).max_depth(6).into_iter().flatten() {
            let path = entry.path();
            let ext_ok = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| dir.exts.iter().any(|x| x == e));
            if !ext_ok || !util::modified_within(path, days) {
                continue;
            }
            if let Ok(t) = std::fs::metadata(path).and_then(|m| m.modified()) {
                files.push((t, path.to_path_buf()));
            }
        }
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.into_iter().take(count).map(|(_, p)| p).collect()
}
