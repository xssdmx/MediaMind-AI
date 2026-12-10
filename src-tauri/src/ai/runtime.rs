//! Local inference runtime health.
//!
//! Model *files* and the inference *runtime* fail in different ways, and users
//! need to tell them apart:
//!
//! - `disabled`       — this build has no ONNX runtime (`--features ai` off)
//! - `not_installed`  — runtime present, model files missing or incomplete
//! - `ready`          — files present and no load failure recorded
//! - `error`          — files present but the runtime failed to initialize/load
//!
//! Load failures are recorded here (once per process) instead of panicking, so
//! search can degrade to keyword-only and the UI can explain why.

use serde::Serialize;
use std::path::Path;
use std::sync::RwLock;

/// Files the CLIP pair needs before inference can run.
const REQUIRED_FILES: [&str; 3] = [
    "clip_vit_b32_image.onnx",
    "clip_vit_b32_text.onnx",
    "tokenizer.json",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeState {
    Disabled,
    NotInstalled,
    Ready,
    Error,
}

impl RuntimeState {
    pub fn as_str(self) -> &'static str {
        match self {
            RuntimeState::Disabled => "disabled",
            RuntimeState::NotInstalled => "not_installed",
            RuntimeState::Ready => "ready",
            RuntimeState::Error => "error",
        }
    }
}

static LOAD_ERROR: RwLock<Option<String>> = RwLock::new(None);

/// Remember why inference failed so it can be surfaced instead of swallowed.
pub fn record_error(message: impl Into<String>) {
    let message = message.into();
    tracing::warn!("inference runtime error: {message}");
    if let Ok(mut slot) = LOAD_ERROR.write() {
        *slot = Some(message);
    }
}

/// Clear a previously recorded failure after a successful (re)load.
pub fn clear_error() {
    if let Ok(mut slot) = LOAD_ERROR.write() {
        *slot = None;
    }
}

pub fn load_error() -> Option<String> {
    LOAD_ERROR.read().ok().and_then(|slot| slot.clone())
}

/// Whether every required model file is present in `model_dir`.
pub fn has_required_files(model_dir: &Path) -> bool {
    REQUIRED_FILES.iter().all(|name| {
        std::fs::metadata(model_dir.join(name))
            .map(|m| m.len() > 0)
            .unwrap_or(false)
    })
}

/// Current runtime state plus the recorded failure, if any.
pub fn current_state(model_dir: &Path) -> (RuntimeState, Option<String>) {
    if !cfg!(feature = "ai") {
        return (RuntimeState::Disabled, None);
    }

    if !has_required_files(model_dir) {
        return (RuntimeState::NotInstalled, None);
    }

    match load_error() {
        Some(message) => (RuntimeState::Error, Some(message)),
        None => (RuntimeState::Ready, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_files_mean_not_installed() {
        let dir = std::env::temp_dir().join("mediamind_runtime_empty");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!has_required_files(&dir));

        let (state, error) = current_state(&dir);
        if cfg!(feature = "ai") {
            assert_eq!(state, RuntimeState::NotInstalled);
        } else {
            assert_eq!(state, RuntimeState::Disabled);
        }
        assert!(error.is_none());
    }

    #[test]
    fn recorded_error_is_reported_and_clearable() {
        record_error("boom");
        assert_eq!(load_error().as_deref(), Some("boom"));
        clear_error();
        assert!(load_error().is_none());
    }
}
