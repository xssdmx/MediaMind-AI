//! Model distribution commands: catalogue, download, verify, remove.

use serde::Serialize;
use tauri::AppHandle;

use crate::ai::download;
use crate::ai::manifest;
use crate::ai::model::default_model_dir;
use crate::error::MediaMindError;

#[derive(Debug, Serialize)]
pub struct CatalogFile {
    pub name: String,
    pub filename: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub installed: bool,
    pub size_bytes: u64,
    pub partial_bytes: u64,
}

#[derive(Debug, Serialize)]
pub struct CatalogModel {
    pub id: String,
    pub version: String,
    pub display_name: String,
    pub description: String,
    pub license: String,
    pub license_url: String,
    pub source_url: String,
    pub model_card_url: String,
    pub files: Vec<CatalogFile>,
    pub total_size: u64,
    pub installed: bool,
    pub has_urls: bool,
}

#[derive(Debug, Serialize)]
pub struct ModelCatalog {
    pub manifest_path: String,
    pub models: Vec<CatalogModel>,
}

fn file_state(file: &crate::ai::manifest::ManifestFile) -> CatalogFile {
    let dir = default_model_dir();
    let filename = file.local_name().to_string();
    let dest = dir.join(&filename);
    let size_bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    let mut part = dest.as_os_str().to_os_string();
    part.push(".part");
    let partial_bytes = std::fs::metadata(std::path::PathBuf::from(part))
        .map(|m| m.len())
        .unwrap_or(0);
    let installed = size_bytes > 0 && (file.size == 0 || size_bytes == file.size);
    CatalogFile {
        name: file.name.clone(),
        filename,
        url: file.url.clone(),
        sha256: file.sha256.clone(),
        size: file.size,
        installed,
        size_bytes,
        partial_bytes,
    }
}

fn build_catalog() -> ModelCatalog {
    let manifest = manifest::load_manifest();
    let models = manifest
        .models
        .iter()
        .map(|m| {
            let files: Vec<CatalogFile> = m.files.iter().map(file_state).collect();
            let total_size = files.iter().map(|f| f.size).sum();
            let installed = !files.is_empty() && files.iter().all(|f| f.installed);
            let has_urls = files.iter().all(|f| !f.url.trim().is_empty());
            CatalogModel {
                id: m.id.clone(),
                version: m.version.clone(),
                display_name: m.display_name.clone(),
                description: m.description.clone(),
                license: m.license.clone(),
                license_url: m.license_url.clone(),
                source_url: m.source_url.clone(),
                model_card_url: m.model_card_url.clone(),
                files,
                total_size,
                installed,
                has_urls,
            }
        })
        .collect();
    ModelCatalog {
        manifest_path: manifest::manifest_path().to_string_lossy().to_string(),
        models,
    }
}

#[tauri::command]
pub async fn get_model_catalog() -> Result<ModelCatalog, MediaMindError> {
    Ok(build_catalog())
}

/// Download every missing file of a model. Files are streamed to `.part`,
/// verified, then atomically renamed into place. Progress is emitted on the
/// `model-download` event.
#[tauri::command]
pub async fn download_model(app: AppHandle, model_id: String) -> Result<(), MediaMindError> {
    let manifest = manifest::load_manifest();
    let model = manifest
        .models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| MediaMindError::NotFound(format!("Model not in manifest: {}", model_id)))?
        .clone();

    if model.files.is_empty() {
        return Err(MediaMindError::Config(
            "This model has no files in the manifest".into(),
        ));
    }

    let dir = default_model_dir();
    for file in &model.files {
        let dest = dir.join(file.local_name());
        let exists = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        let current_ok = exists > 0 && (file.size == 0 || exists == file.size);
        if current_ok {
            continue;
        }
        let mut urls = vec![file.url.clone()];
        if !file.mirror_url.trim().is_empty() {
            urls.push(file.mirror_url.clone());
        }
        download::download_file(&app, &model.id, &urls, &dest, &file.sha256, file.size).await?;
    }
    Ok(())
}

/// Remove all installed files for a model (keeps the manifest entry).
#[tauri::command]
pub async fn remove_model(model_id: String) -> Result<(), MediaMindError> {
    let manifest = manifest::load_manifest();
    let model = manifest
        .models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| MediaMindError::NotFound(format!("Model not in manifest: {}", model_id)))?;
    let dir = default_model_dir();
    for file in &model.files {
        let dest = dir.join(file.local_name());
        let _ = std::fs::remove_file(&dest);
        let mut part = dest.as_os_str().to_os_string();
        part.push(".part");
        let _ = std::fs::remove_file(std::path::PathBuf::from(part));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct FileVerify {
    pub filename: String,
    pub ok: bool,
    pub expected_sha256: String,
}

/// Recompute SHA-256 for every installed file and compare with the manifest.
#[tauri::command]
pub async fn verify_model(model_id: String) -> Result<Vec<FileVerify>, MediaMindError> {
    let manifest = manifest::load_manifest();
    let model = manifest
        .models
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| MediaMindError::NotFound(format!("Model not in manifest: {}", model_id)))?;
    let dir = default_model_dir();
    let mut out = Vec::new();
    for file in &model.files {
        let dest = dir.join(file.local_name());
        let ok = download::verify_file(&dest, &file.sha256)?;
        out.push(FileVerify {
            filename: file.local_name().to_string(),
            ok,
            expected_sha256: file.sha256.clone(),
        });
    }
    Ok(out)
}

/// Replace the local manifest, optionally fetching it from a URL first.
#[tauri::command]
pub async fn reload_manifest(manifest_url: Option<String>) -> Result<ModelCatalog, MediaMindError> {
    if let Some(url) = manifest_url.filter(|u| !u.trim().is_empty()) {
        manifest::fetch_manifest(url.trim()).await?;
    }
    Ok(build_catalog())
}
