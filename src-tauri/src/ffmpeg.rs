//! FFmpeg discovery and one-click installation.
//!
//! MediaMind shells out to `ffmpeg` for video posters, keyframes and
//! subtitles. We prefer a copy we downloaded into the app data directory and
//! fall back to whatever is on `PATH`, so Settings can offer an "Install"
//! button instead of telling the user to open a terminal.

use crate::error::MediaMindError;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Hard cap for a downloaded build so a wrong URL cannot fill the disk.
const MAX_DOWNLOAD_BYTES: u64 = 400 * 1024 * 1024;

#[derive(Debug, serde::Serialize)]
pub struct FfmpegInstallResult {
    pub ffmpeg: String,
    pub ffprobe: Option<String>,
}

/// Directory holding the managed ffmpeg / ffprobe binaries.
pub fn bin_dir() -> Result<PathBuf, MediaMindError> {
    let base = dirs::data_dir()
        .ok_or_else(|| MediaMindError::Config("Could not determine data directory".to_string()))?;
    Ok(base.join("MediaMind-AI").join("bin"))
}

fn exe_name(name: &str) -> String {
    if cfg!(windows) {
        format!("{}.exe", name)
    } else {
        name.to_string()
    }
}

/// Path of a managed binary, if we downloaded one.
pub fn local_binary(name: &str) -> Option<PathBuf> {
    let path = bin_dir().ok()?.join(exe_name(name));
    path.is_file().then_some(path)
}

/// Resolve `name` to the managed binary, then a system install found outside
/// the GUI app's PATH, and finally the bare name so the OS can resolve it.
///
/// GUI apps on macOS/Windows often inherit a minimal PATH (no
/// `/opt/homebrew/bin`, no scoop/choco/winget links), so looking only at PATH
/// made an installed ffmpeg look missing.
pub fn resolve(name: &str) -> String {
    local_binary(name)
        .or_else(|| find_system(name))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string())
}

/// Search the process PATH plus common package-manager locations.
pub fn find_system(name: &str) -> Option<PathBuf> {
    let file = exe_name(name);
    candidate_dirs()
        .into_iter()
        .map(|dir| dir.join(&file))
        .find(|path| path.is_file())
}

/// Try every candidate (managed first, then system locations) and return the
/// first one that actually answers `-version`. A half-finished download in the
/// managed bin dir must not shadow a working system install.
pub fn probe() -> Option<PathBuf> {
    let file = exe_name("ffmpeg");
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(path) = local_binary("ffmpeg") {
        candidates.push(path);
    }
    for dir in candidate_dirs() {
        let path = dir.join(&file);
        if path.is_file() {
            candidates.push(path);
        }
    }

    candidates.into_iter().find(|path| binary_works(path))
}

fn binary_works(path: &Path) -> bool {
    std::process::Command::new(path)
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/usr/bin"));
        dirs.push(PathBuf::from("/opt/local/bin"));
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join(r"Microsoft\WinGet\Links"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            dirs.push(PathBuf::from(profile).join(r"scoop\shims"));
        }
        dirs.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
        dirs.push(PathBuf::from(r"C:\ffmpeg\bin"));
        dirs.push(PathBuf::from(r"C:\Program Files\ffmpeg\bin"));
        dirs.push(PathBuf::from(r"C:\Program Files (x86)\ffmpeg\bin"));
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        dirs.push(PathBuf::from("/usr/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/snap/bin"));
    }

    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }

    dirs
}

pub fn is_installed() -> bool {
    local_binary("ffmpeg").is_some()
}

/// Static build URLs per platform. macOS ships `ffmpeg` and `ffprobe` as
/// separate archives, so it needs two entries.
fn archive_urls() -> Vec<&'static str> {
    #[cfg(target_os = "windows")]
    {
        vec![
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        vec![
            "https://evermeet.cx/ffmpeg/getrelease/zip",
            "https://evermeet.cx/ffmpeg/getrelease/ffprobe/zip",
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec!["https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz"]
    }
    #[cfg(not(any(windows, unix)))]
    {
        Vec::new()
    }
}

fn archive_extension() -> &'static str {
    if cfg!(windows) || cfg!(target_os = "macos") {
        "zip"
    } else {
        "tar.xz"
    }
}

