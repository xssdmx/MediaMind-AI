//! Free-form query parsing for hybrid search.
//!
//! A query is turned into three things the engine can combine:
//!
//! - `semantic_text`: the leftover description for the vision/CLIP encoder
//! - `keywords`: tokens for filename / path / tag / subtitle matching
//! - `filters`: structured constraints (date range, media type, folder, subtitles)
//!
//! Two syntaxes are understood so both careful and casual users are served:
//!
//! - natural language: `去年 海边的照片`, `上周的视频`, `3天前 猫咪`, `2024年3月`
//! - prefixes: `type:video`, `after:2024-01-01`, `before:2024-06`, `in:旅行`,
//!   `has:subtitle`
//!
//! Parsing is pure; `parse_query_at` takes an explicit "now" so relative dates
//! are deterministic in tests.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate};

/// A structured constraint extracted from the query text.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterToken {
    /// A bare four-digit year ("2024", "2024年").
    Year(i64),
    /// Month of year, any year ("3月").
    Month(i64),
    /// Inclusive timestamp range ("上周", "2024-03", "3天前").
    Between(i64, i64),
    /// Media type: "photo" or "video".
    MediaType(String),
    /// Folder/path fragment ("in:旅行").
    Dir(String),
    /// Only assets that actually have subtitles.
    HasTranscript,
    /// Inclusive upper bound ("before:2024-06-01").
    Before(i64),
    /// Inclusive lower bound ("after:2024-01-01").
    After(i64),
}

impl FilterToken {
    /// Machine-readable category, used by the UI to pick an icon / label.
    pub fn kind(&self) -> &'static str {
        match self {
            FilterToken::MediaType(_) => "type",
            FilterToken::Dir(_) => "folder",
            FilterToken::HasTranscript => "subtitle",
            _ => "date",
        }
    }

    /// Human-readable value. Media types stay machine-readable ("photo") so
    /// the UI can translate them; dates use ISO-ish forms.
    pub fn label(&self) -> String {
        match self {
            FilterToken::Year(year) => year.to_string(),
            FilterToken::Month(month) => format!("{month}月"),
            FilterToken::Between(start, end) => format_range(*start, *end),
            FilterToken::MediaType(media_type) => media_type.clone(),
            FilterToken::Dir(dir) => dir.clone(),
            FilterToken::HasTranscript => String::new(),
            FilterToken::Before(ts) => format!("≤ {}", format_date(*ts)),
            FilterToken::After(ts) => format!("≥ {}", format_date(*ts)),
        }
    }
}

/// A filter as presented to the user: what it means and the exact snippet that
/// produced it, so removing the chip can remove the snippet from the query.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AppliedFilter {
    pub kind: String,
    pub label: String,
    pub token: String,
}

impl AppliedFilter {
    fn new(filter: &FilterToken, token: String) -> Self {
        Self {
            kind: filter.kind().to_string(),
            label: filter.label(),
            token,
        }
    }
}

/// Parsed search components
#[derive(Debug, Clone)]
pub struct ParsedQuery {
    pub semantic_text: String,
    pub keywords: Vec<String>,
    pub filters: Vec<FilterToken>,
    /// Filters in display order, each tied to the raw snippet it came from.
    pub applied: Vec<AppliedFilter>,
}

/// Parse a query using the current local time for relative dates.
pub fn parse_query(text: &str) -> ParsedQuery {
    parse_query_at(text, Local::now())
}

