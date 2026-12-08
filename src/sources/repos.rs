use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use chrono::Local;

use super::Item;
use crate::config::Config;
use crate::ideas;
use crate::util;

const DEFAULT_ROOTS: &[&str] = &[
    "~/Desktop",
    "~/code",
    "~/Code",
    "~/dev",
    "~/Developer",
    "~/projects",
    "~/Projects",
    "~/src",
    "~/work",
    "~/repos",
    "~/git",
];

pub fn discover(cfg: &Config) -> Vec<PathBuf> {
    let roots: Vec<PathBuf> = if cfg.sources.repos.is_empty() {
        DEFAULT_ROOTS.iter().map(|r| util::expand(r)).collect()
    } else {
        cfg.sources.repos.iter().map(|r| util::expand(r)).collect()
    };
    let mut out = Vec::new();
    for root in roots {
        if root.join(".git").exists() {
            out.push(root.clone());
        }
        let Ok(level1) = std::fs::read_dir(&root) else {
            continue;
        };
        for a in level1.flatten() {
            let a = a.path();
            if !a.is_dir()
                || a.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            {
                continue;
            }
            if a.join(".git").exists() {
                out.push(a);
                continue;
            }
            let Ok(level2) = std::fs::read_dir(&a) else {
                continue;
            };
            for b in level2.flatten() {
                let b = b.path();
                if b.is_dir() && b.join(".git").exists() {
                    out.push(b);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out.truncate(300);
    out
}

fn active(repo: &Path, days: u32) -> bool {
    let git = repo.join(".git");
    ["index", "HEAD", "FETCH_HEAD"]
        .iter()
        .any(|f| util::modified_within(&git.join(f), days))
}

fn mine(repo: &Path, days: u32) -> bool {
    let email = util::run_capture(
        Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["config", "user.email"]),
        Duration::from_secs(5),
    )
    .map(|o| o.stdout.trim().to_string())
    .unwrap_or_default();
    if email.is_empty() {
        return false;
    }
    util::run_capture(
        Command::new("git").arg("-C").arg(repo).args([
            "log",
            "-1",
            "--format=%h",
            &format!("--since={days}.days"),
            &format!("--author={email}"),
        ]),
        Duration::from_secs(10),
    )
    .is_some_and(|o| o.ok && !o.stdout.trim().is_empty())
}
