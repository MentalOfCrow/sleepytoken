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

pub fn run(cfg: &Config, opts: Options) -> Result<()> {
    let start = Local::now();
    if opts.wake <= start {
        bail!("the wake time has already passed");
    }
    let date = start.format("%Y-%m-%d").to_string();
    let night = night_dir(&opts.out, &date);
    std::fs::create_dir_all(&night)?;
    let log = Log::open(&night.join("events.jsonl"));
    log.emit(
        "start",
        "",
        "",
        &format!(
            "until {} · results in {} · Ctrl-C stops and still writes the report",
            opts.wake.format("%a %H:%M"),
            util::tilde(&night)
        ),
    );

    let every = agents::all(cfg);
    let mut runnable: Vec<Agent> = every.iter().filter(|a| a.path.is_some()).cloned().collect();
    if let Some(only) = &opts.only_agents {
        runnable.retain(|a| only.contains(&a.name));
    }
    if runnable.is_empty() {
        bail!(
            "no coding agent found on PATH (looked for {})",
            every
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let mut states: Vec<AgentState> = runnable
        .into_iter()
        .map(|agent| {
            let usage = usage::read(&agent);
            AgentState {
                blocked_until: usage.blocked_until.filter(|u| *u > start),
                agent,
                usage,
                runs: 0,
                limits: 0,
                failures_in_row: 0,
                retired: false,
                minutes: 0,
            }
        })
        .collect();
    for s in &states {
        log.emit("agent", &s.agent.name, "", &usage_line(&s.agent, &s.usage));
    }
    keep_awake();

    let (items, reports) = sources::collect(cfg, &every);
    let snippets = items.len();
    let candidates = ideas::rank(items, 60);
    let source_names: Vec<String> = reports
        .iter()
        .filter(|r| r.items > 0)
        .map(|r| r.name.clone())
        .collect();
    log.emit(
        "mined",
        "",
        "",
        &format!(
            "read {} sources ({}) · {snippets} snippets → {} ideas",
            source_names.len(),
            source_names.join(", "),
            candidates.len()
        ),
    );

    let mut task_list: Vec<Task> = Vec::new();
    if let Some(prompt) = &opts.prompt {
        let t = tasks::pinned(
            prompt,
            "You asked for this before going to sleep.",
            &night,
            &task_list,
        );
        task_list.push(t);
    }
    if !opts.dry_run {
        for pin in take_queue() {
            let t = tasks::pinned(
                &pin,
                "You pinned this with `sleepytoken pin`.",
                &night,
                &task_list,
            );
            task_list.push(t);
        }
    }

    if opts.dry_run {
        println!();
        println!(
            "{}",
            ui::bold("Top ideas tonight (dry run, no agent was started):")
        );
        for c in candidates.iter().take(10) {
            println!(
                "  {} {} {}",
                ui::moon(&format!("{:>2}.", c.id)),
                util::cut(&c.text, 90),
                ui::dim(&format!("· {} ×{}", c.sources.join(", "), c.mentions))
            );
        }
        let _ = std::fs::remove_dir_all(&night);
        return Ok(());
    }

    let want = opts
        .first_pick
        .min(opts.max_tasks)
        .saturating_sub(task_list.len());
    if want > 0 && !candidates.is_empty() {
        let order = picker_order(&states, opts.picker.as_deref());
        let mut picked = false;
        for i in order {
            if states[i].blocked_until.is_some() {
                continue;
            }
            log.emit(
                "note",
                "",
                "",
                &format!(
                    "{} is reading the ideas and choosing tonight's work",
                    states[i].agent.name
                ),
            );
            match pick(
                &states[i].agent,
                &candidates,
                want,
                &task_list,
                &night,
                opts.wake,
            ) {
                Ok(picks) => {
                    states[i].runs += 1;
                    for p in &picks {
                        let t = tasks::from_pick(p, &candidates, &night, &task_list);
                        task_list.push(t);
                    }
                    picked = !picks.is_empty();
                    break;
                }
                Err(Outcome::Limit(reset)) => {
                    let until = reset.filter(|r| *r > Local::now()).unwrap_or_else(|| {
                        Local::now() + chrono::Duration::minutes(opts.retry_minutes as i64)
                    });
                    states[i].limits += 1;
                    states[i].blocked_until = Some(until);
                    log.emit(
                        "limit",
                        &states[i].agent.name,
                        "",
                        &format!("back at {}", until.format("%H:%M")),
                    );
                }
                Err(other) => {
                    log.emit(
                        "fail",
                        &states[i].agent.name,
                        "",
                        &format!("could not pick: {other:?}"),
                    );
                }
            }
        }
        if !picked {
            log.emit(
                "note",
                "",
                "",
                "no agent could pick, so tonight runs the top ideas as ranked",
            );
            for c in candidates.iter().take(want) {
                let pick = tasks::Pick {
                    title: util::cut(&c.text, 60),
                    kind: Some(if c.repo.is_some() { "fix" } else { "build" }.into()),
                    repo: c.repo.as_ref().map(|r| r.display().to_string()),
                    why: Some(format!(
                        "Came up {} time(s), last on {}.",
                        c.mentions, c.last_seen
                    )),
                    brief: Some(c.text.clone()),
                    candidates: vec![serde_json::Value::from(c.id)],
                };
                let t = tasks::from_pick(&pick, &candidates, &night, &task_list);
                task_list.push(t);
            }
        }
    }

    for t in &mut task_list {
        tasks::prepare(t, &date)?;
        let detail = if t.kind == "fix" {
            format!("· fix on branch {}", t.branch.as_deref().unwrap_or("?"))
        } else {
            format!("· {} · {}", t.kind, util::cut(&t.why, 90))
        };
        log.emit("picked", "", &t.slug, &detail);
    }
    if task_list.is_empty() {
        log.emit(
            "end",
            "",
            "",
            "nothing to work on tonight. Pin something with `sleepytoken pin \"...\"`.",
        );
        return Ok(());
    }

    let shared = Mutex::new(Shared {
        tasks: task_list,
        agents: states,
        candidates,
        refilling: false,
        no_more_ideas: false,
        start,
    });
    let _ = ctrlc::set_handler(runner::request_stop);
    let count = shared.lock().map(|s| s.agents.len()).unwrap_or(0);
    std::thread::scope(|scope| {
        for i in 0..count {
            let shared = &shared;
            let log = &log;
            let opts = &opts;
            let night = night.as_path();
            let date = date.as_str();
            scope.spawn(move || worker(i, shared, log, opts, night, date));
        }
    });

    let shared = shared.into_inner().unwrap_or_else(|e| e.into_inner());
    save(&night, &shared.tasks);
    let summary = report::write(&night, &shared.tasks, &shared.agents, start, Local::now())?;
    log.emit("end", "", "", &summary);
    Ok(())
}

fn picker_order(states: &[AgentState], picker: Option<&str>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..states.len()).collect();
    order.sort_by_key(|&i| {
        let name = states[i].agent.name.as_str();
        let chosen = picker == Some(name);
        let left = states[i].usage.left_percent.unwrap_or(50.0);
        let pref = PREFERENCE
            .iter()
            .position(|p| *p == name)
            .unwrap_or(PREFERENCE.len());
        (!chosen, -(left as i64), pref)
    });
    order
}

fn pick(
    agent: &Agent,
    candidates: &[Candidate],
    count: usize,
    taken: &[Task],
    night: &Path,
    wake: DateTime<Local>,
) -> std::result::Result<Vec<tasks::Pick>, Outcome> {
    let dir = night.join(".picker");
    std::fs::create_dir_all(&dir).map_err(|e| Outcome::Failed(e.to_string()))?;
    let titles: Vec<String> = taken.iter().map(|t| t.title.clone()).collect();
    let prompt = prompts::pick(candidates, count, &titles);
    let n = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0);
    let log = dir.join(format!("{:02}-{}.log", n + 1, agent.name));
    let deadline = (Local::now() + chrono::Duration::minutes(20)).min(wake);
    let matcher = Matcher::new(&agent.limit_patterns);
    match runner::invoke(agent, &matcher, &prompt, &dir, &log, deadline, &mut || {}) {
        Outcome::Ok => {
            let text = std::fs::read_to_string(&log).unwrap_or_default();
            let picks = tasks::parse_picks(&text);
            if picks.is_empty() {
                Err(Outcome::Failed("the reply had no JSON list".into()))
            } else {
                let mut fresh: Vec<tasks::Pick> = Vec::new();
                for p in picks {
                    let dup = taken
                        .iter()
                        .any(|t| t.title.eq_ignore_ascii_case(&util::cut(&p.title, 80)))
                        || fresh.iter().any(|f| f.title.eq_ignore_ascii_case(&p.title));
                    if !dup {
                        fresh.push(p);
                    }
                }
                Ok(fresh.into_iter().take(count).collect())
            }
        }
        other => Err(other),
    }
}

fn save(night: &Path, tasks: &[Task]) {
    if let Ok(text) = serde_json::to_string_pretty(tasks) {
        let _ = std::fs::write(night.join("tasks.json"), text);
    }
}

fn choose(tasks: &[Task], me: &str, others_ready: bool) -> Option<usize> {
    let open = |t: &&Task| {
        t.status == Status::Pending && !(others_ready && t.limited_by.iter().any(|a| a == me))
    };
    let mine = tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| open(t) && t.last_agent.as_deref() == Some(me))
        .map(|(i, _)| i)
        .next();
    mine.or_else(|| {
        tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| open(t))
            .min_by_key(|(_, t)| t.runs)
            .map(|(i, _)| i)
    })
}
