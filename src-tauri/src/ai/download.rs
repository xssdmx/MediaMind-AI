//! Resumable, SHA-256-verified model file downloads.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::error::MediaMindError;

pub const PROGRESS_EVENT: &str = "model-download";

#[derive(Debug, Clone, Serialize)]
pub struct DownloadEvent {
    pub model_id: String,
    pub filename: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: u8,
    pub status: String,
    pub error: Option<String>,
}

fn emit(
    app: &AppHandle,
    model_id: &str,
    filename: &str,
    downloaded: u64,
    total: u64,
    status: &str,
    error: Option<String>,
) {
    let percent = if total > 0 {
        ((downloaded as f64 / total as f64) * 100.0).min(100.0) as u8
    } else {
        0
    };
    let _ = app.emit(
        PROGRESS_EVENT,
        DownloadEvent {
            model_id: model_id.to_string(),
            filename: filename.to_string(),
            downloaded,
            total,
            percent,
            status: status.to_string(),
            error,
        },
    );
}

fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_os_string();
    s.push(".part");
    PathBuf::from(s)
}

fn sha256_of(path: &Path) -> Result<String, MediaMindError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = std::io::Read::read(&mut file, &mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Download `urls[0]` (or a mirror) to `dest`, resuming from an existing
/// `.part` file when the server supports Range requests. Every URL is retried
/// up to 3 times before the next mirror is tried.
pub async fn download_file(
    app: &AppHandle,
    model_id: &str,
    urls: &[String],
    dest: &Path,
    expected_sha: &str,
    expected_size: u64,
) -> Result<(), MediaMindError> {
    let candidates: Vec<&str> = urls
        .iter()
        .map(|u| u.trim())
        .filter(|u| !u.is_empty())
        .collect();
    if candidates.is_empty() {
        return Err(MediaMindError::Config(
            "This file has no download URL in the manifest".into(),
        ));
    }

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = part_path(dest);
    let filename = dest
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60 * 30))
        .build()
        .map_err(|e| MediaMindError::Config(format!("HTTP client error: {}", e)))?;

    let mut last_error = String::new();
    for (url_idx, url) in candidates.iter().enumerate() {
        let last_url = url_idx + 1 == candidates.len();
        for attempt in 1..=3u32 {
            let existing = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            let mut req = client.get(*url);
            if existing > 0 {
                req = req.header(reqwest::header::RANGE, format!("bytes={}-", existing));
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if !(status.is_success() || status == reqwest::StatusCode::PARTIAL_CONTENT) {
                        last_error = format!("HTTP {}", status);
                    } else {
                        // 200 means the server ignored Range: restart from scratch.
                        let resume = status == reqwest::StatusCode::PARTIAL_CONTENT;
                        let already = if resume { existing } else { 0 };
                        let total = if resp.content_length().unwrap_or(0) > 0 {
                            resp.content_length().unwrap_or(0) + already
                        } else {
                            expected_size
                        };

                        let mut file = std::fs::OpenOptions::new()
                            .create(true)
                            .write(true)
                            .append(resume)
                            .truncate(!resume)
                            .open(&part)?;

                        emit(
                            app,
                            model_id,
                            &filename,
                            already,
                            total,
                            "downloading",
                            None,
                        );

                        let mut downloaded = already;
                        let mut last_emit = already;
                        let mut response = resp;
                        let mut stream_error: Option<String> = None;
                        loop {
                            match response.chunk().await {
                                Ok(Some(chunk)) => {
                                    file.write_all(&chunk)?;
                                    downloaded += chunk.len() as u64;
                                    if downloaded - last_emit >= 256 * 1024
                                        || (total > 0 && downloaded >= total)
                                    {
                                        emit(
                                            app,
                                            model_id,
                                            &filename,
                                            downloaded,
                                            total,
                                            "downloading",
                                            None,
                                        );
                                        last_emit = downloaded;
                                    }
                                }
                                Ok(None) => break,
                                Err(e) => {
                                    stream_error = Some(format!("Transfer interrupted: {}", e));
                                    break;
                                }
                            }
                        }
                        let _ = file.flush();

                        if let Some(err) = stream_error {
                            last_error = err;
                        } else {
                            let actual = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                            emit(app, model_id, &filename, actual, total, "verifying", None);

                            if expected_size > 0 && actual != expected_size {
                                last_error = format!(
                                    "Size mismatch: expected {} bytes, got {}",
                                    expected_size, actual
                                );
                                let _ = std::fs::remove_file(&part);
                            } else if !expected_sha.trim().is_empty() {
                                let actual_sha = sha256_of(&part)?;
                                if !actual_sha.eq_ignore_ascii_case(expected_sha.trim()) {
                                    last_error = format!(
                                        "SHA-256 mismatch (expected {}, got {})",
                                        expected_sha, actual_sha
                                    );
                                    let _ = std::fs::remove_file(&part);
                                } else {
                                    return install(
                                        &part, dest, app, model_id, &filename, actual, total,
                                    );
                                }
                            } else {
                                return install(
                                    &part, dest, app, model_id, &filename, actual, total,
                                );
                            }
                        }
                    }
                }
                Err(e) => last_error = format!("Network error: {}", e),
            }

            let give_up = attempt == 3 && last_url;
            emit(
                app,
                model_id,
                &filename,
                0,
                0,
                if give_up { "error" } else { "retrying" },
                Some(last_error.clone()),
            );
            if attempt < 3 {
                tokio::time::sleep(std::time::Duration::from_secs(2 * attempt as u64)).await;
            }
        }
        if !last_url {
            // The primary failed; give the mirror a moment before continuing.
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    }

    Err(MediaMindError::Config(format!(
        "Download failed: {}",
        last_error
    )))
}

fn install(
    part: &Path,
    dest: &Path,
    app: &AppHandle,
    model_id: &str,
    filename: &str,
    downloaded: u64,
    total: u64,
) -> Result<(), MediaMindError> {
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(part, dest)?;
    emit(app, model_id, filename, downloaded, total, "done", None);
    Ok(())
}

/// Verify an installed file against an expected SHA-256 (no-op when empty).
pub fn verify_file(path: &Path, expected_sha: &str) -> Result<bool, MediaMindError> {
    if expected_sha.trim().is_empty() {
        return Ok(path.is_file());
    }
    if !path.is_file() {
        return Ok(false);
    }
    Ok(sha256_of(path)?.eq_ignore_ascii_case(expected_sha.trim()))
}
