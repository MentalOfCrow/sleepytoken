use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;
use walkdir::WalkDir;

use super::{Item, lines_with_ideas};
use crate::config::Config;
use crate::util;

const DEFAULT_DIRS: &[&str] = &[
    "~/notes",
    "~/Notes",
    "~/Documents/notes",
    "~/Documents/Notes",
    "~/Obsidian",
    "~/Documents/Obsidian",
    "~/Library/Mobile Documents/iCloud~md~obsidian/Documents",
    "~/Documents/logseq",
    "~/logseq",
    "~/Library/Application Support/Claude/side-session-notes",
];

const REPO_NOTE_FILES: &[&str] = &[
    "TODO.md",
    "IDEAS.md",
    "ROADMAP.md",
    "BACKLOG.md",
    "NOTES.md",
    "PLAN.md",
];

fn note_dirs(cfg: &Config) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = cfg
        .sources
        .markdown
        .iter()
        .map(|d| util::expand(d))
        .collect();
    if cfg.sources.markdown.is_empty() {
        dirs.extend(DEFAULT_DIRS.iter().map(|d| util::expand(d)));
        if let Ok(projects) = std::fs::read_dir(util::home().join(".claude/projects")) {
            for p in projects.flatten() {
                dirs.push(p.path().join("memory"));
            }
        }
    }
    dirs.retain(|d| d.is_dir());
    dirs
}
