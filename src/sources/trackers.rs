use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use chrono::{DateTime, Local};
use serde_json::{Value, json};

use super::Item;
use crate::util;

fn parse_time(v: Option<&Value>) -> DateTime<Local> {
    v.and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Local))
        .unwrap_or_else(Local::now)
}

pub fn github(repos: &[PathBuf]) -> Option<Vec<Item>> {
    util::which("gh")?;
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (flag, weight) in [("--assignee=@me", 2.0), ("--author=@me", 1.5)] {
        let Some(out) = util::run_capture(
            Command::new("gh").args([
                "search",
                "issues",
                flag,
                "--state=open",
                "--limit=40",
                "--json=title,url,repository,body,updatedAt",
            ]),
            Duration::from_secs(30),
        ) else {
            continue;
        };
        if !out.ok {
            continue;
        }
        let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(&out.stdout) else {
            continue;
        };
        for row in rows {
            let url = row
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if !seen.insert(url.clone()) {
                continue;
            }
            let title = row.get("title").and_then(Value::as_str).unwrap_or_default();
            let body = row.get("body").and_then(Value::as_str).unwrap_or_default();
            let repo_name = row
                .pointer("/repository/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let local = repos
                .iter()
                .find(|r| {
                    r.file_name()
                        .is_some_and(|n| n.to_string_lossy() == repo_name)
                })
                .cloned();
            items.push(Item {
                source: "GitHub issue".into(),
                location: url,
                text: util::cut(&format!("{title}. {body}"), 500),
                when: parse_time(row.get("updatedAt")),
                repo: local,
                weight,
                ended_with: None,
            });
        }
    }
    Some(items)
}
