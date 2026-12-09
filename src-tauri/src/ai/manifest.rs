//! Model manifest: the trusted catalogue of downloadable model files.
//!
//! The manifest is a *data* resource, not part of the app binary: it can be
//! replaced in `<app data>/MediaMind-AI/models/manifest.json` (or fetched from
//! a URL) without shipping a new client. A bundled empty manifest is used as a
//! fallback so the app always starts.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::error::MediaMindError;

/// Files shipped in the repository, used when the app data manifest is absent.
const BUNDLED_MANIFEST: &str = include_str!("../../models/manifest.json");

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelManifest {
    pub schema_version: u32,
    #[serde(default)]
    pub models: Vec<ManifestModel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestModel {
    pub id: String,
    pub version: String,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub files: Vec<ManifestFile>,
    /// SPDX identifier or short name, e.g. "MIT".
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub license_url: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub model_card_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFile {
    /// File name at the origin (informational).
    pub name: String,
    /// Direct download URL.
    #[serde(default)]
    pub url: String,
    /// Optional fallback URL tried when `url` fails.
    #[serde(default)]
    pub mirror_url: String,
    /// Lower-case hex SHA-256 of the exact bytes that will be downloaded.
    #[serde(default)]
    pub sha256: String,
    /// Expected size in bytes (0 = unknown).
    #[serde(default)]
    pub size: u64,
    /// Local file name. Defaults to `name` when empty.
    #[serde(default)]
    pub filename: String,
}

impl ManifestFile {
    pub fn local_name(&self) -> &str {
        if self.filename.is_empty() {
            &self.name
        } else {
            &self.filename
        }
    }
}

/// Location of the mutable manifest inside the app data models directory.
pub fn manifest_path() -> PathBuf {
    crate::ai::model::default_model_dir().join("manifest.json")
}

/// Load the manifest, preferring the app-data copy over the bundled fallback.
pub fn load_manifest() -> ModelManifest {
    let local = manifest_path();
    if let Ok(text) = std::fs::read_to_string(&local) {
        if let Ok(manifest) = serde_json::from_str::<ModelManifest>(&text) {
            return manifest;
        }
    }
    serde_json::from_str(BUNDLED_MANIFEST).unwrap_or_default()
}

/// Persist a manifest to the app data directory.
pub fn save_manifest(manifest: &ModelManifest) -> Result<(), MediaMindError> {
    let path = manifest_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(manifest)?;
    std::fs::write(path, text)?;
    Ok(())
}

/// Download a manifest JSON from `url` and store it locally.
pub async fn fetch_manifest(url: &str) -> Result<ModelManifest, MediaMindError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| MediaMindError::Config(format!("HTTP client error: {}", e)))?;
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| MediaMindError::Config(format!("Failed to fetch manifest: {}", e)))?;
    if !resp.status().is_success() {
        return Err(MediaMindError::Config(format!(
            "Manifest download failed with HTTP {}",
            resp.status()
        )));
    }
    let manifest: ModelManifest = resp
        .json()
        .await
        .map_err(|e| MediaMindError::Config(format!("Invalid manifest JSON: {}", e)))?;
    save_manifest(&manifest)?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundled catalogue is what enables one-click downloads, so a malformed
    /// or incomplete entry must fail CI rather than the UI.
    #[test]
    fn bundled_manifest_is_valid() {
        let manifest: ModelManifest =
            serde_json::from_str(BUNDLED_MANIFEST).expect("bundled manifest must parse");
        assert!(!manifest.models.is_empty());
        for model in &manifest.models {
            assert!(!model.files.is_empty(), "{} has no files", model.id);
            for file in &model.files {
                assert!(
                    file.url.starts_with("http"),
                    "{} has no download URL",
                    file.local_name()
                );
                assert_eq!(
                    file.sha256.len(),
                    64,
                    "{} sha256 must be hex",
                    file.local_name()
                );
                assert!(file.size > 0, "{} size must be known", file.local_name());
            }
        }
    }
}
