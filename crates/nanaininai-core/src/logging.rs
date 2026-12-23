//! Structured JSONL logging with credential scrubbing.
//!
//! Log lines are appended to `lanagent-YYYYMMDD.log` (daily files) in the log
//! directory (default `C:\ProgramData\Nanaininai\logs\` on Windows). Callers
//! must never pass credential material; this module additionally scrubs
//! password-shaped content as a second line of defense.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, Local};

use crate::models::{LogEntry, LogEventLevel};

/// Maximum number of entries kept in the in-memory ring buffer.
pub const MAX_IN_MEMORY: usize = 5000;

pub const REDACTED_MESSAGE: &str = "REDACTED: potential credential material removed from log entry";

const FORBIDDEN_SUBSTRINGS: &[&str] =
    &["password", "passwd", "pwd", "secret", "token", "credential"];

/// Logging abstraction used by services.
pub trait LogSink: Send + Sync {
    fn log(&self, entry: LogEntry);
    fn entries(&self, min_level: Option<LogEventLevel>) -> Vec<LogEntry>;
    fn log_file_path(&self) -> String;

    fn info(&self, operation: &str, target: Option<&str>, result: Option<&str>) {
        self.log(LogEntry {
            level: LogEventLevel::Info,
            operation: operation.to_string(),
            target: target.map(str::to_string),
            result: result.map(str::to_string),
            ..Default::default()
        });
    }

    fn success(&self, operation: &str, target: Option<&str>, result: Option<&str>) {
        self.log(LogEntry {
            level: LogEventLevel::Success,
            operation: operation.to_string(),
            target: target.map(str::to_string),
            result: result.map(str::to_string),
            ..Default::default()
        });
    }

    fn warn(&self, operation: &str, target: Option<&str>, result: Option<&str>) {
        self.log(LogEntry {
            level: LogEventLevel::Warn,
            operation: operation.to_string(),
            target: target.map(str::to_string),
            result: result.map(str::to_string),
            ..Default::default()
        });
    }

    fn error(&self, operation: &str, target: Option<&str>, error: Option<&str>) {
        self.log(LogEntry {
            level: LogEventLevel::Error,
            operation: operation.to_string(),
            target: target.map(str::to_string),
            error_message: error.map(str::to_string),
            ..Default::default()
        });
    }
}

/// Default log directory.
pub fn default_log_dir() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("Nanaininai").join("logs")
    } else {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("nanaininai").join("logs")
    }
}

fn contains_forbidden(text: &str) -> bool {
    let lower = text.to_lowercase();
    FORBIDDEN_SUBSTRINGS.iter().any(|f| lower.contains(f))
}

fn scrub_field(field: &mut Option<String>) -> bool {
    let hit = field.as_deref().is_some_and(contains_forbidden);
    if hit {
        *field = Some(REDACTED_MESSAGE.to_string());
    }
    hit
}

/// Removes password-shaped material from a log entry.
///
/// Returns true when the entry was modified. The whole offending field is
/// replaced (never partially leaked) and the error message records the
/// redaction.
pub fn scrub_entry(entry: &mut LogEntry) -> bool {
    let mut hit = false;
    if contains_forbidden(&entry.operation) {
        entry.operation = "REDACTED".to_string();
        hit = true;
    }
    hit |= scrub_field(&mut entry.target);
    hit |= scrub_field(&mut entry.previous_state);
    hit |= scrub_field(&mut entry.new_state);
    hit |= scrub_field(&mut entry.result);
    hit |= scrub_field(&mut entry.error_message);
    if hit && entry.error_message.as_deref() != Some(REDACTED_MESSAGE) {
        entry.error_message = Some(REDACTED_MESSAGE.to_string());
    }
    hit
}

struct LogState {
    entries: Vec<LogEntry>,
    path: PathBuf,
    date_stamp: String,
    file_enabled: bool,
}

/// Structured logger: in-memory ring buffer plus JSONL file append.
pub struct LogService {
    dir: Option<PathBuf>,
    state: Mutex<LogState>,
}

