//! User-selectable performance modes for the task engine.
//!
//! Stored as JSON in the `app_config` key-value table (same place as face and
//! video settings). The mode only controls how many main workers the engine
//! spawns; the dedicated video worker is always present. Changes take effect
//! the next time the engine starts (the `set_performance_mode` command
//! restarts a running engine so the new worker pool applies immediately).

use crate::db::database::Database;
use crate::error::MediaMindError;
use serde::{Deserialize, Serialize};

pub const CONFIG_KEY: &str = "performance_settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceMode {
    /// Use very few cores so indexing stays out of the way of other work.
    Eco,
    /// Roughly half the cores — the default, a good balance of speed and
    /// responsiveness.
    Balanced,
    /// Almost every core, leaving one for the UI. Fastest throughput but the
    /// machine will feel busy while indexing runs.
    Turbo,
}

impl PerformanceMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            PerformanceMode::Eco => "eco",
            PerformanceMode::Balanced => "balanced",
            PerformanceMode::Turbo => "turbo",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceSettings {
    pub mode: PerformanceMode,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            mode: PerformanceMode::Balanced,
        }
    }
}

/// Number of main workers for a given mode on this machine.
pub fn worker_count(mode: PerformanceMode) -> usize {
    let total = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    match mode {
        // ~1/4 of cores, minimum 1.
        PerformanceMode::Eco => (total / 4).max(1),
        // Half the cores, minimum 2.
        PerformanceMode::Balanced => (total / 2).max(2),
        // All but one core (kept for the UI), minimum 2.
        PerformanceMode::Turbo => total.saturating_sub(1).max(2),
    }
}

/// Snapshot returned to the UI: current mode, total logical cores, and the
/// worker count each mode would produce — so the Settings page can explain
/// exactly what changing the mode does.
#[derive(Debug, Clone, Serialize)]
pub struct PerformanceInfo {
    pub mode: PerformanceMode,
    pub cores: usize,
    pub workers: usize,
    pub eco_workers: usize,
    pub balanced_workers: usize,
    pub turbo_workers: usize,
}

pub fn load(db: &Database) -> PerformanceSettings {
    let stored: Option<String> = db
        .with_conn(|conn| {
            Ok(conn
                .query_row(
                    "SELECT value FROM app_config WHERE key = ?1",
                    rusqlite::params![CONFIG_KEY],
                    |row| row.get(0),
                )
                .ok())
        })
        .unwrap_or(None);

    stored
        .and_then(|text| serde_json::from_str::<PerformanceSettings>(&text).ok())
        .unwrap_or_default()
}

pub fn save(
    db: &Database,
    settings: &PerformanceSettings,
) -> Result<PerformanceSettings, MediaMindError> {
    let value = serde_json::to_string(settings)?;
    let now = chrono::Utc::now().timestamp();
    db.with_conn(|conn| {
        conn.execute(
            r#"INSERT INTO app_config (key, value, updated_at) VALUES (?1, ?2, ?3)
               ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at"#,
            rusqlite::params![CONFIG_KEY, value, now],
        )?;
        Ok(())
    })?;
    Ok(settings.clone())
}

/// Build the info payload the Settings page needs.
pub fn info(db: &Database) -> PerformanceInfo {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let settings = load(db);
    PerformanceInfo {
        mode: settings.mode,
        cores,
        workers: worker_count(settings.mode),
        eco_workers: worker_count(PerformanceMode::Eco),
        balanced_workers: worker_count(PerformanceMode::Balanced),
        turbo_workers: worker_count(PerformanceMode::Turbo),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_counts_are_monotonic_and_bounded() {
        let eco = worker_count(PerformanceMode::Eco);
        let balanced = worker_count(PerformanceMode::Balanced);
        let turbo = worker_count(PerformanceMode::Turbo);
        assert!(eco >= 1);
        assert!(balanced >= 2);
        assert!(turbo >= 2);
        assert!(eco <= balanced);
        assert!(balanced <= turbo);
    }
}
