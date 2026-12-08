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
