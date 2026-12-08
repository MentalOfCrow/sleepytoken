use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::ui;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub t: DateTime<Local>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub agent: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub task: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub msg: String,
}

pub struct Log {
    file: Mutex<Option<std::fs::File>>,
}

impl Log {
    pub fn open(path: &Path) -> Log {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok();
        Log {
            file: Mutex::new(file),
        }
    }

    pub fn emit(&self, kind: &str, agent: &str, task: &str, msg: &str) {
        let event = Event {
            t: Local::now(),
            kind: kind.into(),
            agent: agent.into(),
            task: task.into(),
            msg: msg.into(),
        };
        let mut guard = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = guard.as_mut()
            && let Ok(line) = serde_json::to_string(&event)
        {
            let _ = writeln!(f, "{line}");
        }
        let _ = write_event(&mut io::stdout().lock(), &event);
    }
}

pub fn read(path: &Path) -> Vec<Event> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn who(agent: &str) -> String {
    ui::bold(&format!("{agent:<8}"))
}

pub fn write_event(out: &mut impl Write, e: &Event) -> io::Result<()> {
    let msg = ui::shown(&e.msg);
    let at = ui::dim(&e.t.format("%H:%M").to_string());
    let task = ui::bold(&e.task);
    match e.kind.as_str() {
        "start" => {
            writeln!(out, "{}", ui::banner_line(env!("CARGO_PKG_VERSION")))?;
            writeln!(out, "{}", ui::dim(&msg))
        }
        "agent" => writeln!(out, "  {} {msg}", who(&e.agent)),
        "mined" | "note" => writeln!(out, "{} {msg}", ui::blue("▸")),
        "picked" => writeln!(out, "{} {task} {}", ui::green("✓ picked"), ui::dim(&msg)),
        "phase" => writeln!(
            out,
            "{at} {} {} {}",
            who(&e.agent),
            ui::blue(&format!("▸ {msg}")),
            task
        ),
        "made" => writeln!(
            out,
            "{at} {} {} {}",
            who(&e.agent),
            ui::green(&format!("✓ {msg}")),
            task
        ),
        "limit" => writeln!(
            out,
            "{at} {} {} {}",
            who(&e.agent),
            ui::moon("☾ hit its limit"),
            ui::dim(&format!("· {msg}"))
        ),
        "handoff" => writeln!(
            out,
            "{at} {} {} {}",
            who(&e.agent),
            ui::amber("→ takes over"),
            task
        ),
        "back" => writeln!(
            out,
            "{at} {} {}",
            who(&e.agent),
            ui::amber(&format!("☀ {msg}"))
        ),
        "saved" => writeln!(
            out,
            "{at} {} {} {} {}",
            who(&e.agent),
            ui::blue("⤓ saved"),
            task,
            ui::dim(&format!("· {msg}"))
        ),
        "done" => writeln!(out, "{at} {} {} {task}", who(&e.agent), ui::green("✓ DONE")),
        "fail" => writeln!(
            out,
            "{at} {} {} {} {}",
            who(&e.agent),
            ui::red("✗"),
            task,
            ui::dim(&msg)
        ),
        "retire" => writeln!(
            out,
            "{at} {} {}",
            who(&e.agent),
            ui::red(&format!("✗ {msg}"))
        ),
        "idle" => writeln!(out, "{at} {} {}", who(&e.agent), ui::dim(&msg)),
        "end" => {
            writeln!(out)?;
            writeln!(out, "{} {msg}", ui::moon("☀ good morning"))
        }
        _ => writeln!(out, "{at} {msg}"),
    }
}