/// Parse a query relative to an explicit "now" (tests pass a fixed instant).
pub fn parse_query_at(text: &str, now: DateTime<Local>) -> ParsedQuery {
    let mut filters: Vec<FilterToken> = Vec::new();
    let mut applied: Vec<AppliedFilter> = Vec::new();

    let mut working = normalize_query_text(text);
    let phrases = extract_quoted_phrases(&mut working);
    let working = extract_prefixes(&working, now, &mut filters, &mut applied);
    let working = extract_dates(&working, now, &mut filters, &mut applied);
    let working = strip_type_synonyms(&working, &mut filters, &mut applied);

    let mut keywords = phrases;
    let mut semantic_words: Vec<String> = Vec::new();

    for word in tokenize_query(&working) {
        let lower = word.to_lowercase();

        // Particles left behind by date/type removal ("2024 年的视频" leaves
        // "的"), plus connective filler that carries no visual meaning.
        if matches!(word.as_str(), "的" | "了" | "年" | "月" | "日" | "在")
            || matches!(
                lower.as_str(),
                "the"
                    | "a"
                    | "an"
                    | "of"
                    | "from"
                    | "my"
                    | "our"
                    | "with"
                    | "and"
                    | "or"
                    | "to"
                    | "at"
                    | "on"
            )
        {
            continue;
        }

        if matches!(
            lower.as_str(),
            "video" | "videos" | "movie" | "movies" | "clip" | "clips"
        ) {
            push_filter(
                &mut filters,
                &mut applied,
                FilterToken::MediaType("video".to_string()),
                word.clone(),
            );
            continue;
        }
        if matches!(
            lower.as_str(),
            "photo" | "photos" | "picture" | "pictures" | "image" | "images"
        ) {
            push_filter(
                &mut filters,
                &mut applied,
                FilterToken::MediaType("photo".to_string()),
                word.clone(),
            );
            continue;
        }

        // A year suffix that survived the date pass ("1999年" typed inside a
        // longer token) still behaves like a date.
        if let Some(year) = year_with_suffix(&word) {
            push_filter(
                &mut filters,
                &mut applied,
                FilterToken::Year(year),
                word.clone(),
            );
            continue;
        }

        semantic_words.push(word.clone());
        // FTS/LIKE only takes 2+ character tokens (a single character matches
        // almost everything). Keep single characters for the semantic encoder,
        // where "脸" still maps to a useful embedding.
        if word.chars().count() >= 2 {
            keywords.push(word);
        }
    }

    ParsedQuery {
        semantic_text: semantic_words.join(" "),
        keywords,
        filters,
        applied,
    }
}

// ---------------------------------------------------------------------------
// Prefix syntax
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum PrefixKind {
    MediaType,
    After,
    Before,
    Dir,
    HasSubtitle,
    SubtitleText,
}

/// Longest prefixes first so `has:` does not shadow a longer alias.
const PREFIXES: &[(&str, PrefixKind)] = &[
    ("folder:", PrefixKind::Dir),
    ("folder：", PrefixKind::Dir),
    ("文件夹:", PrefixKind::Dir),
    ("文件夹：", PrefixKind::Dir),
    ("目录:", PrefixKind::Dir),
    ("目录：", PrefixKind::Dir),
    ("after:", PrefixKind::After),
    ("after：", PrefixKind::After),
    ("since:", PrefixKind::After),
    ("before:", PrefixKind::Before),
    ("before：", PrefixKind::Before),
    ("until:", PrefixKind::Before),
    ("has:", PrefixKind::HasSubtitle),
    ("has：", PrefixKind::HasSubtitle),
    ("字幕:", PrefixKind::SubtitleText),
    ("字幕：", PrefixKind::SubtitleText),
    ("type:", PrefixKind::MediaType),
    ("type：", PrefixKind::MediaType),
    ("dir:", PrefixKind::Dir),
    ("path:", PrefixKind::Dir),
    ("in:", PrefixKind::Dir),
];

fn split_prefix(chunk: &str) -> Option<(PrefixKind, &str)> {
    let lower = chunk.to_lowercase();
    for (prefix, kind) in PREFIXES {
        if lower.starts_with(prefix) {
            if let Some(value) = chunk.get(prefix.len()..) {
                return Some((*kind, value.trim()));
            }
        }
    }
    None
}

