use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Local};

use crate::night::AgentState;
use crate::tasks::{Status, Task};
use crate::util;

fn status_word(t: &Task) -> &'static str {
    match t.status {
        Status::Done => "done",
        Status::Failed => "gave up",
        _ if t.runs == 0 => "not started",
        _ if t.dir.join("SPEC.md").is_file() => "in progress",
        _ => "grilled halfway",
    }
}

fn excerpt(path: &Path, lines: usize) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let body: Vec<&str> = text.lines().take(lines).collect();
    Some(body.join("\n"))
}

pub fn write(
    night: &Path,
    tasks: &[Task],
    agents: &[AgentState],
    start: DateTime<Local>,
    end: DateTime<Local>,
) -> Result<String> {
    let done = tasks.iter().filter(|t| t.status == Status::Done).count();
    let progress = tasks
        .iter()
        .filter(|t| t.status == Status::Pending && t.runs > 0)
        .count();
    let runs: u32 = agents.iter().map(|a| a.runs).sum();
    let limits: u32 = agents.iter().map(|a| a.limits).sum();
    let mut s = format!(
        "# sleepytoken · night of {}\n\n{} → {} · {} agents · {runs} runs · {limits} limits hit · {done} done, {progress} in progress\n\n",
        start.format("%Y-%m-%d"),
        start.format("%H:%M"),
        end.format("%H:%M"),
        agents.len(),
    );
    s.push_str("## Agents\n\n| Agent | Runs | Minutes | Limits hit | At the end |\n|---|---|---|---|---|\n");
    for a in agents {
        let state = if a.retired {
            "stopped after failures".to_string()
        } else if let Some(u) = a.blocked_until.filter(|u| *u > end) {
            format!("at its limit until {}", u.format("%H:%M"))
        } else {
            "had budget left".to_string()
        };
        s.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            a.agent.name, a.runs, a.minutes, a.limits, state
        ));
    }
    s.push_str("\n## Work\n");
    for (n, t) in tasks.iter().enumerate() {
        s.push_str(&format!(
            "\n### {}. {} ({})\n\n",
            n + 1,
            t.title,
            status_word(t)
        ));
        if !t.why.is_empty() {
            s.push_str(&format!("- Why: {}\n", t.why));
        }
        if !t.from.is_empty() {
            s.push_str(&format!("- Came from: {}\n", t.from.join(", ")));
        }
        s.push_str(&format!("- Folder: `{}`\n", util::tilde(&t.dir)));
        if let (Some(b), Some(repo)) = (&t.branch, &t.repo) {
            s.push_str(&format!(
                "- Branch: `{b}` in `{}` (local only, nothing pushed)\n",
                util::tilde(repo)
            ));
        }
        if !t.agents.is_empty() {
            s.push_str(&format!(
                "- Worked on by: {} ({} runs)\n",
                t.agents.join(", "),
                t.runs
            ));
        }
        let summary =
            excerpt(&t.dir.join("DONE.md"), 20).or_else(|| excerpt(&t.dir.join("NOTES.md"), 12));
        if let Some(sum) = summary {
            s.push('\n');
            for line in sum.lines() {
                s.push_str(&format!("> {line}\n"));
            }
        }
        s.push('\n');
        match (&t.branch, &t.repo) {
            (Some(b), Some(repo)) => s.push_str(&format!(
                "Keep: `git -C {repo} log {b}` and merge it yourself · Continue: `sleepytoken pin \"continue {dir}\"` · Discard: `git -C {repo} worktree remove {dir} && git -C {repo} branch -D {b}`\n",
                repo = util::tilde(repo),
                dir = util::tilde(&t.dir),
            )),
            _ => s.push_str(&format!(
                "Keep: it is already in the folder · Continue: `sleepytoken pin \"continue {dir}\"` · Discard: delete `{dir}`\n",
                dir = util::tilde(&t.dir),
            )),
        }
    }
    let path = night.join("REPORT.md");
    std::fs::write(&path, s)?;
    Ok(format!(
        "{done} done, {progress} in progress, {runs} runs, {limits} limits hit · {}",
        util::tilde(&path)
    ))
}
