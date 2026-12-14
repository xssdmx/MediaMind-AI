//! Collection management commands

use crate::db::models::{Collection, MediaAsset, SmartCollection, SmartCollectionRules};
use crate::db::repository::{
    CollectionRepository, MediaAssetRepository, SmartCollectionRepository,
};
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

/// Smart collection plus the number of assets it currently matches.
#[derive(Debug, Serialize)]
pub struct SmartCollectionWithCount {
    pub collection: SmartCollection,
    pub item_count: i64,
}

#[derive(Debug, Serialize)]
pub struct SmartCollectionAssets {
    pub assets: Vec<MediaAsset>,
    pub total: i64,
}

fn with_count(
    repo: &SmartCollectionRepository,
    collection: SmartCollection,
) -> Result<SmartCollectionWithCount, MediaMindError> {
    let item_count = repo.item_count(&collection)?;
    Ok(SmartCollectionWithCount {
        collection,
        item_count,
    })
}

/// Create a rule-driven collection. With auto-update off the matching ids are
/// snapshotted immediately; with it on they are recomputed on every read.
#[tauri::command]
pub async fn create_smart_collection(
    state: State<'_, Arc<AppState>>,
    name: String,
    rules: SmartCollectionRules,
    auto_update: bool,
) -> Result<SmartCollectionWithCount, MediaMindError> {
    let db = state.db.read().await;
    let repo = SmartCollectionRepository::new(&db);
    let collection = repo.create(name.trim(), &rules, auto_update)?;
    with_count(&repo, collection)
}

#[tauri::command]
pub async fn update_smart_collection(
    state: State<'_, Arc<AppState>>,
    smart_collection_id: String,
    name: String,
    rules: SmartCollectionRules,
    auto_update: bool,
) -> Result<SmartCollectionWithCount, MediaMindError> {
    let db = state.db.read().await;
    let repo = SmartCollectionRepository::new(&db);
    let collection = repo.update(&smart_collection_id, name.trim(), &rules, auto_update)?;
    with_count(&repo, collection)
}

#[tauri::command]
pub async fn delete_smart_collection(
    state: State<'_, Arc<AppState>>,
    smart_collection_id: String,
) -> Result<(), MediaMindError> {
    let db = state.db.read().await;
    SmartCollectionRepository::new(&db).delete(&smart_collection_id)
}

#[tauri::command]
pub async fn list_smart_collections(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<SmartCollectionWithCount>, MediaMindError> {
    let db = state.db.read().await;
    let repo = SmartCollectionRepository::new(&db);
    let collections = repo.list()?;
    let mut result = Vec::with_capacity(collections.len());
    for collection in collections {
        result.push(with_count(&repo, collection)?);
    }
    Ok(result)
}

#[tauri::command]
pub async fn get_smart_collection(
    state: State<'_, Arc<AppState>>,
    smart_collection_id: String,
) -> Result<Option<SmartCollectionWithCount>, MediaMindError> {
    let db = state.db.read().await;
    let repo = SmartCollectionRepository::new(&db);
    match repo.get(&smart_collection_id)? {
        Some(collection) => Ok(Some(with_count(&repo, collection)?)),
        None => Ok(None),
    }
}

/// Assets currently in a smart collection, in capture-date order.
#[tauri::command]
pub async fn list_smart_collection_assets(
    state: State<'_, Arc<AppState>>,
    smart_collection_id: String,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<SmartCollectionAssets, MediaMindError> {
    let db = state.db.read().await;
    let repo = SmartCollectionRepository::new(&db);
    let collection = repo.get(&smart_collection_id)?.ok_or_else(|| {
        MediaMindError::NotFound(format!("smart collection {}", smart_collection_id))
    })?;
    let limit = limit.unwrap_or(200);
    let offset = offset.unwrap_or(0);

    let (ids, total) = if collection.auto_update {
        (
            repo.matching_ids(&collection.rules, limit, offset)?,
            repo.count_matching(&collection.rules)?,
        )
    } else {
        (
            repo.snapshot_ids(&smart_collection_id, limit, offset)?,
            repo.snapshot_count(&smart_collection_id)?,
        )
    };

    // get_many does not preserve the requested order, so re-sort by id order.
    let by_id: std::collections::HashMap<i64, MediaAsset> = MediaAssetRepository::new(&db)
        .get_many(&ids)?
        .into_iter()
        .filter_map(|asset| asset.id.map(|id| (id, asset)))
        .collect();
    let ordered: Vec<MediaAsset> = ids.iter().filter_map(|id| by_id.get(id).cloned()).collect();

    Ok(SmartCollectionAssets {
        assets: ordered,
        total,
    })
}

/// Re-evaluate a snapshot collection right now.
#[tauri::command]
pub async fn refresh_smart_collection(
    state: State<'_, Arc<AppState>>,
    smart_collection_id: String,
) -> Result<SmartCollectionWithCount, MediaMindError> {
    let db = state.db.read().await;
    let repo = SmartCollectionRepository::new(&db);
    repo.refresh(&smart_collection_id)?;
    let collection = repo.get(&smart_collection_id)?.ok_or_else(|| {
        MediaMindError::NotFound(format!("smart collection {}", smart_collection_id))
    })?;
    with_count(&repo, collection)
}

/// Live match count for the rule editor preview.
#[tauri::command]
pub async fn preview_smart_collection(
    state: State<'_, Arc<AppState>>,
    rules: SmartCollectionRules,
) -> Result<i64, MediaMindError> {
    let db = state.db.read().await;
    SmartCollectionRepository::new(&db).count_matching(&rules)
}