/// Rewrite `type:photo`, `after:2024-01-01`, `in:旅行` … into filters and drop
/// them from the text. Values without whitespace are part of the same chunk,
/// so this runs before generic tokenization (which splits on `:`).
fn extract_prefixes(
    text: &str,
    now: DateTime<Local>,
    filters: &mut Vec<FilterToken>,
    applied: &mut Vec<AppliedFilter>,
) -> String {
    let mut remainder = String::new();

    for chunk in text.split_whitespace() {
        let Some((kind, value)) = split_prefix(chunk) else {
            remainder.push_str(chunk);
            remainder.push(' ');
            continue;
        };

        let parsed = match kind {
            PrefixKind::MediaType => media_type_filter(value)
                .map(|mt| (FilterToken::MediaType(mt.to_string()), chunk.to_string())),
            // `after:2024-03` starts on the 1st while `before:2024-03` includes
            // the whole month, so they take opposite ends of the period.
            PrefixKind::After => parse_boundary(value, false, now)
                .map(|ts| (FilterToken::After(ts), chunk.to_string())),
            PrefixKind::Before => parse_boundary(value, true, now)
                .map(|ts| (FilterToken::Before(ts), chunk.to_string())),
            PrefixKind::Dir => {
                let dir = value.trim_matches(|c| c == '"' || c == '“' || c == '”');
                (!dir.is_empty()).then(|| (FilterToken::Dir(dir.to_string()), chunk.to_string()))
            }
            PrefixKind::HasSubtitle => {
                let flag = value.to_lowercase();
                let accepted = flag.is_empty()
                    || matches!(
                        flag.as_str(),
                        "subtitle" | "subtitles" | "caption" | "captions" | "字幕"
                    );
                accepted.then_some((FilterToken::HasTranscript, chunk.to_string()))
            }
            PrefixKind::SubtitleText => {
                if value.is_empty() {
                    Some((FilterToken::HasTranscript, chunk.to_string()))
                } else {
                    // "字幕:你好" searches subtitle text for 你好 without
                    // requiring every result to be a subtitled video.
                    remainder.push_str(value);
                    remainder.push(' ');
                    None
                }
            }
        };

        match parsed {
            Some((filter, token)) => push_filter(filters, applied, filter, token),
            // Unrecognised value: keep the chunk as ordinary text.
            None if kind != PrefixKind::SubtitleText => {
                remainder.push_str(chunk);
                remainder.push(' ');
            }
            None => {}
        }
    }

    remainder
}

fn media_type_filter(value: &str) -> Option<&'static str> {
    match value.trim().to_lowercase().as_str() {
        "photo" | "photos" | "picture" | "pictures" | "image" | "images" | "图片" | "照片"
        | "相片" => Some("photo"),
        "video" | "videos" | "movie" | "movies" | "clip" | "clips" | "视频" | "录像" | "影片" => {
            Some("video")
        }
        _ => None,
    }
}

/// Resolve `after:`/`before:` values. `upper` picks the end of the period so
/// `before:2024` includes all of 2024, while `after:2024` starts on Jan 1st.
fn parse_boundary(value: &str, upper: bool, now: DateTime<Local>) -> Option<i64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if let Some(range) = numeric_range(value) {
        return Some(if upper { range.1 } else { range.0 });
    }
    relative_date(value, now).and_then(|filter| match filter {
        FilterToken::Between(start, end) => Some(if upper { end } else { start }),
        _ => None,
    })
}

// ---------------------------------------------------------------------------
// Date expressions
// ---------------------------------------------------------------------------

/// Convert an ISO-ish value (`2024`, `2024-03`, `2024-03-05`) into a range.
fn numeric_range(value: &str) -> Option<(i64, i64)> {
    let parts: Vec<&str> = value
        .split(['-', '/', '.'])
        .filter(|part| !part.is_empty())
        .collect();
    let numbers: Option<Vec<i32>> = parts.iter().map(|part| part.parse::<i32>().ok()).collect();
    let numbers = numbers?;
    match numbers.as_slice() {
        [year] if (1970..=2100).contains(year) => Some(year_range(*year)),
        [year, month] if (1970..=2100).contains(year) && (1..=12).contains(month) => {
            Some(month_range(*year, *month as u32))
        }
        [year, month, day] if (1970..=2100).contains(year) && (1..=12).contains(month) => {
            let date = NaiveDate::from_ymd_opt(*year, *month as u32, *day as u32)?;
            Some(day_range(date))
        }
        _ => None,
    }
}

