use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Result, bail};
use chrono::{DateTime, Local};

use crate::agents::{self, Agent};
use crate::config::Config;
use crate::events::Log;
use crate::ideas::{self, Candidate};
use crate::limits::Matcher;
use crate::prompts;
use crate::report;
use crate::runner::{self, Outcome};
use crate::sources;
use crate::tasks::{self, Phase, Status, Task};
use crate::ui;
use crate::usage::{self, Usage};
use crate::util;

pub struct Options {
    pub prompt: Option<String>,
    pub wake: DateTime<Local>,
    pub only_agents: Option<Vec<String>>,
    pub dry_run: bool,
    pub out: PathBuf,
    pub max_tasks: usize,
    pub first_pick: usize,
    pub run_minutes: u64,
    pub retry_minutes: u64,
    pub picker: Option<String>,
    pub save_at: f64,
}

pub struct AgentState {
    pub agent: Agent,
    pub usage: Usage,
    pub blocked_until: Option<DateTime<Local>>,
    pub runs: u32,
    pub limits: u32,
    pub failures_in_row: u32,
    pub retired: bool,
    pub minutes: i64,
}

struct Shared {
    tasks: Vec<Task>,
    agents: Vec<AgentState>,
    candidates: Vec<Candidate>,
    refilling: bool,
    no_more_ideas: bool,
    start: DateTime<Local>,
}

fn refresh_report(shared: &Mutex<Shared>, night: &Path) {
    let s = shared.lock().unwrap_or_else(|e| e.into_inner());
    save(night, &s.tasks);
    let _ = report::write(night, &s.tasks, &s.agents, s.start, Local::now());
}
