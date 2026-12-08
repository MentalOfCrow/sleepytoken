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