fn relative_date(phrase: &str, now: DateTime<Local>) -> Option<FilterToken> {
    let today = now.date_naive();
    let range = match phrase.to_lowercase().as_str() {
        "今天" | "今日" | "today" => day_range(today),
        "昨天" | "昨日" | "yesterday" => day_range(today - Duration::days(1)),
        "前天" => day_range(today - Duration::days(2)),
        "本周" | "这周" | "这一周" | "this week" => week_range(today, 0),
        "上周" | "上星期" | "上个星期" | "last week" => week_range(today, -1),
        "本月" | "这个月" | "this month" => month_range(today.year(), today.month()),
        "上个月" | "上月" | "last month" => {
            let (year, month) = shift_month(today.year(), today.month(), -1);
            month_range(year, month)
        }
        "今年" | "this year" => year_range(today.year()),
        "去年" | "last year" => year_range(today.year() - 1),
        "前年" => year_range(today.year() - 2),
        _ => return None,
    };
    Some(FilterToken::Between(range.0, range.1))
}

/// Relative phrases, longest first so "上个星期" wins over "上星期".
const RELATIVE_PHRASES: &[&str] = &[
    "上个星期",
    "上星期",
    "这一周",
    "上个月",
    "last week",
    "last month",
    "last year",
    "this week",
    "this month",
    "this year",
    "yesterday",
    "这个月",
    "昨天",
    "昨日",
    "前天",
    "今天",
    "今日",
    "本周",
    "这周",
    "上周",
    "本月",
    "上月",
    "今年",
    "去年",
    "前年",
    "today",
];

/// Replace date expressions with filters, returning the remaining text.
fn extract_dates(
    text: &str,
    now: DateTime<Local>,
    filters: &mut Vec<FilterToken>,
    applied: &mut Vec<AppliedFilter>,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut index = 0;

    while index < chars.len() {
        // Do not chop a date out of an identifier such as "IMG2024".
        let boundary_ok = index == 0 || !chars[index - 1].is_ascii_alphanumeric();

        if boundary_ok {
            if let Some((length, filter)) =
                match_relative(&chars[index..], now).or_else(|| match_numeric(&chars[index..], now))
            {
                let token: String = chars[index..index + length].iter().collect();
                push_filter(filters, applied, filter, token);
                out.push(' ');
                index += length;
                continue;
            }
        }

        out.push(chars[index]);
        index += 1;
    }

    out
}

fn match_relative(chars: &[char], now: DateTime<Local>) -> Option<(usize, FilterToken)> {
    for phrase in RELATIVE_PHRASES {
        if !starts_with_ci(chars, phrase) {
            continue;
        }
        let length = phrase.chars().count();
        if let Some(next) = chars.get(length) {
            if next.is_ascii_alphabetic() {
                continue;
            }
        }
        if let Some(filter) = relative_date(phrase, now) {
            return Some((length, filter));
        }
    }
    None
}

