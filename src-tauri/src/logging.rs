//! In-memory log buffer that powers the Task Center's "Terminal" panel.
//!
//! Every `tracing` event is mirrored into a bounded ring buffer and pushed to
//! the webview as an `app-log` event. This is what makes errors visible from
//! inside the app (a packaged macOS build has no console window), which was
//! the missing piece when a thumbnail failure looked like "indexing stopped".

use once_cell::sync::Lazy;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::VecDeque;
use tauri::{AppHandle, Emitter};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// How many lines are kept for the in-app terminal.
const CAPACITY: usize = 2000;

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    /// Monotonic id, also used as a stable React key.
    pub seq: u64,
    /// Local wall-clock time, `HH:MM:SS.mmm`.
    pub ts: String,
    /// `TRACE` | `DEBUG` | `INFO` | `WARN` | `ERROR`.
    pub level: String,
    /// Module/target that emitted the event.
    pub target: String,
    pub message: String,
}

struct LogBuffer {
    entries: VecDeque<LogEntry>,
    next_seq: u64,
}

static BUFFER: Lazy<Mutex<LogBuffer>> = Lazy::new(|| {
    Mutex::new(LogBuffer {
        entries: VecDeque::with_capacity(CAPACITY),
        next_seq: 1,
    })
});

static APP_HANDLE: Lazy<RwLock<Option<AppHandle>>> = Lazy::new(|| RwLock::new(None));

/// Remember the app handle so log lines can be streamed to the webview.
pub fn attach(app: AppHandle) {
    *APP_HANDLE.write() = Some(app);
}

fn level_rank(level: &str) -> u8 {
    match level {
        "TRACE" => 0,
        "DEBUG" => 1,
        "INFO" => 2,
        "WARN" => 3,
        "ERROR" => 4,
        _ => 2,
    }
}

fn push(level: &str, target: &str, message: String) {
    let entry = {
        let mut buffer = BUFFER.lock();
        let seq = buffer.next_seq;
        buffer.next_seq += 1;
        let entry = LogEntry {
            seq,
            ts: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
            level: level.to_string(),
            target: target.to_string(),
            message,
        };
        if buffer.entries.len() >= CAPACITY {
            buffer.entries.pop_front();
        }
        buffer.entries.push_back(entry.clone());
        entry
    };

    // Emit outside the lock: `emit` serializes and schedules work, and a log
    // line must never be able to deadlock the logger.
    if let Some(app) = APP_HANDLE.read().as_ref() {
        let _ = app.emit("app-log", &entry);
    }
}

/// Collects the `message` field (plus any structured fields) of an event.
#[derive(Default)]
struct MessageVisitor {
    message: String,
    extra: Vec<String>,
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{:?}", value);
        } else {
            self.extra.push(format!("{}={:?}", field.name(), value));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.extra.push(format!("{}={}", field.name(), value));
        }
    }
}

impl MessageVisitor {
    fn finish(self) -> String {
        if self.extra.is_empty() {
            self.message
        } else if self.message.is_empty() {
            self.extra.join(" ")
        } else {
            format!("{} {}", self.message, self.extra.join(" "))
        }
    }
}

/// `tracing` layer that copies events into the ring buffer.
#[derive(Default)]
pub struct AppLogLayer;

impl AppLogLayer {
    pub fn new() -> Self {
        Self
    }
}

impl<S> Layer<S> for AppLogLayer
where
    S: Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
{
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let metadata = event.metadata();
        // The terminal is for the user, not for library chatter.
        if level_rank(metadata.level().as_str()) < level_rank("INFO") {
            return;
        }
        let mut visitor = MessageVisitor::default();
        event.record(&mut visitor);
        push(
            metadata.level().as_str(),
            metadata.target(),
            visitor.finish(),
        );
    }
}

/// Most recent log lines, newest last. `level` is a minimum severity
/// (`info`, `warn`, `error`); `None` returns everything.
#[tauri::command]
pub fn get_logs(limit: Option<usize>, level: Option<String>) -> Vec<LogEntry> {
    let min_rank = level
        .as_deref()
        .map(|l| level_rank(&l.to_ascii_uppercase()))
        .unwrap_or(0);
    let limit = limit.unwrap_or(CAPACITY).min(CAPACITY);

    let buffer = BUFFER.lock();
    let mut entries: Vec<LogEntry> = buffer
        .entries
        .iter()
        .filter(|e| level_rank(&e.level) >= min_rank)
        .cloned()
        .collect();
    if entries.len() > limit {
        entries = entries.split_off(entries.len() - limit);
    }
    entries
}

/// Drop every buffered line (the terminal's "Clear" button).
#[tauri::command]
pub fn clear_logs() {
    BUFFER.lock().entries.clear();
}
