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

const PREFERENCE: &[&str] = &["claude", "codex", "gemini", "cursor", "copilot", "grok"];

pub fn usage_line(agent: &Agent, usage: &Usage) -> String {
    let now = Local::now();
    if let Some(until) = usage.blocked_until.filter(|u| *u > now) {
        return format!(
            "{} {}",
            ui::bar(Some(0.0), 12),
            ui::moon(&format!("at its limit until {}", until.format("%H:%M")))
        );
    }
    match usage.left_percent {
        Some(left) => {
            let mut s = format!("{} {:>3.0}% left", ui::bar(Some(left), 12), left);
            if let Some(r) = usage.resets_at {
                s.push_str(&ui::dim(&format!(" · resets {}", r.format("%H:%M"))));
            }
            if let Some(w) = usage.weekly_left_percent {
                s.push_str(&ui::dim(&format!(" · week {w:.0}% left")));
            }
            s
        }
        None => format!(
            "{} {}",
            ui::dim("············"),
            ui::dim(&format!(
                "no usage report · runs until {} says stop",
                agent.name
            ))
        ),
    }
}

fn night_dir(out: &Path, date: &str) -> PathBuf {
    let mut dir = out.join(date);
    let mut n = 2;
    while dir.join("events.jsonl").exists() {
        dir = out.join(format!("{date}-{n}"));
        n += 1;
    }
    dir
}

fn keep_awake() {
    if cfg!(target_os = "macos") && util::which("caffeinate").is_some() {
        let _ = Command::new("caffeinate")
            .args(["-i", "-w", &std::process::id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn sleep_until(when: DateTime<Local>) {
    while Local::now() < when && !runner::stopped() {
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub fn queue_path() -> PathBuf {
    util::state_dir().join("queue.md")
}

pub fn take_queue() -> Vec<String> {
    let path = queue_path();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let items: Vec<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- ").map(str::trim))
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    if !items.is_empty() {
        let _ = std::fs::write(&path, "");
    }
    items
}
