use std::path::PathBuf;

use crate::config::{AgentOverride, Config};
use crate::util;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsageKind {
    Codex,
    Claude,
    None,
}

#[derive(Debug, Clone)]
pub struct SessionDir {
    pub dir: String,
    pub exts: Vec<String>,
    pub contains: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Agent {
    pub name: String,
    pub command: Vec<String>,
    pub limit_patterns: Vec<String>,
    pub sessions: Vec<SessionDir>,
    pub usage: UsageKind,
    pub path: Option<PathBuf>,
}

struct Builtin {
    name: &'static str,
    command: &'static [&'static str],
    limits: &'static [&'static str],
    sessions: &'static [(&'static str, &'static [&'static str], Option<&'static str>)],
    usage: UsageKind,
}

const BUILTINS: &[Builtin] = &[
    Builtin {
        name: "claude",
        command: &[
            "claude",
            "-p",
            "{prompt}",
            "--permission-mode",
            "acceptEdits",
            "--allowedTools",
            "Bash",
            "Read",
            "Edit",
            "Write",
            "Glob",
            "Grep",
            "WebSearch",
            "WebFetch",
            "TodoWrite",
            "--disallowedTools",
            "Bash(git push:*)",
            "Bash(gh:*)",
            "Bash(npm publish:*)",
            "Bash(cargo publish:*)",
        ],
        limits: &[r"(?i)claude ai usage limit", r"(?i)\d-hour limit"],
        sessions: &[("~/.claude/projects", &["jsonl"], None)],
        usage: UsageKind::Claude,
    },
    Builtin {
        name: "codex",
        command: &[
            "codex",
            "exec",
            "--sandbox",
            "workspace-write",
            "-c",
            "sandbox_workspace_write.network_access=true",
            "--skip-git-repo-check",
            "{prompt}",
        ],
        limits: &[r"(?i)you've hit your usage limit"],
        sessions: &[("~/.codex/sessions", &["jsonl", "zst"], None)],
        usage: UsageKind::Codex,
    },
    Builtin {
        name: "gemini",
        command: &["gemini", "--approval-mode", "yolo", "{prompt}"],
        limits: &[r"(?i)quota", r"(?i)RESOURCE_EXHAUSTED"],
        sessions: &[("~/.gemini/tmp", &["json"], Some("/chats/"))],
        usage: UsageKind::None,
    },
    Builtin {
        name: "grok",
        command: &["grok", "--prompt", "{prompt}"],
        limits: &[],
        sessions: &[("~/.grok", &["json", "jsonl"], None)],
        usage: UsageKind::None,
    },
    Builtin {
        name: "cursor",
        command: &[
            "cursor-agent",
            "-p",
            "--force",
            "--output-format",
            "text",
            "{prompt}",
        ],
        limits: &[],
        sessions: &[("~/.cursor/chats", &["json", "jsonl"], None)],
        usage: UsageKind::None,
    },
    Builtin {
        name: "copilot",
        command: &[
            "copilot",
            "-p",
            "{prompt}",
            "--allow-all-tools",
            "--deny-tool",
            "shell(git push)",
        ],
        limits: &[],
        sessions: &[
            ("~/.copilot/session-state", &["jsonl", "json"], None),
            ("~/.copilot/history-session-state", &["json"], None),
        ],
        usage: UsageKind::None,
    },
    Builtin {
        name: "opencode",
        command: &["opencode", "run", "{prompt}"],
        limits: &[],
        sessions: &[(
            "~/.local/share/opencode/storage",
            &["json"],
            Some("/message/"),
        )],
        usage: UsageKind::None,
    },
    Builtin {
        name: "qwen",
        command: &["qwen", "--yolo", "{prompt}"],
        limits: &[r"(?i)quota"],
        sessions: &[("~/.qwen/tmp", &["json"], Some("/chats/"))],
        usage: UsageKind::None,
    },
    Builtin {
        name: "droid",
        command: &["droid", "exec", "--auto", "high", "{prompt}"],
        limits: &[],
        sessions: &[("~/.factory/sessions", &["jsonl"], None)],
        usage: UsageKind::None,
    },
    Builtin {
        name: "amp",
        command: &["amp", "--dangerously-allow-all", "-x", "{prompt}"],
        limits: &[],
        sessions: &[],
        usage: UsageKind::None,
    },
    Builtin {
        name: "goose",
        command: &["goose", "run", "-t", "{prompt}"],
        limits: &[],
        sessions: &[("~/.local/share/goose/sessions", &["jsonl"], None)],
        usage: UsageKind::None,
    },
    Builtin {
        name: "crush",
        command: &["crush", "run", "{prompt}"],
        limits: &[],
        sessions: &[],
        usage: UsageKind::None,
    },
    Builtin {
        name: "aider",
        command: &[
            "aider",
            "--yes-always",
            "--no-auto-commits",
            "--message",
            "{prompt}",
        ],
        limits: &[],
        sessions: &[],
        usage: UsageKind::None,
    },
];
