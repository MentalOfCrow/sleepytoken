use std::sync::OnceLock;

use chrono::{DateTime, Datelike, Duration, Local, NaiveTime, TimeZone};
use regex::Regex;

pub const COMMON_PATTERNS: &[&str] = &[
    r"(?i)usage limit",
    r"(?i)hit your (?:[\w-]+ ){0,3}limit",
    r"(?i)\blimit reached",
    r"(?i)rate[- ]limit(?:ed| exceeded| reached)",
    r"(?i)quota (?:exceeded|exhausted)",
    r"(?i)resource_exhausted",
    r"(?i)too many requests",
    r"(?i)out of (?:credits|tokens|usage)",
    r"(?i)(?:weekly|daily|monthly) limit",
    r"\b429\b",
];

pub struct Matcher {
    patterns: Vec<Regex>,
}

impl Matcher {
    pub fn new(extra: &[String]) -> Matcher {
        let mut patterns: Vec<Regex> = COMMON_PATTERNS
            .iter()
            .map(|p| Regex::new(p).expect("built-in pattern"))
            .collect();
        for p in extra {
            if let Ok(re) = Regex::new(p) {
                patterns.push(re);
            }
        }
        Matcher { patterns }
    }

    pub fn hit(&self, tail: &str, exit_ok: bool, total_len: u64) -> bool {
        if exit_ok && total_len > 4096 {
            return false;
        }
        let window = last_chars(tail, 3000);
        self.patterns.iter().any(|re| re.is_match(window))
    }
}

fn last_chars(text: &str, n: usize) -> &str {
    if text.len() <= n {
        return text;
    }
    let mut start = text.len() - n;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("built-in pattern"))
}
