//! AI model management
//!
//! Handles loading, downloading, and managing ONNX models.

use crate::error::MediaMindError;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Supported model types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelType {
    ClipImage,
    ClipText,
    SiglipImage,
    SiglipText,
    FaceDetect,
    FaceEmbed,
}

impl ModelType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelType::ClipImage => "clip_image",
            ModelType::ClipText => "clip_text",
            ModelType::SiglipImage => "siglip_image",
            ModelType::SiglipText => "siglip_text",
            ModelType::FaceDetect => "face_detect",
            ModelType::FaceEmbed => "face_embed",
        }
    }
}

/// Model version info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelVersion {
    pub model_id: String,
    pub name: String,
    pub version: String,
    pub model_type: ModelType,
    pub vector_dim: usize,
    pub download_url: Option<String>,
    /// Expected SHA-256 (lowercase hex) of the model file, if published.
    pub sha256: Option<String>,
    pub filename: String,
    pub file_size_bytes: u64,
    pub license: Option<String>,
    pub description: Option<String>,
}

/// SCRFD-500M face detector (~2.4 MB). Outputs boxes + 5 landmarks; small
/// enough to bundle the whole face feature under 16 MB of downloads.
pub static FACE_DET_SCRFD_500M: Lazy<ModelVersion> = Lazy::new(|| ModelVersion {
    model_id: "face_det_scrfd_500m".to_string(),
    name: "SCRFD-500M Face Detector".to_string(),
    version: "1.0.0".to_string(),
    model_type: ModelType::FaceDetect,
    vector_dim: 0,
    download_url: Some(
        "https://hf-mirror.com/deepghs/insightface/resolve/main/buffalo_s/det_500m.onnx"
            .to_string(),
    ),
    sha256: Some("5e4447f50245bbd7966bd6c0fa52938c61474a04ec7def48753668a9d8b4ea3a".to_string()),
    filename: "det_500m.onnx".to_string(),
    file_size_bytes: 2_524_817,
    license: Some("MIT".to_string()),
    description: Some(
        "SCRFD-500M face detection: bounding boxes, 5 landmarks and confidence".to_string(),
    ),
});

/// MobileFaceNet (w600k_mbf) face recognizer (~13 MB, 512-dim embeddings).
pub static FACE_EMBED_MOBILEFACENET: Lazy<ModelVersion> = Lazy::new(|| ModelVersion {
    model_id: "face_embed_mbf".to_string(),
    name: "MobileFaceNet Face Embedder".to_string(),
    version: "1.0.0".to_string(),
    model_type: ModelType::FaceEmbed,
    vector_dim: 512,
    download_url: Some(
        "https://hf-mirror.com/deepghs/insightface/resolve/main/buffalo_s/w600k_mbf.onnx"
            .to_string(),
    ),
    sha256: Some("9cc6e4a75f0e2bf0b1aed94578f144d15175f357bdc05e815e5c4a02b319eb4f".to_string()),
    filename: "w600k_mbf.onnx".to_string(),
    file_size_bytes: 13_616_099,
    license: Some("MIT".to_string()),
    description: Some("MobileFaceNet face embeddings for person clustering (512-dim)".to_string()),
});

/// Models required for semantic search to work at all. Face models are
/// optional and must not block search when missing.
fn is_core_model(model_type: &ModelType) -> bool {
    !matches!(model_type, ModelType::FaceDetect | ModelType::FaceEmbed)
}

/// CLIP ViT-B/32 model config (primary)
pub static CLIP_VIT_B32_IMAGE: Lazy<ModelVersion> = Lazy::new(|| ModelVersion {
    model_id: "clip_vit_b32_image".to_string(),
    name: "CLIP ViT-B/32 (Image Encoder)".to_string(),
    version: "1.0.0".to_string(),
    model_type: ModelType::ClipImage,
    vector_dim: 512,
    download_url: None, // Will be populated from model zoo
    sha256: None,       // Populated when a model build is published
    filename: "clip_vit_b32_image.onnx".to_string(),
    file_size_bytes: 0,
    license: Some("MIT".to_string()),
    description: Some("OpenCLIP ViT-B/32 image encoder converted to ONNX".to_string()),
});

pub static CLIP_VIT_B32_TEXT: Lazy<ModelVersion> = Lazy::new(|| ModelVersion {
    model_id: "clip_vit_b32_text".to_string(),
    name: "CLIP ViT-B/32 (Text Encoder)".to_string(),
    version: "1.0.0".to_string(),
    model_type: ModelType::ClipText,
    vector_dim: 512,
    download_url: None,
    sha256: None,
    filename: "clip_vit_b32_text.onnx".to_string(),
    file_size_bytes: 0,
    license: Some("MIT".to_string()),
    description: Some("OpenCLIP ViT-B/32 text encoder converted to ONNX".to_string()),
});

/// Model registry - all supported models
pub fn available_models() -> Vec<ModelVersion> {
    vec![
        (&*CLIP_VIT_B32_IMAGE).clone(),
        (&*CLIP_VIT_B32_TEXT).clone(),
        (&*FACE_DET_SCRFD_500M).clone(),
        (&*FACE_EMBED_MOBILEFACENET).clone(),
    ]
}

/// Per-file install status shown in Settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelFileStatus {
    pub model_id: String,
    pub name: String,
    pub filename: String,
    pub installed: bool,
    pub size_bytes: u64,
    pub path: String,
}

/// Model manager
pub struct ModelManager {
    model_dir: PathBuf,
    models: std::collections::HashMap<String, ModelVersion>,
}

impl ModelManager {
    pub fn new(model_dir: &Path) -> Self {
        let mut models = std::collections::HashMap::new();
        for model in available_models() {
            models.insert(model.model_id.clone(), model);
        }

        Self {
            model_dir: model_dir.to_path_buf(),
            models,
        }
    }