fn starts_with_ci(chars: &[char], phrase: &str) -> bool {
    let phrase_chars: Vec<char> = phrase.chars().collect();
    if chars.len() < phrase_chars.len() {
        return false;
    }
    chars[..phrase_chars.len()]
        .iter()
        .zip(phrase_chars.iter())
        .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

/// Match digits-based dates: `2024`, `2024年`, `2024-03`, `2024年3月5日`,
/// `3月`, `3天前`, `2个月前`, `1年前`.
fn match_numeric(chars: &[char], now: DateTime<Local>) -> Option<(usize, FilterToken)> {
    let (after_digits, digits) = read_digits(chars, 0, 4);
    if digits.is_empty() {
        return None;
    }
    let number: i64 = digits.parse().ok()?;
    let next = chars.get(after_digits).copied();

    // 2024-03 / 2024-03-05 / 2024/03
    if digits.len() == 4 && matches!(next, Some('-') | Some('/')) {
        let separator = next?;
        let (after_month, month_digits) = read_digits(chars, after_digits + 1, 2);
        let month: u32 = month_digits.parse().ok()?;
        if !(1..=12).contains(&month) {
            return None;
        }
        if chars.get(after_month) == Some(&separator) {
            let (after_day, day_digits) = read_digits(chars, after_month + 1, 2);
            if let Ok(day) = day_digits.parse::<u32>() {
                if let Some(date) = NaiveDate::from_ymd_opt(number as i32, month, day) {
                    let (start, end) = day_range(date);
                    return Some((after_day, FilterToken::Between(start, end)));
                }
            }
        }
        let (start, end) = month_range(number as i32, month);
        return Some((after_month, FilterToken::Between(start, end)));
    }

    // 2024年3月5日 / 2024年3月 / 2024年
    if digits.len() == 4 && next == Some('年') {
        let (after_month, month_digits) = read_digits(chars, after_digits + 1, 2);
        if !month_digits.is_empty() && chars.get(after_month) == Some(&'月') {
            let month: u32 = month_digits.parse().ok()?;
            if !(1..=12).contains(&month) {
                return None;
            }
            let (after_day, day_digits) = read_digits(chars, after_month + 1, 2);
            if day_digits.len() >= 1 && chars.get(after_day) == Some(&'日') {
                if let Ok(day) = day_digits.parse::<u32>() {
                    if let Some(date) = NaiveDate::from_ymd_opt(number as i32, month, day) {
                        let (start, end) = day_range(date);
                        return Some((after_day + 1, FilterToken::Between(start, end)));
                    }
                }
            }
            let (start, end) = month_range(number as i32, month);
            return Some((after_month + 1, FilterToken::Between(start, end)));
        }
        let (start, end) = year_range(number as i32);
        return Some((after_digits + 1, FilterToken::Between(start, end)));
    }

    // N天前
    if next == Some('天') && chars.get(after_digits + 1) == Some(&'前') {
        let date = now.date_naive() - Duration::days(number);
        let (start, end) = day_range(date);
        return Some((after_digits + 2, FilterToken::Between(start, end)));
    }

    // N个月前
    if next == Some('个')
        && chars.get(after_digits + 1) == Some(&'月')
        && chars.get(after_digits + 2) == Some(&'前')
    {
        let (year, month) = shift_month(now.year(), now.month(), -number);
        let (start, end) = month_range(year, month);
        return Some((after_digits + 3, FilterToken::Between(start, end)));
    }

    // N年前
    if next == Some('年') && chars.get(after_digits + 1) == Some(&'前') {
        let (start, end) = year_range(now.year() - number as i32);
        return Some((after_digits + 2, FilterToken::Between(start, end)));
    }

    // 3月 / 3月5日 (no year): a month filter; the day is not year-stable.
    if next == Some('月') && digits.len() <= 2 {
        let month = number as u32;
        if !(1..=12).contains(&month) {
            return None;
        }
        let (after_day, day_digits) = read_digits(chars, after_digits + 1, 2);
        let end = if day_digits.len() >= 1 && chars.get(after_day) == Some(&'日') {
            after_day + 1
        } else {
            after_digits + 1
        };
        return Some((end, FilterToken::Month(month as i64)));
    }

    // Bare year. Guarded by the caller's boundary checks so "IMG2024" and
    // "2024px" stay keywords.
    if digits.len() == 4 && (1970..=2100).contains(&number) {
        return Some((after_digits, FilterToken::Year(number)));
    }

    None
}

fn read_digits(chars: &[char], start: usize, max: usize) -> (usize, String) {
    let mut index = start;
    while index < chars.len() && index - start < max && chars[index].is_ascii_digit() {
        index += 1;
    }
    (index, chars[start..index].iter().collect())
}

// ---------------------------------------------------------------------------
// Type synonyms ("海边的照片")
// ---------------------------------------------------------------------------

const TYPE_WORDS: &[(&str, &str)] = &[
    ("pictures", "photo"),
    ("picture", "photo"),
    ("photos", "photo"),
    ("photo", "photo"),
    ("images", "photo"),
    ("image", "photo"),
    ("照片", "photo"),
    ("图片", "photo"),
    ("相片", "photo"),
    ("图像", "photo"),
    ("videos", "video"),
    ("video", "video"),
    ("movies", "video"),
    ("movie", "video"),
    ("clips", "video"),
    ("clip", "video"),
    ("视频", "video"),
    ("录像", "video"),
    ("影片", "video"),
    ("短片", "video"),
];

/// Strip trailing type words so "去年 海边的照片" ranks like "海边" plus a
/// photo filter instead of looking for a filename containing "照片".
fn strip_type_synonyms(
    text: &str,
    filters: &mut Vec<FilterToken>,
    applied: &mut Vec<AppliedFilter>,
) -> String {
    let mut working = text.trim().to_string();

    loop {
        let lower = working.to_lowercase();
        let mut stripped = false;

        for (word, media_type) in TYPE_WORDS {
            if !lower.ends_with(word) {
                continue;
            }
            // Do not cut inside an identifier such as "myphoto".
            let cut = match working.len().checked_sub(word.len()) {
                Some(cut) => cut,
                None => continue,
            };
            let rest = match working.get(..cut) {
                Some(rest) => rest,
                None => continue,
            };
            if rest
                .chars()
                .last()
                .map(|c| c.is_ascii_alphanumeric())
                .unwrap_or(false)
            {
                continue;
            }

            push_filter(
                filters,
                applied,
                FilterToken::MediaType(media_type.to_string()),
                working[cut..].to_string(),
            );

            let mut tail = rest.trim_end().to_string();
            // "海边的照片" leaves a dangling possessive.
            while tail.ends_with('的') {
                tail.pop();
                tail = tail.trim_end().to_string();
            }
            working = tail;
            stripped = true;
            break;
        }

        if !stripped {
            break;
        }
    }

    working
}

// ---------------------------------------------------------------------------
// Text normalization and tokenizing
// ---------------------------------------------------------------------------

fn push_filter(
    filters: &mut Vec<FilterToken>,
    applied: &mut Vec<AppliedFilter>,
    filter: FilterToken,
    token: String,
) {
    // Duplicate chips (e.g. "photo 照片") would be confusing and redundant.
    let contender = AppliedFilter::new(&filter, token);
    if applied
        .iter()
        .any(|existing| existing.kind == contender.kind && existing.label == contender.label)
    {
        return;
    }
    applied.push(contender);
    filters.push(filter);
}

/// Extract `"quoted phrases"` as single keywords and remove them from the text.
fn extract_quoted_phrases(text: &mut String) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut phrases = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let closer = match chars[index] {
            '"' => Some('"'),
            '“' => Some('”'),
            _ => None,
        };
        if let Some(closer) = closer {
            if let Some(offset) = chars[index + 1..].iter().position(|c| *c == closer) {
                let phrase: String = chars[index + 1..index + 1 + offset].iter().collect();
                let phrase = phrase.trim();
                if !phrase.is_empty() {
                    phrases.push(phrase.to_string());
                    out.push(' ');
                }
                index += offset + 2;
                continue;
            }
        }
        out.push(chars[index]);
        index += 1;
    }

    *text = out;
    phrases
}

