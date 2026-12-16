//! Structured JSON-lines logging with secret redaction, file rotation and an in-memory tail for the UI.

use regex::Regex;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub struct LogLine {
    pub time: String,
    pub level: String,
    pub target: String,
    pub message: String,
}

struct Logger {
    dir: PathBuf,
    file: Mutex<Option<File>>,
    tail: Mutex<VecDeque<LogLine>>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();
const MAX_BYTES: u64 = 5 * 1024 * 1024;

fn patterns() -> &'static [Regex] {
    static P: OnceLock<Vec<Regex>> = OnceLock::new();
    P.get_or_init(|| {
        vec![
            Regex::new(r#"(?i)((?:api_?key|apikey|password|passwd|pass|token|secret|client_secret|session)\s*[=:]\s*)("?)[^&\s",}]+"#).unwrap(),
            Regex::new(r#"(?i)("(?:api_?key|apikey|password|token|secret|client_secret)"\s*:\s*")[^"]*"#).unwrap(),
            Regex::new(r"(?i)(authorization:\s*\w+\s+)\S+").unwrap(),
            Regex::new(r"cc_[A-Za-z0-9]{20,}").unwrap(),
        ]
    })
}

/// Removes anything that looks like a key, token or password from a line of text.
pub fn redact(s: &str) -> String {
    let mut out = s.to_string();
    let p = patterns();
    out = p[0].replace_all(&out, "${1}${2}[REDACTED]").to_string();
    out = p[1].replace_all(&out, "${1}[REDACTED]").to_string();
    out = p[2].replace_all(&out, "${1}[REDACTED]").to_string();
    out = p[3].replace_all(&out, "cc_[REDACTED]").to_string();
    for secret in crate::secrets::known_secrets() {
        if out.contains(&secret) {
            out = out.replace(&secret, "[REDACTED]");
        }
    }
    out
}

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info || m.target().starts_with("comicscache")
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let target = record.target();
        // Keep third-party chatter out of our log unless it's a warning.
        if !target.starts_with("comicscache") && record.level() > log::Level::Warn {
            return;
        }
        let line = LogLine {
            time: crate::db::now(),
            level: record.level().to_string(),
            target: target.to_string(),
            message: redact(&record.args().to_string()),
        };
        let json = serde_json::json!({"time": line.time, "level": line.level, "target": line.target, "msg": line.message});
        if let Ok(mut f) = self.file.lock() {
            if let Some(file) = f.as_mut() {
                let _ = writeln!(file, "{json}");
                if file
                    .metadata()
                    .map(|m| m.len() > MAX_BYTES)
                    .unwrap_or(false)
                {
                    *f = None;
                    rotate(&self.dir);
                    *f = open_log(&self.dir);
                }
            }
        }
        if cfg!(debug_assertions) {
            eprintln!("{} {} {}", line.level, line.target, line.message);
        }
        let mut t = self.tail.lock().unwrap();
        t.push_back(line);
        while t.len() > 500 {
            t.pop_front();
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            if let Some(file) = f.as_mut() {
                let _ = file.flush();
            }
        }
    }
}

fn open_log(dir: &Path) -> Option<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("comicscache.log"))
        .ok()
}

fn rotate(dir: &Path) {
    for i in (1..3).rev() {
        let _ = std::fs::rename(
            dir.join(format!("comicscache.{i}.log")),
            dir.join(format!("comicscache.{}.log", i + 1)),
        );
    }
    let _ = std::fs::rename(dir.join("comicscache.log"), dir.join("comicscache.1.log"));
}

pub fn init(log_dir: &Path) {
    let _ = std::fs::create_dir_all(log_dir);
    let logger = Logger {
        dir: log_dir.to_path_buf(),
        file: Mutex::new(open_log(log_dir)),
        tail: Mutex::new(VecDeque::new()),
    };
    if LOGGER.set(logger).is_ok() {
        let _ = log::set_logger(LOGGER.get().unwrap());
        log::set_max_level(log::LevelFilter::Debug);
    }
}

pub fn tail() -> Vec<LogLine> {
    LOGGER
        .get()
        .map(|l| l.tail.lock().unwrap().iter().cloned().collect())
        .unwrap_or_default()
}

pub fn log_dir() -> Option<PathBuf> {
    LOGGER.get().map(|l| l.dir.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_common_secrets() {
        let s = redact("GET /api?apikey=abc123&t=search password: hunter2 {\"api_key\":\"zzz\"} cc_ABCDEFGHIJKLMNOPQRSTUVWX");
        assert!(!s.contains("abc123"));
        assert!(!s.contains("hunter2"));
        assert!(!s.contains("zzz"));
        assert!(!s.contains("ABCDEFGHIJKLMNOPQRST"));
        assert!(s.contains("t=search"));
    }
}
