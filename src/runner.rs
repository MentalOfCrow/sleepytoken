use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use chrono::{DateTime, Local};

use crate::agents::Agent;
use crate::limits::{self, Matcher};
use crate::util;

static STOP: AtomicBool = AtomicBool::new(false);

pub fn request_stop() {
    STOP.store(true, Ordering::SeqCst);
}

pub fn stopped() -> bool {
    STOP.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Ok,
    Limit(Option<DateTime<Local>>),
    Failed(String),
    Timeout,
}
