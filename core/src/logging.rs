//! Local file logger. Rotates at a size limit. Redacts secrets.
//! No prompt text, no keys, no screen text, no network.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

pub struct Logger {
    path: PathBuf,
    max_bytes: u64,
    lock: Mutex<()>,
}

impl Logger {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_limit(path, MAX_LOG_BYTES)
    }

    pub fn with_limit(path: impl Into<PathBuf>, max_bytes: u64) -> Self {
        Self {
            path: path.into(),
            max_bytes: max_bytes.max(1),
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn info(&self, message: &str) {
        self.write("INFO", message);
    }

    pub fn warn(&self, message: &str) {
        self.write("WARN", message);
    }

    pub fn error(&self, message: &str) {
        self.write("ERROR", message);
    }

    fn write(&self, level: &str, message: &str) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let line = format!(
            "{} [{}] {}\n",
            chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z"),
            level,
            redact(message)
        );
        self.rotate_if_needed(line.len() as u64);
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn rotate_if_needed(&self, incoming_bytes: u64) {
        let current = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        if current > 0 && current + incoming_bytes > self.max_bytes {
            let rotated = rotated_path(&self.path);
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&self.path, &rotated);
        }
    }
}

fn rotated_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".1");
    path.with_file_name(name)
}

/// Remove secret-looking values from text before it goes to a log line.
pub fn redact(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut hide_next = false;
    for chunk in input.split_inclusive(char::is_whitespace) {
        let trimmed = chunk.trim_end_matches(char::is_whitespace);
        let tail = &chunk[trimmed.len()..];
        if hide_next && !trimmed.is_empty() {
            hide_next = false;
            out.push_str("[REDACTED]");
        } else if !trimmed.is_empty() {
            let (text, hide_after) = redact_chunk(trimmed);
            hide_next = hide_after;
            out.push_str(&text);
        }
        out.push_str(tail);
    }
    out
}

/// Returns the redacted chunk and whether the next chunk must also be hidden
/// (for "key: value" written with a space).
fn redact_chunk(chunk: &str) -> (String, bool) {
    let lower = chunk.to_ascii_lowercase();
    // Bare API-key-like tokens.
    if (lower.starts_with("sk-") || lower.starts_with("sk_")) && chunk.len() > 6 {
        return ("[REDACTED]".to_string(), false);
    }
    // key=value or key:value forms.
    for sep in ['=', ':'] {
        if let Some(pos) = chunk.find(sep) {
            let key = &chunk[..pos];
            let value = &chunk[pos + 1..];
            if !value.is_empty() && is_sensitive_key(key) {
                return (format!("{key}{sep}[REDACTED]"), false);
            }
            // A key with no value in this chunk: hide the next chunk too.
            if value.is_empty() && is_sensitive_key(key) {
                return (format!("{key}{sep} [REDACTED]"), true);
            }
        }
    }
    (chunk.to_string(), false)
}

fn is_sensitive_key(key: &str) -> bool {
    let cleaned: String = key
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '{' | '}' | ',' | '(' | ')'))
        .to_ascii_lowercase();
    matches!(
        cleaned.as_str(),
        "key"
            | "api_key"
            | "apikey"
            | "api-key"
            | "token"
            | "access_token"
            | "secret"
            | "password"
            | "authorization"
    ) || cleaned.ends_with("_key")
        || cleaned.ends_with("_token")
        || cleaned.ends_with("_secret")
        || cleaned.ends_with("_password")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn temp_log(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("interview-shield-log-{tag}-{nanos}"))
            .join("logs")
            .join("app.log")
    }

    #[test]
    fn redacts_bare_sk_keys() {
        assert_eq!(
            redact("provider call failed sk-or-v1-abcdef123456"),
            "provider call failed [REDACTED]"
        );
    }

    #[test]
    fn redacts_key_value_pairs() {
        assert_eq!(redact("api_key=secret123"), "api_key=[REDACTED]");
        assert_eq!(
            redact("Authorization: Bearer sk-test-123456"),
            "Authorization: [REDACTED] [REDACTED] [REDACTED]"
        );
        assert_eq!(redact("token=abc123&x=1"), "token=[REDACTED]");
        assert_eq!(
            redact("password: hunter2"),
            "password: [REDACTED] [REDACTED]"
        );
    }

    #[test]
    fn keeps_normal_text() {
        let text = "app start version=0.1.0 data_dir=C:/Users/me/AppData/Roaming/InterviewShield";
        assert_eq!(redact(text), text);
    }

    #[test]
    fn writes_lines_and_redacts() {
        let path = temp_log("write");
        let logger = Logger::new(&path);
        logger.info("app start");
        logger.error("bad key api_key=supersecret");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[INFO] app start"));
        assert!(text.contains("[ERROR] bad key api_key=[REDACTED]"));
        assert!(!text.contains("supersecret"));
        assert_eq!(text.lines().count(), 2);
    }

    #[test]
    fn rotates_when_limit_is_reached() {
        let path = temp_log("rotate");
        let logger = Logger::with_limit(&path, 120);
        logger.info("first message that is long enough to pass the limit one");
        logger.info("second message");
        let rotated = rotated_path(&path);
        assert!(rotated.is_file(), "old log should be moved to app.log.1");
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.contains("second message"));
        assert!(!current.contains("first message"));
        let old = fs::read_to_string(&rotated).unwrap();
        assert!(old.contains("first message"));
    }
}