/// Characters that separate query tokens: whitespace plus the punctuation
/// people actually type around Chinese and English keywords.
fn is_query_separator(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            ',' | '.'
                | ';'
                | ':'
                | '!'
                | '?'
                | '"'
                | '\''
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '<'
                | '>'
                | '/'
                | '\\'
                | '|'
                | '+'
                | '='
                | '*'
                | '&'
                | '^'
                | '%'
                | '$'
                | '#'
                | '@'
                | '~'
                | '`'
                | '-'
                | '_'
                | '。'
                | '、'
                | '；'
                | '：'
                | '！'
                | '？'
                | '…'
                | '—'
                | '～'
                | '·'
                | '「'
                | '」'
                | '『'
                | '』'
                | '（'
                | '）'
                | '【'
                | '】'
                | '《'
                | '》'
                | '〈'
                | '〉'
                | '〔'
                | '〕'
                | '“'
                | '”'
                | '‘'
                | '’'
        )
}

/// Normalize a raw query before tokenizing:
///
/// - full-width ASCII (U+FF01..=U+FF5E) becomes half-width, so `２０２３` is a year
/// - the ideographic space (U+3000) becomes a normal space
/// - whitespace runs collapse to a single space
///
/// Only ASCII-compatible forms are folded; Chinese characters are untouched.
fn normalize_query_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_was_space = false;

    for ch in text.chars() {
        let ch = match ch {
            '\u{3000}' => ' ',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(ch as u32 - 0xfee0).unwrap_or(ch),
            other => other,
        };

        if ch.is_whitespace() {
            if !last_was_space && !out.is_empty() {
                out.push(' ');
            }
            last_was_space = true;
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }

    out.trim().to_string()
}

/// Split a normalized query into tokens, dropping punctuation-only fragments.
fn tokenize_query(text: &str) -> Vec<String> {
    normalize_query_text(text)
        .split(is_query_separator)
        .filter(|token| !token.is_empty())
        .map(|token| token.to_string())
        .collect()
}

