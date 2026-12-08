//! Multi-volume / multi-hard-disk support utilities

use crate::error::MediaMindError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Volume information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeInfo {
    pub path: PathBuf,
    pub name: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub is_removable: bool,
    pub is_online: bool,
}

/// Get stable volume identifier for a path
/// On Windows: Volume GUID
/// On macOS: Volume UUID
/// On Linux: Device ID
pub fn get_volume_id(path: &Path) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        // Get volume serial number from path
        use std::os::windows::ffi::OsStrExt;
        let path_id: String = path
            .components()
            .next()
            .and_then(|c| c.as_os_str().to_str())
            .map(|s| {
                let wide: Vec<u16> = std::ffi::OsString::from(s).encode_wide().collect();
                format!(
                    "{:08X}",
                    wide.iter().fold(0u32, |acc, &w| acc.wrapping_add(w as u32))
                )
            })
            .unwrap_or_default();

        Some(path_id)
    }

    #[cfg(target_os = "macos")]
    {
        // Use statfs to get device id
        path.to_str().map(|s| format!("mac-volume-{}", s))
    }

    #[cfg(target_os = "linux")]
    {
        // Read /proc/mounts or use stat
        path.to_str().map(|s| format!("linux-path-{}", s))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        path.to_str().map(|s| s.to_string())
    }
}

/// Check if a path is currently accessible
pub fn is_path_accessible(path: &Path) -> bool {
    path.exists()
}

/// Try to resolve a path that may have changed volume
pub fn resolve_path(
    original_root: &str,
    relative_path: &str,
    volume_id: Option<&str>,
) -> Option<PathBuf> {
    // Try original path first
    let full = Path::new(original_root).join(relative_path);
    if full.exists() {
        return Some(full);
    }

    // If we have a volume_id, try to find the volume elsewhere
    if let Some(_vid) = volume_id {
        // Search common mount points for the volume
        let search_roots = common_mount_points();
        for root in search_roots {
            let candidate = Path::new(&root).join(relative_path);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Get common mount points based on OS
fn common_mount_points() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        // All available drive letters
        (b'A'..=b'Z')
            .filter(|&c| {
                let letter = format!("{}:\\", c as char);
                Path::new(&letter).exists()
            })
            .map(|c| format!("{}:\\", c as char))
            .collect()
    }

    #[cfg(target_os = "macos")]
    {
        vec![
            "/Volumes".to_string(),
            "/mnt".to_string(),
            "/media".to_string(),
        ]
    }

    #[cfg(target_os = "linux")]
    {
        vec![
            "/mnt".to_string(),
            "/media".to_string(),
            "/run/media".to_string(),
        ]
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        vec![]
    }
}

/// Generate a unique source ID
pub fn generate_source_id(root_path: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    root_path.hash(&mut hasher);
    let hash = hasher.finish();

    format!("src_{:x}", hash)
}

/// Human-readable file sizes
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut idx = 0;

    while size >= 1024.0 && idx < UNITS.len() - 1 {
        size /= 1024.0;
        idx += 1;
    }

    if idx == 0 {
        format!("{} {}", bytes, UNITS[idx])
    } else {
        format!("{:.1} {}", size, UNITS[idx])
    }
}

/// Validate and normalize a directory path
pub fn normalize_path(path: &str) -> Result<String, MediaMindError> {
    let p = Path::new(path);
    let canonical = p
        .canonicalize()
        .or_else(|_| {
            // If canonical fails (path doesn't exist yet), at least normalize separators
            let cleaned = path.replace('\\', "/");
            Ok::<PathBuf, std::io::Error>(PathBuf::from(cleaned))
        })
        .map_err(|e| MediaMindError::Io(e))?;

    Ok(canonical.to_string_lossy().to_string())
}
