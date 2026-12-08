use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde_json::Value;
use walkdir::WalkDir;

use super::{Item, git_root};
use crate::agents::Agent;
use crate::ideas;
use crate::util;

#[derive(Debug, Default)]
pub struct Session {
    pub scripted: bool,
    pub users: Vec<String>,
    pub last_assistant: Option<String>,
    pub cwd: Option<PathBuf>,
}

#[derive(PartialEq)]
enum Role {
    User,
    Assistant,
}

pub fn read_agent(agent: &Agent, days: u32, skip_under: &Path) -> (Vec<Item>, usize) {
    let mut items = Vec::new();
    let mut files = 0;
    for dir in &agent.sessions {
        let root = util::expand(&dir.dir);
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(&root).max_depth(7).into_iter().flatten() {
            let path = entry.path();
            let ext_ok = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| dir.exts.iter().any(|x| x == e));
            if !ext_ok || !entry.file_type().is_file() {
                continue;
            }
            let shown = path.to_string_lossy();
            if shown.contains("/subagents/") {
                continue;
            }
            if let Some(needle) = &dir.contains
                && !shown.contains(needle.as_str())
            {
                continue;
            }
            if !util::modified_within(path, days) {
                continue;
            }
            let Some(session) = read_file(path) else {
                continue;
            };
            if session
                .cwd
                .as_deref()
                .is_some_and(|c| c.starts_with(skip_under))
            {
                continue;
            }
            files += 1;
            let when = util::mtime(path).unwrap_or_else(Local::now);
            items.extend(session_items(&agent.name, path, when, session));
        }
    }
    (items, files)
}

fn session_items(agent: &str, path: &Path, when: DateTime<Local>, s: Session) -> Vec<Item> {
    let repo = s.cwd.as_deref().and_then(git_root);
    let source = format!("{agent} session");
    let location = util::tilde(path);
    let mut out = Vec::new();
    let mut first = true;
    for text in s.users {
        let weight = ideas::marker_weight(&text);
        if first {
            out.push(Item {
                source: source.clone(),
                location: location.clone(),
                text: util::cut(&text, 600),
                when,
                repo: repo.clone(),
                weight: weight.max(1.0),
                ended_with: s.last_assistant.as_deref().map(|t| util::cut(t, 240)),
            });
            first = false;
        } else if weight >= 2.0 && text.chars().count() >= 40 {
            out.push(Item {
                source: source.clone(),
                location: location.clone(),
                text: util::cut(&text, 600),
                when,
                repo: repo.clone(),
                weight,
                ended_with: None,
            });
        }
    }
    out
}
