//! Movie-level metadata: title, year, actors.
//!
//! Sources, in increasing priority: filename, embedded container tags and a
//! Kodi/Jellyfin-style `.nfo` sidecar. Everything stays local — no online
//! metadata lookup and no API keys.

use std::path::{Path, PathBuf};

use crate::db::database::Database;
use crate::db::models::MovieMeta;
use crate::db::repository::MovieMetaRepository;
use crate::error::MediaMindError;

/// Release/quality tokens that are never part of a title.
const QUALITY_TOKENS: &[&str] = &[
    "2160p",
    "1080p",
    "1080i",
    "720p",
    "480p",
    "576p",
    "4k",
    "uhd",
    "hdr",
    "hdr10",
    "dv",
    "bluray",
    "blu-ray",
    "brrip",
    "bdrip",
    "webrip",
    "web-dl",
    "webdl",
    "web",
    "hdtv",
    "dvdrip",
    "dvd",
    "remux",
    "x264",
    "x265",
    "h264",
    "h265",
    "hevc",
    "avc",
    "aac",
    "ac3",
    "dts",
    "truehd",
    "atmos",
    "10bit",
    "8bit",
    "proper",
    "repack",
    "extended",
    "imax",
    "internal",
    "remastered",
];

pub fn extract_and_store(
    db: &Database,
    video_path: &Path,
    asset_id: i64,
) -> Result<(), MediaMindError> {
    let mut meta = MovieMeta {
        asset_id,
        ..Default::default()
    };
    let mut sources: Vec<&str> = Vec::new();

    if let Some((title, year)) = parse_filename(video_path) {
        meta.title = Some(title);
        meta.year = year;
        sources.push("filename");
    }

    if let Some(tags) = read_embedded_tags(video_path) {
        if tags.title.is_some() {
            meta.title = tags.title;
        }
        if tags.year.is_some() {
            meta.year = tags.year;
        }
        if !tags.actors.is_empty() {
            meta.actors = tags.actors;
        }
        sources.push("tags");
    }

    if let Some(nfo) = read_nfo(video_path) {
        if nfo.title.is_some() {
            meta.title = nfo.title;
        }
        if nfo.year.is_some() {
            meta.year = nfo.year;
        }
        if !nfo.actors.is_empty() {
            meta.actors = nfo.actors;
        }
        if nfo.director.is_some() {
            meta.director = nfo.director;
        }
        if nfo.plot.is_some() {
            meta.plot = nfo.plot;
        }
        sources.push("nfo");
    }

    if meta.title.is_none() && meta.year.is_none() && meta.actors.is_empty() {
        return Ok(());
    }
    meta.source = Some(sources.join("+"));
    MovieMetaRepository::new(db).upsert(&meta)
}

/// Extract title and year from a release-style filename.
///
/// `Inception.2010.1080p.BluRay.x264.mkv` -> `("Inception", 2010)`.
pub fn parse_filename(path: &Path) -> Option<(String, Option<i64>)> {
    let stem = path.file_stem()?.to_str()?;
    let cleaned = stem.replace('.', " ").replace('_', " ");
    let mut tokens: Vec<&str> = cleaned.split_whitespace().collect();

    let mut year = None;
    if let Some(pos) = tokens.iter().rposition(|token| {
        token
            .parse::<i64>()
            .map(|value| (1900..=2100).contains(&value))
            .unwrap_or(false)
    }) {
        year = tokens[pos].parse::<i64>().ok();
        tokens.truncate(pos);
    }

    while let Some(last) = tokens.last() {
        let lower = last.to_lowercase();
        if QUALITY_TOKENS.contains(&lower.as_str())
            || (last.starts_with('[') && last.ends_with(']'))
        {
            tokens.pop();
        } else {
            break;
        }
    }

    let title = tokens
        .join(" ")
        .trim_matches(|c| matches!(c, '(' | ')' | '[' | ']' | '-'))
        .trim()
        .to_string();
    if title.is_empty() {
        None
    } else {
        Some((title, year))
    }
}

struct TagMeta {
    title: Option<String>,
    year: Option<i64>,
    actors: Vec<String>,
    director: Option<String>,
    plot: Option<String>,
}

