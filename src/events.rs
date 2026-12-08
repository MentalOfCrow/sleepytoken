use std::io::Write;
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
        show(&event);
    }
}