impl LogService {
    /// Creates a logger writing into `directory` (or the default directory).
    pub fn new(directory: Option<&Path>) -> Self {
        let dir = directory.map(PathBuf::from).unwrap_or_else(default_log_dir);
        let file_path = dir.join(format!("lanagent-{}.log", Local::now().format("%Y%m%d")));
        let file_enabled = match std::fs::create_dir_all(&dir) {
            Ok(()) => true,
            Err(_) => false,
        };
        Self {
            dir: if file_enabled { Some(dir) } else { None },
            state: Mutex::new(LogState {
                entries: Vec::new(),
                path: file_path,
                date_stamp: Local::now().format("%Y%m%d").to_string(),
                file_enabled,
            }),
        }
    }

    fn write_line(state: &mut LogState, entry: &LogEntry) {
        // Daily file organisation: rotate when the day changes.
        let today = Local::now().format("%Y%m%d").to_string();
        if today != state.date_stamp {
            state.date_stamp = today.clone();
            if let Some(parent) = state.path.parent() {
                state.path = parent.join(format!("lanagent-{today}.log"));
            }
        }
        let value = serde_json::json!({
            "ts": entry.timestamp,
            "level": entry.level.name(),
            "op": entry.operation,
            "target": entry.target,
            "old": entry.previous_state,
            "new": entry.new_state,
            "result": entry.result,
            "error": entry.error_message,
            "confirmed": entry.confirmed_by_user,
            "dryRun": entry.dry_run,
        });
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&state.path)
        {
            let _ = writeln!(file, "{}", value);
        }
    }
}

impl LogSink for LogService {
    fn log(&self, mut entry: LogEntry) {
        scrub_entry(&mut entry);
        let mut state = self.state.lock().unwrap();
        state.entries.push(entry.clone());
        if state.entries.len() > MAX_IN_MEMORY {
            let overflow = state.entries.len() - MAX_IN_MEMORY;
            state.entries.drain(0..overflow);
        }
        if state.file_enabled {
            Self::write_line(&mut state, &entry);
        }
    }

    fn entries(&self, min_level: Option<LogEventLevel>) -> Vec<LogEntry> {
        let state = self.state.lock().unwrap();
        state
            .entries
            .iter()
            .filter(|e| match min_level {
                Some(min) => e.level.severity() >= min.severity(),
                None => true,
            })
            .cloned()
            .collect()
    }

    fn log_file_path(&self) -> String {
        let state = self.state.lock().unwrap();
        if state.file_enabled {
            state.path.to_string_lossy().to_string()
        } else {
            "(in-memory only)".to_string()
        }
    }
}

impl LogService {
    /// Directory this logger writes into, if file logging is enabled.
    pub fn directory(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Timestamp of the next entry (helper used by callers that build entries manually).
    pub fn now() -> DateTime<Local> {
        Local::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nanaininai-tests-{tag}-{}-{}",
            std::process::id(),
            Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn scrubs_credential_material() {
        let dir = temp_dir("log-scrub");
        let log = LogService::new(Some(&dir));
        log.error("share.create", Some("S"), Some("password=hunter2 failed"));
        let entry = log.entries(None).into_iter().next().unwrap();
        assert!(entry.error_message.unwrap().contains("REDACTED"));
        let text = std::fs::read_to_string(log.log_file_path()).unwrap();
        assert!(!text.contains("hunter2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_structured_jsonl_file() {
        let dir = temp_dir("log-jsonl");
        let log = LogService::new(Some(&dir));
        log.info("network.apply", Some("Ethernet"), Some("ok"));
        let path = log.log_file_path();
        assert!(Path::new(&path).exists());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"op\":\"network.apply\""));
        assert!(text.contains("\"level\":\"Info\""));
        let line = text.lines().next().unwrap();
        let parsed: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(parsed["op"], "network.apply");
        assert_eq!(parsed["dryRun"], false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn filters_by_min_level() {
        let dir = temp_dir("log-filter");
        let log = LogService::new(Some(&dir));
        log.info("a", None, None);
        log.warn("b", None, None);
        log.error("c", None, Some("boom"));
        assert_eq!(log.entries(None).len(), 3);
        assert_eq!(log.entries(Some(LogEventLevel::Warn)).len(), 2);
        assert_eq!(log.entries(Some(LogEventLevel::Error)).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
