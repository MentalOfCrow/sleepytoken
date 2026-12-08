use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ideas::Candidate;
use crate::util;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub slug: String,
    pub title: String,
    pub kind: String,
    pub why: String,
    pub brief: String,
    pub repo: Option<PathBuf>,
    pub from: Vec<String>,
    pub dir: PathBuf,
    pub branch: Option<String>,
    pub status: Status,
    pub agents: Vec<String>,
    pub last_agent: Option<String>,
    pub runs: u32,
    pub failures: u32,
    pub note: String,
    #[serde(default)]
    pub limited_by: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pick {
    pub title: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    #[serde(default)]
    pub brief: Option<String>,
    #[serde(default)]
    pub candidates: Vec<Value>,
}

pub enum Phase {
    Grill,
    Build { continuing: bool },
}

impl Task {
    pub fn phase(&self) -> Phase {
        if !self.dir.join("SPEC.md").is_file() {
            Phase::Grill
        } else {
            Phase::Build {
                continuing: self.dir.join("NOTES.md").is_file(),
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.dir.join("DONE.md").is_file()
    }
}

pub fn parse_picks(output: &str) -> Vec<Pick> {
    let starts: Vec<usize> = output.match_indices('[').map(|(i, _)| i).collect();
    let ends: Vec<usize> = output.match_indices(']').map(|(i, _)| i).collect();
    for &start in &starts {
        for &end in ends.iter().rev() {
            if end <= start {
                break;
            }
            if let Ok(picks) = serde_json::from_str::<Vec<Pick>>(&output[start..=end])
                && !picks.is_empty()
            {
                return picks;
            }
        }
    }
    Vec::new()
}

pub fn from_pick(pick: &Pick, candidates: &[Candidate], night: &Path, taken: &[Task]) -> Task {
    let ids: Vec<usize> = pick
        .candidates
        .iter()
        .filter_map(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .map(|n| n as usize)
        .collect();
    let used: Vec<&Candidate> = candidates.iter().filter(|c| ids.contains(&c.id)).collect();
    let mut kind = pick.kind.clone().unwrap_or_else(|| "build".into());
    if !matches!(kind.as_str(), "build" | "research" | "fix") {
        kind = "build".into();
    }
    let repo = pick
        .repo
        .as_deref()
        .filter(|r| !r.is_empty() && *r != "null")
        .map(PathBuf::from)
        .filter(|r| {
            candidates
                .iter()
                .any(|c| c.repo.as_deref() == Some(r.as_path()))
        })
        .filter(|r| r.join(".git").exists());
    if kind == "fix" && repo.is_none() {
        kind = "build".into();
    }
    let mut from = Vec::new();
    for c in &used {
        for loc in &c.locations {
            if !from.contains(loc) {
                from.push(loc.clone());
            }
        }
    }
    let slug = unique_slug(&util::slug(&pick.title), taken);
    Task {
        dir: night.join(&slug),
        slug,
        title: util::cut(&pick.title, 80),
        kind,
        why: pick.why.clone().unwrap_or_default(),
        brief: pick.brief.clone().unwrap_or_default(),
        repo,
        from,
        branch: None,
        status: Status::Pending,
        agents: Vec::new(),
        last_agent: None,
        runs: 0,
        failures: 0,
        note: used
            .iter()
            .map(|c| format!("- \"{}\" ({})", c.text, c.locations.join(", ")))
            .collect::<Vec<_>>()
            .join("\n"),
        limited_by: Vec::new(),
    }
}

pub fn pinned(text: &str, why: &str, night: &Path, taken: &[Task]) -> Task {
    if let Some(rest) = text.strip_prefix("continue ") {
        let dir = util::expand(rest.trim());
        if dir.join("TASK.md").is_file() {
            let task_md = std::fs::read_to_string(dir.join("TASK.md")).unwrap_or_default();
            let title = task_md
                .lines()
                .find_map(|l| l.strip_prefix("# "))
                .unwrap_or(rest)
                .to_string();
            let kind = task_md
                .lines()
                .find_map(|l| l.strip_prefix("Kind: "))
                .unwrap_or("build")
                .to_string();
            let base = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Task {
                slug: unique_slug(&base, taken),
                title,
                kind,
                why: why.into(),
                brief: String::new(),
                repo: None,
                from: vec![util::tilde(&dir)],
                dir,
                branch: None,
                status: Status::Pending,
                agents: Vec::new(),
                last_agent: None,
                runs: 0,
                failures: 0,
                note: String::new(),
                limited_by: Vec::new(),
            };
        }
    }
    let lower = text.to_lowercase();
    let kind = if lower.starts_with("research") || lower.contains("look into") {
        "research"
    } else {
        "build"
    };
    let slug = unique_slug(&util::slug(text), taken);
    Task {
        dir: night.join(&slug),
        slug,
        title: util::cut(text, 80),
        kind: kind.into(),
        why: why.into(),
        brief: text.into(),
        repo: None,
        from: Vec::new(),
        branch: None,
        status: Status::Pending,
        agents: Vec::new(),
        last_agent: None,
        runs: 0,
        failures: 0,
        note: String::new(),
        limited_by: Vec::new(),
    }
}

fn unique_slug(base: &str, taken: &[Task]) -> String {
    let mut slug = base.to_string();
    let mut n = 2;
    while taken.iter().any(|t| t.slug == slug) {
        slug = format!("{base}-{n}");
        n += 1;
    }
    slug
}
