use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::agents::Agent;
use crate::config::Config;
use crate::ideas;

pub mod notes;
pub mod repos;
pub mod sessions;
pub mod trackers;

#[derive(Debug, Clone)]
pub struct Item {
    pub source: String,
    pub location: String,
    pub text: String,
    pub when: DateTime<Local>,
    pub repo: Option<PathBuf>,
    pub weight: f64,
    pub ended_with: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SourceReport {
    pub name: String,
    pub items: usize,
    pub note: String,
}

pub fn collect(cfg: &Config, agents: &[Agent]) -> (Vec<Item>, Vec<SourceReport>) {
    let mut items = Vec::new();
    let mut reports = Vec::new();
    let mut add = |name: &str, found: Vec<Item>, note: String| {
        reports.push(SourceReport {
            name: name.to_string(),
            items: found.len(),
            note,
        });
        items.extend(found);
    };

    for agent in agents {
        if agent.sessions.is_empty() || !cfg.source_on(&agent.name) {
            continue;
        }
        let (found, files) = sessions::read_agent(agent, cfg.days(), &cfg.out_dir());
        if files > 0 {
            add(
                &format!("{} sessions", agent.name),
                found,
                format!("{files} files"),
            );
        }
    }

    let repo_list = repos::discover(cfg);
    if cfg.source_on("markdown") {
        let (found, files) = notes::markdown(cfg, &repo_list);
        if files > 0 {
            add("markdown notes", found, format!("{files} files"));
        }
    }
    if cfg.source_on("bear")
        && let Some((found, n)) = notes::bear()
    {
        add("Bear", found, format!("{n} notes"));
    }
    if cfg.source_on("apple-notes")
        && let Some((found, n)) = notes::apple_notes()
    {
        add("Apple Notes", found, format!("{n} notes"));
    }
    if cfg.source_on("repos") && !repo_list.is_empty() {
        let found = repos::todos(&repo_list, cfg.days());
        add("TODO comments", found, format!("{} repos", repo_list.len()));
        let (found, n) = repos::aider(&repo_list, cfg.days());
        if n > 0 {
            add("aider history", found, format!("{n} repos"));
        }
    }
    if cfg.source_on("github")
        && let Some(found) = trackers::github(&repo_list)
    {
        add("GitHub issues", found, "assigned or opened by you".into());
    }
    if cfg.source_on("notion")
        && let Some(found) = trackers::notion()
    {
        add("Notion", found, "recent pages".into());
    }
    if cfg.source_on("linear")
        && let Some(found) = trackers::linear()
    {
        add("Linear", found, "assigned to you".into());
    }
    if cfg.source_on("jira")
        && let Some(found) = trackers::jira()
    {
        add("Jira", found, "assigned to you".into());
    }
    (items, reports)
}

pub fn git_root(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if d.join(".git").exists() {
            return Some(d.to_path_buf());
        }
        dir = d.parent();
    }
    None
}
