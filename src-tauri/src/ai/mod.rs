//! AI module
//!
//! AI inference layer using ONNX Runtime for CLIP-based image/text embeddings.

pub mod cluster;
pub mod download;
pub mod embedding;
pub mod face;
pub mod face_settings;
pub mod manifest;
pub mod model;
pub mod runtime;
pub mod tag_settings;
pub mod tagger;
pub mod translator;

/// Shared ONNX Runtime environment.
///
/// ort rc.14 requires an explicit environment when creating sessions, and only
/// one environment may exist per process, so it is initialized once here.
///
/// Initialization is fallible on purpose: a missing/mismatched runtime DLL must
/// degrade search to keyword-only with a visible reason, never abort the app.
#[cfg(feature = "ai")]
pub(crate) fn ort_env(
) -> Result<&'static ort::environment::Environment, crate::error::MediaMindError> {
    static ENV: once_cell::sync::OnceCell<ort::environment::Environment> =
        once_cell::sync::OnceCell::new();

    if let Some(env) = ENV.get() {
        return Ok(env);
    }

    match ort::init().with_name("MediaMind-AI").build() {
        Ok(env) => {
            let _ = ENV.set(env);
            runtime::clear_error();
            Ok(ENV.get().expect("environment was just set"))
        }
        Err(e) => {
            let message = format!("ONNX Runtime failed to initialize: {e}");
            runtime::record_error(message.clone());
            Err(crate::error::MediaMindError::Inference(message))
        }
    }
}
