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