/// Download a static build, extract it and copy `ffmpeg` (and `ffprobe` when
/// present) into the managed bin directory.
pub async fn install() -> Result<FfmpegInstallResult, MediaMindError> {
    let urls = archive_urls();
    if urls.is_empty() {
        return Err(MediaMindError::Config(
            "No automatic ffmpeg build is available for this platform. Install ffmpeg with your \
             package manager, then press Re-check."
                .to_string(),
        ));
    }

    let dir = bin_dir()?;
    tokio::fs::create_dir_all(&dir).await?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30 * 60))
        .user_agent("MediaMind-AI")
        .build()
        .map_err(|e| MediaMindError::Unknown(format!("HTTP client error: {}", e)))?;

    for url in urls {
        let stem = format!("mediamind-ffmpeg-{}", uuid::Uuid::new_v4());
        let archive = std::env::temp_dir().join(format!("{}.{}", stem, archive_extension()));
        let extract_dir = std::env::temp_dir().join(&stem);

        let result = async {
            download(&client, url, &archive).await?;
            tokio::fs::create_dir_all(&extract_dir).await?;
            extract(&archive, &extract_dir)?;
            copy_binaries(&extract_dir, &dir)
        }
        .await;

        let _ = tokio::fs::remove_file(&archive).await;
        let _ = tokio::fs::remove_dir_all(&extract_dir).await;

        result?;
    }

    let ffmpeg = local_binary("ffmpeg").ok_or_else(|| {
        MediaMindError::Unknown(
            "The downloaded archive did not contain an ffmpeg executable".to_string(),
        )
    })?;

    // Refuse to keep a binary that cannot run on this machine (wrong arch,
    // truncated download); otherwise it would shadow a working system copy.
    if !binary_works(&ffmpeg) {
        let _ = std::fs::remove_file(&ffmpeg);
        return Err(MediaMindError::Unknown(
            "The downloaded ffmpeg could not be executed on this system. Install ffmpeg with \
             your package manager instead."
                .to_string(),
        ));
    }

    if let Some(ffprobe) = local_binary("ffprobe") {
        if !binary_works(&ffprobe) {
            let _ = std::fs::remove_file(&ffprobe);
        }
    }

    Ok(FfmpegInstallResult {
        ffmpeg: ffmpeg.to_string_lossy().to_string(),
        ffprobe: local_binary("ffprobe").map(|p| p.to_string_lossy().to_string()),
    })
}

async fn download(client: &reqwest::Client, url: &str, dest: &Path) -> Result<(), MediaMindError> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| MediaMindError::Unknown(format!("Download failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(MediaMindError::Unknown(format!(
            "Download failed: HTTP {} for {}",
            response.status(),
            url
        )));
    }

    if let Some(len) = response.content_length() {
        if len > MAX_DOWNLOAD_BYTES {
            return Err(MediaMindError::Unknown(format!(
                "Refusing to download {} bytes (limit {} bytes)",
                len, MAX_DOWNLOAD_BYTES
            )));
        }
    }

    let mut response = response;
    let mut file = tokio::fs::File::create(dest).await?;
    let mut total: u64 = 0;

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| MediaMindError::Unknown(format!("Download interrupted: {}", e)))?
    {
        total += chunk.len() as u64;
        if total > MAX_DOWNLOAD_BYTES {
            return Err(MediaMindError::Unknown(
                "Download exceeded the size limit".to_string(),
            ));
        }
        file.write_all(&chunk).await?;
    }

    file.flush().await?;
    Ok(())
}

/// Extract with the platform's own tooling (`Expand-Archive`, `unzip`, `tar`)
/// so no archive-handling crates or native libraries are required.
fn extract(archive: &Path, out: &Path) -> Result<(), MediaMindError> {
    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            archive.display(),
            out.display()
        );
        let mut cmd = crate::process::command("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        run(cmd)?;
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = crate::process::command("unzip");
        cmd.args([
            "-o",
            archive.to_string_lossy().as_ref(),
            "-d",
            out.to_string_lossy().as_ref(),
        ]);
        run(cmd)?;
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut cmd = crate::process::command("tar");
        cmd.args([
            "-xJf",
            archive.to_string_lossy().as_ref(),
            "-C",
            out.to_string_lossy().as_ref(),
        ]);
        run(cmd)?;
    }

    Ok(())
}

fn run(mut cmd: std::process::Command) -> Result<(), MediaMindError> {
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(MediaMindError::Unknown(format!(
            "Extraction failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(())
}

/// Copy the executables out of the extracted tree, flattening any nested
/// `bin/` directory the release archive may have.
fn copy_binaries(root: &Path, dir: &Path) -> Result<(), MediaMindError> {
    for name in ["ffmpeg", "ffprobe"] {
        let target = exe_name(name);
        let found = walkdir::WalkDir::new(root)
            .max_depth(5)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .find(|entry| {
                entry.file_type().is_file()
                    && entry
                        .file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case(&target)
            });

        let entry = match found {
            Some(entry) => entry,
            None => continue,
        };

        let dest = dir.join(&target);
        std::fs::copy(entry.path(), &dest)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&dest)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&dest, perms)?;
        }
    }

    Ok(())
}