    pub fn model_dir(&self) -> &Path {
        &self.model_dir
    }

    pub fn get(&self, model_id: &str) -> Option<&ModelVersion> {
        self.models.get(model_id)
    }

    pub fn list(&self) -> Vec<&ModelVersion> {
        self.models.values().collect()
    }

    /// Check if a model is downloaded and available
    pub fn is_available(&self, model_id: &str) -> bool {
        if let Some(model) = self.models.get(model_id) {
            let path = self.model_dir.join(&model.filename);
            return path.exists();
        }
        false
    }

    /// Get the path to a model file
    pub fn model_path(&self, model_id: &str) -> Result<PathBuf, MediaMindError> {
        let model = self
            .models
            .get(model_id)
            .ok_or_else(|| MediaMindError::Inference(format!("Model not found: {}", model_id)))?;

        let path = self.model_dir.join(&model.filename);
        if !path.exists() {
            return Err(MediaMindError::Inference(format!(
                "Model file not found: {}. Please download it first.",
                path.display()
            )));
        }

        Ok(path)
    }

    /// Check if all required models are available.
    ///
    /// Face models are opt-in: a missing face model must not block semantic
    /// search, so only core models are reported here.
    pub fn check_prerequisites(&self) -> Result<Vec<String>, MediaMindError> {
        let mut missing = Vec::new();
        for model in self.models.values() {
            if !is_core_model(&model.model_type) {
                continue;
            }
            if !self.is_available(&model.model_id) {
                missing.push(format!("{} ({})", model.name, model.filename));
            }
        }
        Ok(missing)
    }

    /// Install status for every registered model file.
    pub fn statuses(&self) -> Vec<ModelFileStatus> {
        let mut list: Vec<ModelFileStatus> = self
            .models
            .values()
            .map(|m| {
                let path = self.model_dir.join(&m.filename);
                let size_bytes = std::fs::metadata(&path).map(|md| md.len()).unwrap_or(0);
                ModelFileStatus {
                    model_id: m.model_id.clone(),
                    name: m.name.clone(),
                    filename: m.filename.clone(),
                    installed: size_bytes > 0,
                    size_bytes,
                    path: path.to_string_lossy().to_string(),
                }
            })
            .collect();
        list.sort_by(|a, b| a.filename.cmp(&b.filename));
        list
    }

    /// Import a user-provided model file into the model directory. An existing
    /// file is replaced, since this is an explicit user action.
    pub fn import_model_file(
        &self,
        model_id: &str,
        source: &Path,
    ) -> Result<PathBuf, MediaMindError> {
        let model = self
            .models
            .get(model_id)
            .ok_or_else(|| MediaMindError::Inference(format!("Model not found: {}", model_id)))?;
        if !source.is_file() {
            return Err(MediaMindError::NotFound(format!(
                "File not found: {}",
                source.display()
            )));
        }
        std::fs::create_dir_all(&self.model_dir)?;
        let dest = self.model_dir.join(&model.filename);
        std::fs::copy(source, &dest)?;
        Ok(dest)
    }

    /// Import the tokenizer.json required by the CLIP text encoder.
    pub fn import_tokenizer(&self, source: &Path) -> Result<PathBuf, MediaMindError> {
        if !source.is_file() {
            return Err(MediaMindError::NotFound(format!(
                "File not found: {}",
                source.display()
            )));
        }
        std::fs::create_dir_all(&self.model_dir)?;
        let dest = self.model_dir.join("tokenizer.json");
        std::fs::copy(source, &dest)?;
        Ok(dest)
    }
}

/// Get default model directory
pub fn default_model_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MediaMind-AI")
        .join("models")
}

/// Compute the SHA-256 checksum of a file as lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, MediaMindError> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Verify that a file matches an expected SHA-256 checksum.
pub fn verify_checksum(path: &Path, expected: &str) -> Result<bool, MediaMindError> {
    Ok(sha256_file(path)?.eq_ignore_ascii_case(expected))
}

/// Install a downloaded model file into the model directory after verifying its
/// checksum.
///
/// Never overwrites an existing different file: an already-correct install is a
/// no-op, and a mismatch with an existing file is an error. This prevents model
/// versions from being silently swapped under existing embeddings.
pub fn install_verified_model(
    src: &Path,
    model_dir: &Path,
    filename: &str,
    expected_sha256: &str,
) -> Result<PathBuf, MediaMindError> {
    if !verify_checksum(src, expected_sha256)? {
        return Err(MediaMindError::Inference(format!(
            "Checksum mismatch for {}, refusing to install",
            filename
        )));
    }

    std::fs::create_dir_all(model_dir)?;
    let dest = model_dir.join(filename);

    if dest.exists() {
        if verify_checksum(&dest, expected_sha256).unwrap_or(false) {
            return Ok(dest);
        }
        return Err(MediaMindError::Inference(format!(
            "Model {} already exists with a different checksum; refusing to overwrite",
            filename
        )));
    }

    match std::fs::rename(src, &dest) {
        Ok(_) => Ok(dest),
        Err(_) => {
            std::fs::copy(src, &dest)?;
            let _ = std::fs::remove_file(src);
            Ok(dest)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_empty_file_is_known_value() {
        let dir = std::env::temp_dir().join("mediamind_sha_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("empty.bin");
        std::fs::write(&path, b"").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn install_rejects_bad_checksum() {
        let dir = std::env::temp_dir().join("mediamind_install_test");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("model.tmp");
        std::fs::write(&src, b"not the model").unwrap();
        let result = install_verified_model(&src, &dir, "m.onnx", "deadbeef");
        assert!(result.is_err());
    }
}