fn read_embedded_tags(video_path: &Path) -> Option<TagMeta> {
    let output = crate::process::command("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format_tags",
            "-of",
            "json",
            video_path.to_string_lossy().as_ref(),
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let tags = json.pointer("/format/tags")?.as_object()?;

    let get = |names: &[&str]| -> Option<String> {
        tags.iter()
            .find(|(key, _)| {
                names
                    .iter()
                    .any(|candidate| key.eq_ignore_ascii_case(*candidate))
            })
            .and_then(|(_, value)| value.as_str())
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };

    let title = get(&["title"]).map(|value| decode_entities(&value));
    let year = get(&["year", "date"]).and_then(|value| extract_year(&value));
    let director = get(&["director"]).map(|value| decode_entities(&value));
    let actors = get(&["actor", "actors", "artist"])
        .map(|value| split_people(&decode_entities(&value)))
        .unwrap_or_default();

    if title.is_none() && year.is_none() && actors.is_empty() && director.is_none() {
        None
    } else {
        Some(TagMeta {
            title,
            year,
            actors,
            director,
            plot: None,
        })
    }
}

fn nfo_candidates(video_path: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(video_path.with_extension("nfo"));
    if let Some(parent) = video_path.parent() {
        candidates.push(parent.join("movie.nfo"));
    }
    candidates
}

fn read_nfo(video_path: &Path) -> Option<TagMeta> {
    for path in nfo_candidates(video_path) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let title = extract_tag(&text, "title").or_else(|| extract_tag(&text, "originaltitle"));
        let year = extract_tag(&text, "year").and_then(|value| extract_year(&value));
        let director = extract_tag(&text, "director");
        let plot = extract_tag(&text, "plot");
        let actors = extract_nfo_actors(&text);

        if title.is_none() && year.is_none() && actors.is_empty() && director.is_none() {
            continue;
        }
        return Some(TagMeta {
            title,
            year,
            actors,
            director,
            plot,
        });
    }
    None
}

fn extract_tag(haystack: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = haystack.find(open.as_str())? + open.len();
    let end = haystack[start..].find(close.as_str())? + start;
    let value = decode_entities(haystack[start..end].trim());
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn extract_nfo_actors(text: &str) -> Vec<String> {
    let mut actors = Vec::new();
    let mut cursor = 0usize;
    while let Some(found) = text[cursor..].find("<actor>") {
        let start = cursor + found;
        let Some(end_rel) = text[start..].find("</actor>") else {
            break;
        };
        let block = &text[start..start + end_rel];
        if let Some(name) = extract_tag(block, "name") {
            if !actors.iter().any(|existing| existing == &name) {
                actors.push(name);
            }
        }
        cursor = start + end_rel;
        if actors.len() >= 20 {
            break;
        }
    }
    actors
}

fn extract_year(raw: &str) -> Option<i64> {
    let digits: String = raw
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.len() < 4 {
        return None;
    }
    let year = digits[..4].parse::<i64>().ok()?;
    if (1900..=2100).contains(&year) {
        Some(year)
    } else {
        None
    }
}

fn split_people(raw: &str) -> Vec<String> {
    raw.split(|c| matches!(c, '/' | ',' | ';' | '、'))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .take(20)
        .collect()
}

fn decode_entities(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_release_filename() {
        let parsed = parse_filename(Path::new("/movies/Inception.2010.1080p.BluRay.x264.mkv"));
        assert_eq!(parsed, Some(("Inception".to_string(), Some(2010))));
    }

    #[test]
    fn keeps_years_and_drops_quality_tokens() {
        let parsed = parse_filename(Path::new("Blade.Runner.2049.2017.2160p.UHD.BluRay.mkv"));
        assert_eq!(parsed, Some(("Blade Runner 2049".to_string(), Some(2017))));
    }

    #[test]
    fn extracts_nfo_tags_and_actors() {
        let nfo = "<movie><title>Arrival</title><year>2016</year>\
                   <director>Denis Villeneuve</director>\
                   <actor><name>Amy Adams</name></actor>\
                   <actor><name>Jeremy Renner</name></actor></movie>";
        assert_eq!(extract_tag(nfo, "title"), Some("Arrival".to_string()));
        assert_eq!(extract_tag(nfo, "year"), Some("2016".to_string()));
        assert_eq!(
            extract_nfo_actors(nfo),
            vec!["Amy Adams".to_string(), "Jeremy Renner".to_string()]
        );
    }
}
