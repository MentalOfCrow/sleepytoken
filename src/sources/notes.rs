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

pub fn markdown(cfg: &Config, repos: &[PathBuf]) -> (Vec<Item>, usize) {
    let max_age = (cfg.days() * 8).max(60);
    let mut files: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    for dir in note_dirs(cfg) {
        for entry in WalkDir::new(&dir)
            .max_depth(6)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                let project = e.depth() > 0
                    && e.file_type().is_dir()
                    && [
                        "package.json",
                        "Cargo.toml",
                        "pyproject.toml",
                        "go.mod",
                        ".git",
                    ]
                    .iter()
                    .any(|m| e.path().join(m).exists());
                !(name.starts_with('.') && e.depth() > 0) && name != "node_modules" && !project
            })
            .flatten()
        {
            let p = entry.path();
            if p.extension().is_some_and(|e| e == "md") && util::modified_within(p, max_age) {
                files.push((p.to_path_buf(), None));
            }
        }
    }
    for repo in repos {
        for name in REPO_NOTE_FILES {
            let p = repo.join(name);
            if p.is_file() && util::modified_within(&p, max_age) {
                files.push((p, Some(repo.clone())));
            }
        }
    }
    files.sort();
    files.dedup_by(|a, b| a.0 == b.0);
    let mut items = Vec::new();
    for (path, repo) in &files {
        let Some(body) = util::read_text(path, 2 * 1024 * 1024) else {
            continue;
        };
        let when = util::mtime(path).unwrap_or_else(Local::now);
        items.extend(lines_with_ideas(
            &body,
            "markdown",
            &util::tilde(path),
            when,
            repo.clone(),
        ));
    }
    (items, files.len())
}
