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

pub fn parse_reset(text: &str, now: DateTime<Local>) -> Option<DateTime<Local>> {
    let text = last_chars(text, 3000);
    static EPOCH: OnceLock<Regex> = OnceLock::new();
    static IN: OnceLock<Regex> = OnceLock::new();
    static PART: OnceLock<Regex> = OnceLock::new();
    static CLOCK: OnceLock<Regex> = OnceLock::new();

    let epoch = re(&EPOCH, r#"(?:\||resets?_at"?\s*[:=]\s*)(\d{10})\b"#);
    if let Some(c) = epoch.captures_iter(text).last() {
        let secs: i64 = c[1].parse().ok()?;
        return Local.timestamp_opt(secs, 0).single();
    }

    let within = re(
        &IN,
        r"(?i)(?:try again in|resets? in|available in|retry in|wait)\s+((?:\d+\s*(?:days?|d|hours?|hrs?|h|minutes?|mins?|m|seconds?|secs?|s)\b[\s,and]*)+)",
    );
    if let Some(c) = within.captures_iter(text).last() {
        let part = re(
            &PART,
            r"(?i)(\d+)\s*(days?|d|hours?|hrs?|h|minutes?|mins?|m|seconds?|secs?|s)\b",
        );
        let mut total = Duration::zero();
        for p in part.captures_iter(&c[1]) {
            let n: i64 = p[1].parse().unwrap_or(0);
            let unit = p[2].to_ascii_lowercase();
            total += match unit.chars().next() {
                Some('d') => Duration::days(n),
                Some('h') => Duration::hours(n),
                Some('m') => Duration::minutes(n),
                _ => Duration::seconds(n),
            };
        }
        if total > Duration::zero() {
            return Some(now + total);
        }
    }

    let clock = re(
        &CLOCK,
        r"(?i)(?:resets?|reset at|try again at|available at|until)\s+(?:on\s+)?(?:at\s+)?(?:(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+(\d{1,2})(?:,?\s+\d{4})?\s+(?:at\s+)?)?(\d{1,2})(?::(\d{2}))?\s*([ap]\.?m\.?)?",
    );
    let c = clock.captures_iter(text).last()?;
    let mut hour: u32 = c[3].parse().ok()?;
    let minute: u32 = c.get(4).map_or(Some(0), |m| m.as_str().parse().ok())?;
    match c.get(5).map(|m| m.as_str().to_ascii_lowercase()) {
        Some(ampm) if ampm.starts_with('p') && hour < 12 => hour += 12,
        Some(ampm) if ampm.starts_with('a') && hour == 12 => hour = 0,
        Some(_) => {}
        None if c.get(4).is_none() => return None,
        None => {}
    }
    let time = NaiveTime::from_hms_opt(hour, minute, 0)?;
    if let (Some(mon), Some(day)) = (c.get(1), c.get(2)) {
        let month = month_number(mon.as_str())?;
        let day: u32 = day.as_str().parse().ok()?;
        let mut year = now.year();
        let mut date = chrono::NaiveDate::from_ymd_opt(year, month, day)?;
        if date < now.date_naive() - Duration::days(1) {
            year += 1;
            date = chrono::NaiveDate::from_ymd_opt(year, month, day)?;
        }
        return Local.from_local_datetime(&date.and_time(time)).earliest();
    }
    let today = Local
        .from_local_datetime(&now.date_naive().and_time(time))
        .earliest()?;
    Some(if today <= now {
        today + Duration::days(1)
    } else {
        today
    })
}

fn month_number(name: &str) -> Option<u32> {
    let months = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let key = name.to_ascii_lowercase();
    months
        .iter()
        .position(|m| key.starts_with(m))
        .map(|i| i as u32 + 1)
}
