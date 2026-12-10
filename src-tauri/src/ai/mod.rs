//! AI module
//!
//! AI inference layer using ONNX Runtime for CLIP-based image/text embeddings.

pub mod download;
pub mod embedding;
pub mod manifest;
pub mod model;
pub mod translator;

/// Shared ONNX Runtime environment.
///
/// ort rc.14 requires an explicit environment when creating sessions, and only
/// one environment may exist per process, so it is initialized once here.
#[cfg(feature = "ai")]
pub(crate) fn ort_env() -> &'static ort::environment::Environment {
    static ENV: once_cell::sync::Lazy<ort::environment::Environment> =
        once_cell::sync::Lazy::new(|| {
            ort::init()
                .with_name("MediaMind-AI")
                .build()
                .expect("failed to initialize ONNX Runtime")
        });
    &ENV
}
