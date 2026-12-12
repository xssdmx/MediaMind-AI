//! Collection management commands

use crate::db::models::Collection;
use crate::db::repository::CollectionRepository;
use crate::error::MediaMindError;
use crate::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct CollectionWithCount {
    pub collection: Collection,
    pub item_count: i64,
}

/// Create a new collection
#[tauri::command]
pub async fn create_collection(
    state: State<'_, Arc<AppState>>,
    name: String,
    description: Option<String>,
) -> Result<Collection, MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.create(&name, description.as_deref())
}

/// List all collections
#[tauri::command]
pub async fn list_collections(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<CollectionWithCount>, MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    let collections = repo.list()?;

    let mut result = Vec::new();
    for col in collections {
        let count = repo.item_count(&col.id)?;
        result.push(CollectionWithCount {
            collection: col,
            item_count: count,
        });
    }

    Ok(result)
}

/// Delete a collection
#[tauri::command]
pub async fn delete_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.delete(&collection_id)
}

/// Rename a collection
#[tauri::command]
pub async fn rename_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
    name: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.rename(&collection_id, &name)
}

/// Get a single collection
#[tauri::command]
pub async fn get_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
) -> Result<Option<Collection>, MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.get(&collection_id)
}

/// Add asset to collection
#[tauri::command]
pub async fn add_to_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
    asset_id: i64,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.add_item(&collection_id, asset_id)
}

/// Add several assets to a collection in one call.
#[tauri::command]
pub async fn add_assets_to_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
    asset_ids: Vec<i64>,
) -> Result<i64, MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    for asset_id in &asset_ids {
        repo.add_item(&collection_id, *asset_id)?;
    }
    Ok(asset_ids.len() as i64)
}

/// Remove asset from collection
#[tauri::command]
pub async fn remove_from_collection(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
    asset_id: i64,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.remove_item(&collection_id, asset_id)
}

/// Get asset IDs in a collection
#[tauri::command]
pub async fn get_collection_items(
    state: State<'_, Arc<AppState>>,
    collection_id: String,
) -> Result<Vec<i64>, MediaMindError> {
    let db = state.db.read().await;
    let repo = CollectionRepository::new(&db);
    repo.get_items(&collection_id)
}

/// Export assets to a target directory
#[tauri::command]
pub async fn export_assets(
    state: State<'_, Arc<AppState>>,
    asset_ids: Vec<i64>,
    target_dir: String,
) -> Result<ExportResult, MediaMindError> {
    let db = state.db.read().await;
    let asset_repo = crate::db::repository::MediaAssetRepository::new(&db);
    let source_repo = crate::db::repository::MediaSourceRepository::new(&db);

    std::fs::create_dir_all(&target_dir)?;

    let mut exported = 0i64;
    let mut failed = 0i64;
    let mut errors = Vec::new();

    for asset_id in asset_ids {
        let asset = match asset_repo.get(asset_id)? {
            Some(a) => a,
            None => {
                failed += 1;
                errors.push(format!("Asset {} not found", asset_id));
                continue;
            }
        };

        let source = match source_repo.get(&asset.source_id)? {
            Some(s) => s,
            None => {
                failed += 1;
                errors.push(format!("Source {} not found", asset.source_id));
                continue;
            }
        };

        let src_path = crate::fs::join_path(&source.root_path, &asset.relative_path);
        let dest_path = std::path::Path::new(&target_dir).join(&asset.filename);

        // Handle duplicate filenames
        let dest_path = if dest_path.exists() {
            let stem = std::path::Path::new(&asset.filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("file");
            let ext = std::path::Path::new(&asset.filename)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");
            let new_name = format!("{}_copy_{}.{}", stem, asset_id, ext);
            std::path::Path::new(&target_dir).join(new_name)
        } else {
            dest_path
        };

        match std::fs::copy(&src_path, &dest_path) {
            Ok(_) => exported += 1,
            Err(e) => {
                failed += 1;
                errors.push(format!("Failed to copy {}: {}", src_path, e));
            }
        }
    }

    Ok(ExportResult {
        exported,
        failed,
        errors,
    })
}

#[derive(Debug, Serialize)]
pub struct ExportResult {
    pub exported: i64,
    pub failed: i64,
    pub errors: Vec<String>,
}
