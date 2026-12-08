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

pub fn lines_with_ideas(
    body: &str,
    source: &str,
    location: &str,
    when: DateTime<Local>,
    repo: Option<PathBuf>,
) -> Vec<Item> {
    let mut out = Vec::new();
    let lines: Vec<&str> = body.lines().collect();
    let mut heading = String::new();
    let mut in_code = false;
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || line.is_empty() {
            continue;
        }
        if let Some(h) = line.strip_prefix('#') {
            heading = h.trim_start_matches('#').trim().to_string();
            continue;
        }
        let unchecked = line
            .strip_prefix("- [ ]")
            .or_else(|| line.strip_prefix("* [ ]"))
            .map(str::trim);
        let checked = ["- [x]", "- [X]", "* [x]", "* [X]"]
            .iter()
            .any(|p| line.starts_with(p));
        let list_item = !checked && (line.starts_with("- ") || line.starts_with("* "));
        let weight = match unchecked {
            Some(rest) if rest.len() >= 8 => 3.0,
            Some(_) => 0.0,
            None if ideas::starts_like_idea(line) => 2.5,
            None if list_item && ideas::idea_heading(&heading) && line.len() >= 12 => 2.5,
            None => 0.0,
        };
        if weight < 1.0 {
            continue;
        }
        let mut text = String::new();
        if !heading.is_empty() {
            text.push_str(&format!("(under \"{heading}\") "));
        }
        text.push_str(unchecked.unwrap_or(line));
        for next in lines.iter().skip(i + 1).take(2) {
            let next = next.trim();
            if next.is_empty()
                || next.starts_with('#')
                || next.starts_with("- ")
                || next.starts_with("* ")
                || ideas::starts_like_idea(next)
            {
                break;
            }
            text.push(' ');
            text.push_str(next);
        }
        out.push(Item {
            source: source.to_string(),
            location: format!("{location}:{}", i + 1),
            text: crate::util::cut(&text, 500),
            when,
            repo: repo.clone(),
            weight,
            ended_with: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_unchecked_boxes_and_marker_lines() {
        let body = "# Plans\n- [ ] Write a Grok adapter for the night runner\n- [x] done thing that is long\nplain line we should do later in prose\nIdea: a menu bar app that shows tokens left\n```\n// TODO inside code is skipped\n```\n## Next steps\n- record the demo gif at night\n";
        let items = lines_with_ideas(body, "markdown", "notes.md", Local::now(), None);
        assert_eq!(items.len(), 3);
        assert!(items[2].text.contains("demo gif"));
        assert!(items[0].text.contains("Grok adapter"));
        assert!(items[0].text.contains("under \"Plans\""));
        assert_eq!(items[0].location, "notes.md:2");
        assert!(items[1].text.contains("menu bar"));
    }
}