/// `2023年` / `２０２３年` -> `Some(2023)`, used for date filters.
fn year_with_suffix(word: &str) -> Option<i64> {
    let prefix = word.strip_suffix('年')?;
    let year = prefix.parse::<i64>().ok()?;
    (1970..=2100).contains(&year).then_some(year)
}

// ---------------------------------------------------------------------------
// Timestamp ranges
// ---------------------------------------------------------------------------

fn utc_timestamp(date: NaiveDate) -> i64 {
    date.and_hms_opt(0, 0, 0)
        .map(|time| time.and_utc().timestamp())
        .unwrap_or(0)
}

fn day_range(date: NaiveDate) -> (i64, i64) {
    let start = utc_timestamp(date);
    (start, start + 86_399)
}

pub(crate) fn month_range(year: i32, month: u32) -> (i64, i64) {
    let start = NaiveDate::from_ymd_opt(year, month, 1)
        .or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1))
        .unwrap();
    let (next_year, next_month) = if month >= 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next = NaiveDate::from_ymd_opt(next_year, next_month, 1).unwrap_or(start);
    (utc_timestamp(start), utc_timestamp(next) - 1)
}

pub(crate) fn year_range(year: i32) -> (i64, i64) {
    let start = NaiveDate::from_ymd_opt(year, 1, 1)
        .or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1))
        .unwrap();
    let next = NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap_or(start);
    (utc_timestamp(start), utc_timestamp(next) - 1)
}

fn week_range(today: NaiveDate, offset_weeks: i64) -> (i64, i64) {
    let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64)
        + Duration::weeks(offset_weeks);
    (
        utc_timestamp(monday),
        utc_timestamp(monday + Duration::days(6)) + 86_399,
    )
}

fn shift_month(year: i32, month: u32, delta: i64) -> (i32, u32) {
    let total = year as i64 * 12 + month as i64 - 1 + delta;
    let shifted_year = total.div_euclid(12) as i32;
    let shifted_month = total.rem_euclid(12) as u32 + 1;
    (shifted_year, shifted_month)
}

