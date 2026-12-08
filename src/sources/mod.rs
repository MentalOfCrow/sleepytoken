use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::agents::Agent;
use crate::config::Config;
use crate::ideas;

pub mod notes;
pub mod repos;
pub mod sessions;
pub mod trackers;

#[derive(Debug, Clone)]
pub struct Item {
    pub source: String,
    pub location: String,
    pub text: String,
    pub when: DateTime<Local>,
    pub repo: Option<PathBuf>,
    pub weight: f64,
    pub ended_with: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SourceReport {
    pub name: String,
    pub items: usize,
    pub note: String,
}
