//! Subtitle extraction for videos.
//!
//! Supports sidecar `.srt/.ass/.ssa/.vtt` files and embedded text subtitle
//! streams. Bitmap subtitles (PGS/DVD) cannot be converted to text and are
//! skipped. Extracted cues land in `media_transcript`, which search reads.

use std::path::{Path, PathBuf};

use crate::db::database::Database;
use crate::db::models::MediaTranscript;
use crate::db::repository::TranscriptRepository;
use crate::error::MediaMindError;

const MAX_CUES_PER_ASSET: usize = 5_000;
const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt"];

/// Extract all available subtitles for `video_path` and replace the asset's
/// cues. Returns the number of stored cues.
pub fn extract_and_store(
    db: &Database,
    video_path: &Path,
    asset_id: i64,
) -> Result<usize, MediaMindError> {
    let mut texts: Vec<String> = Vec::new();

    // Sidecar subtitles win because they often include a better translation
    // than the embedded stream. Prefer Chinese variants when several exist.
    let mut sidecars = find_sidecars(video_path);
    sidecars.sort();
    let chinese: Vec<PathBuf> = sidecars
        .iter()
        .filter(|path| is_chinese_path(path))
        .cloned()
        .collect();
    let selected = if chinese.is_empty() {
        sidecars.into_iter().take(1).collect::<Vec<_>>()
    } else {
        chinese
    };

    for path in selected {
        if let Some(text) = read_subtitle_file(&path) {
            texts.push(text);
        }
    }

    let mut cues: Vec<(i64, i64, String)> = Vec::new();
    for text in &texts {
        cues.extend(parse_srt(text));
    }

    // A malformed or empty sidecar should not hide a usable embedded track.
    if cues.is_empty() {
        let mut streams = embedded_text_streams(video_path);
        if streams
            .iter()
            .any(|(_, language)| is_chinese_language(language))
        {
            streams.retain(|(_, language)| is_chinese_language(language));
        } else {
            streams.truncate(1);
        }
        for (index, _) in streams {
            if let Some(srt) = extract_stream(video_path, index) {
                cues.extend(parse_srt(&srt));
            }
        }
    }

    cues.sort_by_key(|cue| cue.0);
    cues.dedup();
    cues.truncate(MAX_CUES_PER_ASSET);

    if cues.is_empty() {
        return Ok(0);
    }

    let rows: Vec<MediaTranscript> = cues
        .into_iter()
        .map(|(start_ms, end_ms, content)| MediaTranscript {
            id: None,
            asset_id,
            start_ms,
            end_ms,
            content,
        })
        .collect();

    TranscriptRepository::new(db).replace_for_asset(asset_id, &rows)?;
    Ok(rows.len())
}

