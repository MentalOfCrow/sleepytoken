use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::util;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub wake: Option<String>,
    pub out: Option<String>,
    pub days: Option<u32>,
    pub max_tasks: Option<usize>,
    pub first_pick: Option<usize>,
    pub picker: Option<String>,
    pub run_minutes: Option<u64>,
    pub retry_minutes: Option<u64>,
    pub save_at_percent: Option<f64>,
    pub sources: Sources,
    pub agents: BTreeMap<String, AgentOverride>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sources {
    pub only: Option<Vec<String>>,
    pub skip: Vec<String>,
    pub markdown: Vec<String>,
    pub repos: Vec<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentOverride {
    pub enabled: Option<bool>,
    pub command: Option<Vec<String>>,
    pub limit_patterns: Option<Vec<String>>,
    pub sessions: Option<Vec<String>>,
}

impl Config {
    pub fn load(explicit: Option<&Path>) -> Result<Config> {
        let path = match explicit {
            Some(p) => p.to_path_buf(),
            None => util::state_dir().join("config.toml"),
        };
        if !path.exists() {
            if explicit.is_some() {
                anyhow::bail!("no config at {}", path.display());
            }
            return Ok(Config::default());
        }
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn out_dir(&self) -> PathBuf {
        util::expand(self.out.as_deref().unwrap_or("~/sleepytoken"))
    }

    pub fn days(&self) -> u32 {
        self.days.unwrap_or(21)
    }

    pub fn source_on(&self, name: &str) -> bool {
        if self.sources.skip.iter().any(|s| s == name) {
            return false;
        }
        match &self.sources.only {
            Some(only) => only.iter().any(|s| s == name),
            None => true,
        }
    }
}