fn format_date(ts: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp(ts, 0)
        .map(|value| value.date_naive().format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn format_range(start: i64, end: i64) -> String {
    match (
        chrono::DateTime::<chrono::Utc>::from_timestamp(start, 0).map(|value| value.date_naive()),
        chrono::DateTime::<chrono::Utc>::from_timestamp(end, 0).map(|value| value.date_naive()),
    ) {
        (Some(start), Some(end)) if start == end => start.format("%Y-%m-%d").to_string(),
        (Some(start), Some(end)) if start.year() == end.year() && start.month() == end.month() => {
            start.format("%Y-%m").to_string()
        }
        (Some(start), Some(end)) if start.year() == end.year() => start.year().to_string(),
        (Some(start), Some(end)) => {
            format!("{} ~ {}", start.format("%Y-%m-%d"), end.format("%Y-%m-%d"))
        }
        _ => String::new(),
    }
}

/// Demote `Year` filters back to keywords.
///
/// `2026` alone is ambiguous: it may mean "files from 2026" or "files named
/// 2026". The filter is applied first because it is cheaper, but when it
/// matches nothing the same token is retried as a plain keyword.
pub fn relax_year_filters(parsed: &ParsedQuery) -> Option<ParsedQuery> {
    let years: Vec<i64> = parsed
        .filters
        .iter()
        .filter_map(|f| match f {
            FilterToken::Year(y) => Some(*y),
            _ => None,
        })
        .collect();

    if years.is_empty() {
        return None;
    }

    let mut relaxed = parsed.clone();
    relaxed
        .filters
        .retain(|f| !matches!(f, FilterToken::Year(_)));
    for year in years {
        // Drop the chip that represented the demoted filter.
        let raw = year.to_string();
        let suffixed = format!("{year}年");
        relaxed
            .applied
            .retain(|a| a.token != raw && a.token != suffixed);

        let token = year.to_string();
        relaxed.keywords.push(token.clone());
        relaxed.semantic_text = format!("{} {}", relaxed.semantic_text, token)
            .trim()
            .to_string();
    }
    Some(relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn fixed_now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 3, 15, 10, 30, 0).unwrap()
    }

    fn parse(text: &str) -> ParsedQuery {
        parse_query_at(text, fixed_now())
    }

    fn dates(parsed: &ParsedQuery) -> Vec<String> {
        parsed
            .filters
            .iter()
            .filter(|f| f.kind() == "date")
            .map(|f| f.label())
            .collect()
    }

    #[test]
    fn relative_dates_resolve_to_ranges() {
        assert_eq!(dates(&parse("今天的照片")), vec!["2026-03-15"]);
        assert_eq!(dates(&parse("昨天 海边")), vec!["2026-03-14"]);
        assert_eq!(dates(&parse("去年 海边")), vec!["2025"]);
        assert_eq!(dates(&parse("上个月 会议")), vec!["2026-02"]);
        assert_eq!(dates(&parse("今年")), vec!["2026"]);
    }

    #[test]
    fn numeric_dates_are_recognised() {
        assert_eq!(dates(&parse("2024年3月 旅行")), vec!["2024-03"]);
        assert_eq!(dates(&parse("2024-03-05")), vec!["2024-03-05"]);
        assert_eq!(dates(&parse("2024")), vec!["2024"]);
        assert_eq!(dates(&parse("3天前 猫咪")), vec!["2026-03-12"]);
    }

    #[test]
    fn identifiers_are_not_treated_as_dates() {
        // A four-digit run inside an identifier must stay a keyword.
        let parsed = parse("IMG2024");
        assert!(dates(&parsed).is_empty());
        assert_eq!(parsed.keywords, vec!["IMG2024"]);
    }

    #[test]
    fn prefixes_extract_filters_and_leave_keywords() {
        let parsed = parse("type:video 猫咪");
        assert!(parsed
            .filters
            .iter()
            .any(|f| matches!(f, FilterToken::MediaType(t) if t == "video")));
        assert_eq!(parsed.keywords, vec!["猫咪"]);

        let parsed = parse("in:旅行 日落");
        assert!(parsed
            .filters
            .iter()
            .any(|f| matches!(f, FilterToken::Dir(d) if d == "旅行")));
        assert_eq!(parsed.keywords, vec!["日落"]);

        let parsed = parse("after:2024-01-01 海边");
        let after = parsed.filters.iter().find_map(|f| match f {
            FilterToken::After(ts) => Some(*ts),
            _ => None,
        });
        assert_eq!(
            after,
            Some(day_range(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()).0)
        );

        let parsed = parse("has:subtitle 电影");
        assert!(parsed.filters.contains(&FilterToken::HasTranscript));
    }

    #[test]
    fn natural_language_type_words_become_filters() {
        let parsed = parse("去年 海边的照片");
        assert_eq!(parsed.keywords, vec!["海边"]);
        assert_eq!(parsed.semantic_text, "海边");
        assert!(parsed
            .filters
            .iter()
            .any(|f| matches!(f, FilterToken::MediaType(t) if t == "photo")));
        assert_eq!(dates(&parsed), vec!["2025"]);
    }

    #[test]
    fn quoted_phrases_stay_together() {
        let parsed = parse("\"green dress\" 海边");
        assert_eq!(parsed.keywords, vec!["green dress", "海边"]);
    }

    #[test]
    fn applied_filters_keep_their_raw_token() {
        let parsed = parse("去年 海边的照片");
        let token = parsed
            .applied
            .iter()
            .find(|a| a.kind == "date")
            .map(|a| a.token.clone());
        assert_eq!(token.as_deref(), Some("去年"));
    }

    #[test]
    fn duplicate_type_filters_collapse() {
        let parsed = parse("photo 照片");
        let count = parsed
            .filters
            .iter()
            .filter(|f| matches!(f, FilterToken::MediaType(t) if t == "photo"))
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn year_filters_relax_into_keywords() {
        let parsed = parse("2026");
        let relaxed = relax_year_filters(&parsed).expect("year filter should relax");
        assert!(relaxed.filters.is_empty());
        assert_eq!(relaxed.keywords, vec!["2026"]);
        assert!(relaxed.applied.is_empty());
    }

    #[test]
    fn relative_year_is_not_relaxed() {
        // "去年" resolved to a concrete range; relaxing it as a keyword would
        // turn a date query into a filename search for "去年".
        let parsed = parse("去年");
        assert!(relax_year_filters(&parsed).is_none());
    }
}