fn find_sidecars(video_path: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let stem = match video_path.file_stem().and_then(|s| s.to_str()) {
        Some(stem) => stem,
        None => return found,
    };
    let parent = video_path.parent().unwrap_or_else(|| Path::new("."));
    let languages = ["zh", "chs", "chi", "cn", "zh-cn", "zh-hans", "eng", "en"];

    for ext in SUBTITLE_EXTENSIONS {
        let direct = video_path.with_extension(ext);
        if direct.is_file() {
            found.push(direct);
        }
        for language in languages {
            let candidate = parent.join(format!("{}.{}.{}", stem, language, ext));
            if candidate.is_file() {
                found.push(candidate);
            }
            let upper = parent.join(format!("{}.{}.{}", stem, language, ext.to_uppercase()));
            if upper.is_file() {
                found.push(upper);
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

fn is_chinese_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(|name| {
            let lower = name.to_lowercase();
            lower.contains(".zh")
                || lower.contains(".chs")
                || lower.contains(".chi")
                || lower.contains(".cn.")
                || lower.ends_with(".cn.srt")
                || lower.ends_with(".cn.ass")
        })
        .unwrap_or(false)
}

fn is_chinese_language(language: &str) -> bool {
    let lower = language.to_lowercase();
    matches!(
        lower.as_str(),
        "zh" | "zho" | "chi" | "chs" | "cht" | "cn" | "zh-cn" | "zh-hans" | "zh-hant"
    )
}

fn read_subtitle_file(path: &Path) -> Option<String> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext == "ass" || ext == "ssa" {
        convert_to_srt(path)
    } else {
        std::fs::read(path).ok().map(|bytes| decode_text(&bytes))
    }
}

/// Decode a subtitle file, honouring a UTF-8/UTF-16 BOM. Chinese subtitle
/// sidecars are commonly UTF-8 or UTF-16; GBK without a BOM falls back to
/// lossy UTF-8 rather than dropping the file entirely.
fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(rest).to_string()
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        decode_utf16(rest, true)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        decode_utf16(rest, false)
    } else {
        String::from_utf8_lossy(bytes).to_string()
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

fn convert_to_srt(path: &Path) -> Option<String> {
    let output = crate::process::command("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            path.to_string_lossy().as_ref(),
            "-f",
            "srt",
            "-",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

fn embedded_text_streams(video_path: &Path) -> Vec<(i64, String)> {
    let output = match crate::process::command("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "s",
            "-show_entries",
            "stream=index,codec_name:stream_tags=language",
            "-of",
            "json",
            video_path.to_string_lossy().as_ref(),
        ])
        .output()
    {
        Ok(output) if output.status.success() => output,
        _ => return Vec::new(),
    };

    let json: serde_json::Value = match serde_json::from_slice(&output.stdout) {
        Ok(json) => json,
        Err(_) => return Vec::new(),
    };
    let streams = match json.get("streams").and_then(|value| value.as_array()) {
        Some(streams) => streams,
        None => return Vec::new(),
    };

    let mut found: Vec<(i64, String)> = Vec::new();
    for stream in streams {
        let codec = stream
            .get("codec_name")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if !matches!(
            codec,
            "subrip" | "ass" | "ssa" | "webvtt" | "mov_text" | "text" | "srt"
        ) {
            continue;
        }
        let Some(index) = stream.get("index").and_then(|value| value.as_i64()) else {
            continue;
        };
        let language = stream
            .pointer("/tags/language")
            .or_else(|| stream.get("language"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_lowercase();
        found.push((index, language));
    }

    // Chinese first, then keep the container order for the rest.
    found.sort_by_key(|(_, language)| if is_chinese_language(language) { 0 } else { 1 });
    found
}

fn extract_stream(video_path: &Path, index: i64) -> Option<String> {
    let output = crate::process::command("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            video_path.to_string_lossy().as_ref(),
            "-map",
            &format!("0:{}", index),
            "-f",
            "srt",
            "-",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Parse SRT/WebVTT text into `(start_ms, end_ms, content)` cues.
fn parse_srt(text: &str) -> Vec<(i64, i64, String)> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();

    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let Some(arrow) = lines.iter().position(|line| line.contains("-->")) else {
            continue;
        };
        let timing = lines[arrow];
        let Some((start_raw, end_raw)) = timing.split_once("-->") else {
            continue;
        };
        let Some(start_ms) = parse_timestamp(start_raw.trim()) else {
            continue;
        };
        let end_token = end_raw.trim().split_whitespace().next().unwrap_or("");
        let Some(end_ms) = parse_timestamp(end_token) else {
            continue;
        };
        let content = lines[arrow + 1..].join(" ").trim().to_string();
        if !content.is_empty() && end_ms >= start_ms {
            cues.push((start_ms, end_ms, content));
        }
    }
    cues
}

fn parse_timestamp(raw: &str) -> Option<i64> {
    let cleaned = raw.trim().replace(',', ".");
    let parts: Vec<&str> = cleaned.split(':').collect();
    let (hours, minutes, seconds) = match parts.len() {
        3 => (
            parts[0].parse::<f64>().ok()?,
            parts[1].parse::<f64>().ok()?,
            parts[2].parse::<f64>().ok()?,
        ),
        2 => (
            0.0,
            parts[0].parse::<f64>().ok()?,
            parts[1].parse::<f64>().ok()?,
        ),
        _ => return None,
    };
    let total = hours * 3600.0 + minutes * 60.0 + seconds;
    if total < 0.0 {
        return None;
    }
    Some((total * 1000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt_cues() {
        let srt = "1\n00:00:01,500 --> 00:00:03,000\nHello there\n\n\
                   2\n00:00:04,000 --> 00:00:05,250\nGeneral Kenobi\n";
        let cues = parse_srt(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0], (1_500, 3_000, "Hello there".to_string()));
        assert_eq!(cues[1], (4_000, 5_250, "General Kenobi".to_string()));
    }

    #[test]
    fn parses_vtt_with_cue_ids_and_settings() {
        let vtt = "WEBVTT\n\ncue-1\n00:01.000 --> 00:02.500 align:start position:0%\nHi\n";
        let cues = parse_srt(vtt);
        assert_eq!(cues, vec![(1_000, 2_500, "Hi".to_string())]);
    }

    #[test]
    fn rejects_bad_timestamps() {
        assert_eq!(parse_timestamp("nope"), None);
        assert_eq!(parse_timestamp("00:00:02.250"), Some(2_250));
    }
}
