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
}

impl ModelType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelType::ClipImage => "clip_image",
            ModelType::ClipText => "clip_text",
            ModelType::SiglipImage => "siglip_image",
            ModelType::SiglipText => "siglip_text",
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
    pub filename: String,
    pub file_size_bytes: u64,
    pub license: Option<String>,
    pub description: Option<String>,
}

/// CLIP ViT-B/32 model config (primary)
pub static CLIP_VIT_B32_IMAGE: Lazy<ModelVersion> = Lazy::new(|| ModelVersion {
    model_id: "clip_vit_b32_image".to_string(),
    name: "CLIP ViT-B/32 (Image Encoder)".to_string(),
    version: "1.0.0".to_string(),
    model_type: ModelType::ClipImage,
    vector_dim: 512,
    download_url: None, // Will be populated from model zoo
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
    ]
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

    /// Check if all required models are available
    pub fn check_prerequisites(&self) -> Result<Vec<String>, MediaMindError> {
        let mut missing = Vec::new();
        for model in self.models.values() {
            if !self.is_available(&model.model_id) {
                missing.push(format!("{} ({})", model.name, model.filename));
            }
        }
        Ok(missing)
    }
}

/// Get default model directory
pub fn default_model_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MediaMind-AI")
        .join("models")
}
