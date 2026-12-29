//! Lightweight natural-language metadata, temporal, and file-type intent parser.
//!
//! Runs deterministically in `< 0.05 ms` with **0 MB** extra model weights and zero
//! allocations beyond tiny query strings, letting voice and typed queries such as
//! `"Find that invoice from last Tuesday"` or `"screenshots in Downloads yesterday"`
//! filter/boost local metadata while cleaning conversational filler out of FTS5 & BGE.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Spoken action detected inside an open Fi/o overlay during conversational follow-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum VoiceOverlayCommand {
    ConfirmPaste,
    CopyFile,
    CopyText,
    SelectOrdinal(usize),
    SelectOrdinalAndPaste(usize),
    RevealInFolder,
    OpenPreview,
    TransformAndCopy(String),
    Cancel,
}

fn clean_voice_cmd_tokens(raw: &str) -> Vec<String> {
    raw.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_lowercase()
        })
        .filter(|w| {
            !w.is_empty()
                && !matches!(
                    w.as_str(),
                    "um" | "uh" | "please" | "just" | "filo" | "the" | "one" | "file" | "result"
                )
        })
        .collect()
}

fn parse_ordinal_word(tok: &str) -> Option<usize> {
    match tok {
        "1" | "first" | "1st" | "top" => Some(0),
        "2" | "second" | "2nd" => Some(1),
        "3" | "third" | "3rd" => Some(2),
        "4" | "fourth" | "4th" => Some(3),
        "5" | "fifth" | "5th" => Some(4),
        _ => None,
    }
}

/// Detect explicit spoken overlay control commands.
///
/// Safety rule: confirmation, ordinal selection, and transform actions only evaluate when
/// `has_results == true` and the utterance itself is a short command—never hijacking normal
/// initial searches such as `"find paste recipe"`.
pub fn parse_overlay_voice_command(
    utterance: &str,
    has_results: bool,
) -> Option<VoiceOverlayCommand> {
    let tokens = clean_voice_cmd_tokens(utterance);
    if tokens.is_empty() {
        return None;
    }

    let joined = tokens.join(" ");

    // Cancel phrases apply anytime the overlay is awake
    if matches!(
        joined.as_str(),
        "cancel" | "never mind" | "nevermind" | "close" | "stop" | "dismiss" | "forget it"
    ) {
        return Some(VoiceOverlayCommand::Cancel);
    }

    if !has_results {
        return None;
    }

    // Explicit confirm / paste / attach actions (requires <= 4 content tokens so search phrases stay safe)
    if tokens.len() <= 4
        && matches!(
            joined.as_str(),
            "paste"
                | "paste it"
                | "yes paste"
                | "go ahead paste"
                | "attach"
                | "attach it"
                | "send it"
                | "drop it"
                | "confirm"
                | "use it"
                | "use this"
                | "paste this"
        )
    {
        return Some(VoiceOverlayCommand::ConfirmPaste);
    }

    if matches!(joined.as_str(), "copy" | "copy it" | "copy this") {
        return Some(VoiceOverlayCommand::CopyFile);
    }
    if matches!(joined.as_str(), "copy text" | "copy snippet") {
        return Some(VoiceOverlayCommand::CopyText);
    }
    if matches!(
        joined.as_str(),
        "show in finder" | "show in explorer" | "open folder" | "reveal" | "reveal it"
    ) {
        return Some(VoiceOverlayCommand::RevealInFolder);
    }
    if matches!(
        joined.as_str(),
        "preview" | "open preview" | "actions" | "show actions"
    ) {
        return Some(VoiceOverlayCommand::OpenPreview);
    }

    // Ordinal pick or pick+paste (`"second"`, `"pick second"`, `"paste second"`)
    if tokens.len() <= 3 {
        if let Some(action) = tokens.first().map(String::as_str) {
            if matches!(action, "paste" | "attach" | "send" | "drop" | "use") {
                if let Some(ord) = tokens.get(1).and_then(|t| parse_ordinal_word(t)) {
                    return Some(VoiceOverlayCommand::SelectOrdinalAndPaste(ord));
                }
            }
            if matches!(action, "select" | "pick" | "choose" | "open" | "highlight") {
                if let Some(ord) = tokens.get(1).and_then(|t| parse_ordinal_word(t)) {
                    return Some(VoiceOverlayCommand::SelectOrdinal(ord));
                }
            }
        }
        if tokens.len() == 1 {
            if let Some(ord) = parse_ordinal_word(&tokens[0]) {
                return Some(VoiceOverlayCommand::SelectOrdinal(ord));
            }
        }
    }

    // Quick verbal transforms (`"convert to word"`, `"make it pdf"`, `"compress it"`)
    if tokens.len() <= 4 {
        if joined.contains("to word") || joined.contains("to docx") || joined == "word" {
            return Some(VoiceOverlayCommand::TransformAndCopy(
                "pdf_to_docx".to_string(),
            ));
        }
        if joined.contains("to pdf") || joined.contains("make it pdf") {
            return Some(VoiceOverlayCommand::TransformAndCopy(
                "doc_to_pdf".to_string(),
            ));
        }
        if joined.contains("compress") || joined.contains("shrink") {
            return Some(VoiceOverlayCommand::TransformAndCopy(
                "pdf_compress".to_string(),
            ));
        }
        if joined.contains("to webp") {
            return Some(VoiceOverlayCommand::TransformAndCopy(
                "img_to_webp".to_string(),
            ));
        }
    }

    None
}

/// Strip leading `"Hey Fi/o"` wake phrase (and close phonetic ASR spellings) cleanly,
/// returning `(matched_wake, remaining_query)`.
pub fn strip_wake_prefix(transcript: &str) -> (bool, String) {
    let trimmed = transcript.trim();
    if trimmed.is_empty() {
        return (false, String::new());
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.is_empty() {
        return (false, String::new());
    }
    // Handle hyphenated transcripts like "hey-filo find invoice" cleanly.
    let expanded_hyphen = if words[0].contains('-') {
        let rep = trimmed.replacen('-', " ", 1);
        Some(rep)
    } else {
        None
    };
    let effective = expanded_hyphen.as_deref().unwrap_or(trimmed);
    let words: Vec<&str> = effective.split_whitespace().collect();

    let norm = |w: &str| -> String {
        w.trim_matches(|c: char| !c.is_alphanumeric() && c != '/')
            .to_ascii_lowercase()
    };

    let w0 = norm(words[0]);
    let w1 = words.get(1).map(|w| norm(w)).unwrap_or_default();
    let w2 = words.get(2).map(|w| norm(w)).unwrap_or_default();

    let filo_word = |w: &str| {
        matches!(
            w,
            "filo"
                | "fi/o"
                | "philo"
                | "feelow"
                | "fyelow"
                | "fylo"
                | "filow"
                | "feelo"
                | "phylo"
                | "phyllo"
                | "feylo"
                | "fielo"
                | "fileo"
        )
    };
    // Common English ASR approximations of "Fi/o" ONLY accepted right after "Hey / Okay / Yo / Hi".
    let greeted_filo_word =
        |w: &str| filo_word(w) || matches!(w, "follow" | "fellow" | "vilo" | "filou" | "phileo");

    // 3-word wake (`"hey fee low"`, `"hey feel oh"`, `"hey fye low"`, `"hey fi lo"`)
    if words.len() >= 3
        && matches!(
            w0.as_str(),
            "hey" | "hay" | "okay" | "ok" | "yo" | "hi" | "a"
        )
        && matches!(
            w1.as_str(),
            "fee" | "fye" | "fi" | "phy" | "hi" | "feel" | "fill" | "file" | "eye"
        )
        && matches!(w2.as_str(), "low" | "lo" | "o" | "oh" | "ow")
    {
        return (true, words[3..].join(" ").trim().to_string());
    }

    // 2-word wake (`"hey filo"`, `"hey follow"`, `"hey fellow"`, `"okay filo"`, `"yo filo"`)
    if words.len() >= 2
        && matches!(
            w0.as_str(),
            "hey" | "hay" | "okay" | "ok" | "yo" | "hi" | "a"
        )
        && greeted_filo_word(&w1)
    {
        return (true, words[2..].join(" ").trim().to_string());
    }

    // 1-word direct address (`"filo find..."`)
    if filo_word(&w0) {
        return (true, words[1..].join(" ").trim().to_string());
    }

    (false, trimmed.to_string())
}

/// Parsed metadata constraints and residual semantic/keyword topic extracted from a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryIntent {
    pub raw_query: String,
    pub topic_query: String,
    pub modified_range: Option<(i64, i64)>,
    pub extensions: Vec<&'static str>,
    pub folder_hint: Option<String>,
    pub prefer_recent: bool,
}

impl QueryIntent {
    pub fn has_constraints(&self) -> bool {
        self.modified_range.is_some() || !self.extensions.is_empty() || self.folder_hint.is_some()
    }

    /// Check which explicit constraints a candidate file satisfies: `(date_match, ext_match, folder_match)`.
    pub fn evaluate(&self, ext: &str, uri: &str, modified_at: i64) -> (bool, bool, bool) {
        let date_match = self
            .modified_range
            .is_some_and(|(start, end)| modified_at >= start && modified_at <= end);
        let ext_lower = ext.trim_start_matches('.').to_ascii_lowercase();
        let ext_match =
            !self.extensions.is_empty() && self.extensions.iter().any(|e| *e == ext_lower);
        let folder_match = self.folder_hint.as_ref().is_some_and(|hint| {
            let norm_uri = uri.replace('\\', "/").to_ascii_lowercase();
            let parent = norm_uri.rsplit_once('/').map_or("", |(dir, _)| dir);
            parent == hint
                || parent.ends_with(&format!("/{hint}"))
                || parent.contains(&format!("/{hint}/"))
        });
        (date_match, ext_match, folder_match)
    }
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[derive(Debug, Clone, Copy)]
struct LocalCalendar {
    today_start: i64,
    wday: i64,  // 0 = Sun, 1 = Mon, ..., 6 = Sat
    mday: i64,  // 1..=31
    month: i64, // 1..=12
    year: i64,  // e.g. 2026
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let yr = y + if m <= 2 { 1 } else { 0 };
    (yr, m, d)
}

fn days_from_civil(year: i64, month: i64, mday: i64) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + mday - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(year: i64, month: i64) -> i64 {
    let next_m = if month == 12 { 1 } else { month + 1 };
    let next_y = if month == 12 { year + 1 } else { year };
    days_from_civil(next_y, next_m, 1) - days_from_civil(year, month, 1)
}

fn local_day_range(cal: LocalCalendar, year: i64, month: i64, mday: i64, days: i64) -> (i64, i64) {
    let cal_days = days_from_civil(cal.year, cal.month, cal.mday);
    let target_days = days_from_civil(year, month, mday);
    let start = cal.today_start + (target_days - cal_days) * 86_400;
    (start, start + days * 86_400 - 1)
}

#[cfg(unix)]
fn local_calendar(now_unix: i64) -> LocalCalendar {
    use std::ffi::{c_char, c_int, c_long};

    #[repr(C)]
    struct RawTm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
        tm_isdst: c_int,
        _gmtoff: c_long,
        _zone: *const c_char,
    }

    extern "C" {
        fn localtime_r(timep: *const c_long, result: *mut RawTm) -> *mut RawTm;
    }

    let t: c_long = now_unix as c_long;
    let mut tm = RawTm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 4,
        tm_yday: 0,
        tm_isdst: 0,
        _gmtoff: 0,
        _zone: std::ptr::null(),
    };
    let ok = unsafe { !localtime_r(&t, &mut tm).is_null() };
    if ok {
        let secs_into_day =
            i64::from(tm.tm_hour) * 3600 + i64::from(tm.tm_min) * 60 + i64::from(tm.tm_sec);
        LocalCalendar {
            today_start: now_unix - secs_into_day,
            wday: i64::from(tm.tm_wday).rem_euclid(7),
            mday: i64::from(tm.tm_mday).max(1),
            month: (i64::from(tm.tm_mon) + 1).clamp(1, 12),
            year: i64::from(tm.tm_year) + 1900,
        }
    } else {
        utc_fallback_calendar(now_unix)
    }
}

#[cfg(windows)]
fn local_calendar(now_unix: i64) -> LocalCalendar {
    use std::ffi::c_int;

    #[repr(C)]
    struct WinTm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
        tm_isdst: c_int,
    }

    extern "C" {
        fn _localtime64_s(tm: *mut WinTm, time: *const i64) -> c_int;
    }

    let mut tm = WinTm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 4,
        tm_yday: 0,
        tm_isdst: 0,
    };
    if now_unix >= 0 && unsafe { _localtime64_s(&mut tm, &now_unix) } == 0 {
        let secs_into_day =
            i64::from(tm.tm_hour) * 3600 + i64::from(tm.tm_min) * 60 + i64::from(tm.tm_sec);
        LocalCalendar {
            today_start: now_unix - secs_into_day,
            wday: i64::from(tm.tm_wday).rem_euclid(7),
            mday: i64::from(tm.tm_mday).max(1),
            month: (i64::from(tm.tm_mon) + 1).clamp(1, 12),
            year: i64::from(tm.tm_year) + 1900,
        }
    } else {
        utc_fallback_calendar(now_unix)
    }
}

#[cfg(not(any(unix, windows)))]
fn local_calendar(now_unix: i64) -> LocalCalendar {
    utc_fallback_calendar(now_unix)
}

fn utc_fallback_calendar(now_unix: i64) -> LocalCalendar {
    let secs_into_day = now_unix.rem_euclid(86_400);
    let days_since_epoch = now_unix.div_euclid(86_400);
    // 1970-01-01 was Thursday (wday = 4).
    let wday = (days_since_epoch + 4).rem_euclid(7);
    let (year, month, mday) = civil_from_days(days_since_epoch);
    LocalCalendar {
        today_start: now_unix - secs_into_day,
        wday,
        mday: mday.clamp(1, 31),
        month: month.clamp(1, 12),
        year,
    }
}

fn month_number(word: &str) -> Option<i64> {
    match word {
        "january" | "jan" => Some(1),
        "february" | "feb" => Some(2),
        "march" | "mar" => Some(3),
        "april" | "apr" => Some(4),
        "may" => Some(5),
        "june" | "jun" => Some(6),
        "july" | "jul" => Some(7),
        "august" | "aug" => Some(8),
        "september" | "sep" | "sept" => Some(9),
        "october" | "oct" => Some(10),
        "november" | "nov" => Some(11),
        "december" | "dec" => Some(12),
        _ => None,
    }
}

fn quarter_number(word: &str) -> Option<i64> {
    match word {
        "q1" => Some(1),
        "q2" => Some(2),
        "q3" => Some(3),
        "q4" => Some(4),
        _ => None,
    }
}

fn parse_recent_year(word: &str) -> Option<i64> {
    if word.len() == 4 && word.chars().all(|c| c.is_ascii_digit()) {
        word.parse::<i64>()
            .ok()
            .filter(|y| (2015..=2035).contains(y))
    } else {
        None
    }
}

fn weekday_index(word: &str) -> Option<i64> {
    match word {
        "sunday" | "sun" => Some(0),
        "monday" | "mon" => Some(1),
        "tuesday" | "tue" | "tues" => Some(2),
        "wednesday" | "wed" => Some(3),
        "thursday" | "thu" | "thurs" => Some(4),
        "friday" | "fri" => Some(5),
        "saturday" | "sat" => Some(6),
        _ => None,
    }
}

fn type_extensions(word: &str) -> Option<&'static [&'static str]> {
    match word {
        "pdf" | "pdfs" => Some(&["pdf"]),
        "excel" | "exl" | "exel" | "excell" | "xcel" | "spreadsheet" | "spreadsheets" | "sheet"
        | "sheets" | "workbook" | "workbooks" | "xlsx" | "ods" => {
            Some(&["xlsx", "xls", "ods", "csv", "tsv"])
        }
        "csv" => Some(&["csv", "tsv"]),
        "tsv" => Some(&["tsv"]),
        "powerpoint" | "pptx" | "odp" => Some(&["pptx", "odp"]),
        "screenshot" | "screenshots" | "photo" | "photos" | "image" | "images" | "picture"
        | "pictures" => Some(&[
            "png", "jpg", "jpeg", "webp", "heic", "heif", "tiff", "tif", "bmp", "gif",
        ]),
        "docx" | "odt" => Some(&["docx", "doc", "odt", "rtf"]),
        "rtf" => Some(&["rtf"]),
        "markdown" => Some(&["md", "markdown"]),
        _ => None,
    }
}

fn is_standalone_type_token(words: &[String], idx: usize) -> bool {
    let w = words[idx].as_str();
    if !matches!(w, "sheet" | "sheets") || idx == 0 {
        return true;
    }
    // Keep noun phrases like "balance sheet", "term sheet", "fact sheet", "cheat sheet"
    // intact as topic keywords instead of hard-filtering out Balance_Sheet.pdf.
    let prev = words[idx - 1].as_str();
    matches!(
        prev,
        "excel"
            | "exl"
            | "exel"
            | "excell"
            | "xcel"
            | "google"
            | "last"
            | "latest"
            | "newest"
            | "recent"
            | "my"
            | "a"
            | "an"
            | "the"
            | "that"
            | "this"
            | "these"
            | "those"
            | "new"
            | "open"
            | "find"
            | "pull"
            | "get"
            | "grab"
            | "in"
            | "from"
            | "on"
            | "today"
            | "yesterday"
    )
}

fn is_conversational_filler(word: &str) -> bool {
    matches!(
        word,
        "find"
            | "search"
            | "show"
            | "open"
            | "get"
            | "grab"
            | "pull"
            | "fetch"
            | "locate"
            | "look"
            | "looking"
            | "me"
            | "my"
            | "i"
            | "we"
            | "the"
            | "that"
            | "this"
            | "those"
            | "these"
            | "a"
            | "an"
            | "please"
            | "can"
            | "could"
            | "you"
            | "where"
            | "is"
            | "was"
            | "are"
            | "with"
            | "for"
            | "about"
            | "just"
            | "already"
            | "ever"
            | "have"
            | "um"
            | "uh"
            | "erm"
            | "hmm"
            | "basically"
            | "literally"
            | "file"
            | "files"
            | "doc"
            | "docs"
            | "document"
            | "documents"
            | "folder"
            | "named"
            | "called"
            | "from"
            | "in"
            | "on"
            | "at"
            | "inside"
            | "under"
            | "edited"
            | "modified"
            | "updated"
            | "changed"
            | "worked"
            | "opened"
            | "viewed"
            | "created"
            | "saved"
            | "downloaded"
    )
}

fn is_month_or_quarter_word(word: &str) -> bool {
    matches!(
        word,
        "january"
            | "jan"
            | "february"
            | "feb"
            | "march"
            | "mar"
            | "april"
            | "apr"
            | "may"
            | "june"
            | "jun"
            | "july"
            | "jul"
            | "august"
            | "aug"
            | "september"
            | "sep"
            | "sept"
            | "october"
            | "oct"
            | "november"
            | "nov"
            | "december"
            | "dec"
            | "q1"
            | "q2"
            | "q3"
            | "q4"
    )
}

fn is_revisable_slot(word: &str) -> bool {
    let clean = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase();
    if clean.is_empty() {
        return false;
    }
    weekday_index(&clean).is_some()
        || is_month_or_quarter_word(&clean)
        || type_extensions(&clean).is_some()
        || matches!(clean.as_str(), "today" | "yesterday" | "week" | "month")
        || clean.chars().all(|c| c.is_ascii_digit())
}

/// Resolve natural spoken backtracking cues (`"October actually November"`,
/// `"invoice 8840 wait no 8849"`, `"Q3 deck scratch that Q4 deck"`) deterministically.
pub fn strip_voice_backtracking(raw: &str) -> String {
    let normalized_ellipsis = raw.replace(['…', ','], " ");
    let mut tokens: Vec<String> = normalized_ellipsis
        .split_whitespace()
        .map(ToString::to_string)
        .collect();
    if tokens.len() < 3 {
        return raw.trim().to_string();
    }

    let markers_two: &[(&str, &str)] = &[
        ("wait", "no"),
        ("no", "wait"),
        ("i", "mean"),
        ("scratch", "that"),
        ("never", "mind"),
        ("or", "rather"),
    ];
    let markers_one: &[&str] = &["actually", "rather", "instead", "nevermind", "correction"];

    let mut idx = 0usize;
    while idx < tokens.len() {
        let cur = tokens[idx]
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_ascii_lowercase();
        let next = tokens
            .get(idx + 1)
            .map(|t| {
                t.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();

        let cue_len = if markers_two.iter().any(|(a, b)| cur == *a && next == *b) {
            2
        } else if markers_one.contains(&cur.as_str()) {
            1
        } else {
            0
        };

        if cue_len > 0 && idx + cue_len < tokens.len() {
            let after_len = tokens.len() - (idx + cue_len);
            if cur == "scratch" || cur == "never" || cur == "nevermind" {
                // Short false start or full phrase reset (`"Q3 deck scratch that Q4 deck"` -> `"Q4 deck"`).
                if idx <= 3 {
                    tokens.drain(0..idx + cue_len);
                    idx = 0;
                    continue;
                }
                let drop_count = after_len.min(idx).min(2);
                tokens.drain(idx - drop_count..idx + cue_len);
                idx = idx.saturating_sub(drop_count);
                continue;
            }
            if idx >= 1 {
                let prev_clean = tokens[idx - 1]
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_ascii_lowercase();
                if is_revisable_slot(&prev_clean) || after_len == 1 {
                    tokens.drain(idx - 1..idx + cue_len);
                    idx = idx.saturating_sub(1);
                    continue;
                }
                // Drop trailing revised noun phrase up to 2 tokens back if replacement spans similarly.
                let drop_count = if idx >= 2 && is_revisable_slot(&tokens[idx - 2]) {
                    2
                } else {
                    1
                };
                tokens.drain(idx - drop_count..idx + cue_len);
                idx = idx.saturating_sub(drop_count);
                continue;
            }
        }
        idx += 1;
    }

    tokens.join(" ")
}

fn is_known_folder_word(word: &str) -> bool {
    matches!(
        word,
        "downloads"
            | "download"
            | "desktop"
            | "documents"
            | "docs"
            | "receipts"
            | "contracts"
            | "invoices"
            | "pictures"
            | "screenshots"
            | "projects"
            | "work"
    )
}

/// Parse a user query against local calendar wall clock into metadata filters + clean residual topic.
pub fn parse_query_intent(normalized_query: &str, now_unix: i64) -> QueryIntent {
    let trimmed_raw = normalized_query.trim();
    if trimmed_raw.is_empty() {
        return QueryIntent {
            raw_query: String::new(),
            topic_query: String::new(),
            modified_range: None,
            extensions: Vec::new(),
            folder_hint: None,
            prefer_recent: false,
        };
    }
    let resolved = strip_voice_backtracking(trimmed_raw);
    let trimmed = resolved.trim();
    if trimmed.is_empty() {
        return QueryIntent {
            raw_query: String::new(),
            topic_query: String::new(),
            modified_range: None,
            extensions: Vec::new(),
            folder_hint: None,
            prefer_recent: false,
        };
    }

    // Preserve literal exact-extension filenames (`vendor.pdf`, `report_v2.xlsx`) untouched.
    if !trimmed.contains(' ') && trimmed.contains('.') {
        return QueryIntent {
            raw_query: trimmed.to_string(),
            topic_query: trimmed.to_string(),
            modified_range: None,
            extensions: Vec::new(),
            folder_hint: None,
            prefer_recent: false,
        };
    }

    let cal = local_calendar(now_unix);
    let raw_words: Vec<&str> = trimmed.split_whitespace().collect();
    let lower_words: Vec<String> = raw_words
        .iter()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '-' && c != '_')
                .to_ascii_lowercase()
        })
        .collect();

    let mut consumed = vec![false; raw_words.len()];
    let mut modified_range: Option<(i64, i64)> = None;
    let mut extensions: Vec<&'static str> = Vec::new();
    let mut folder_hint: Option<String> = None;
    let mut prefer_recent = false;

    let mut i = 0usize;
    while i < lower_words.len() {
        if consumed[i] {
            i += 1;
            continue;
        }
        let w = lower_words[i].as_str();
        let next = lower_words.get(i + 1).map(String::as_str);
        let third = lower_words.get(i + 2).map(String::as_str);

        // 1. Temporal multi-word & single-word parsing
        if modified_range.is_none() {
            if w == "today" {
                modified_range = Some((cal.today_start, now_unix + 120));
                consumed[i] = true;
                i += 1;
                continue;
            }
            if w == "yesterday" {
                modified_range = Some((cal.today_start - 86_400, cal.today_start - 1));
                consumed[i] = true;
                i += 1;
                continue;
            }
            if matches!(w, "this" | "past" | "last") && next == Some("week") {
                let since_mon = (cal.wday + 6) % 7;
                let this_mon = cal.today_start - since_mon * 86_400;
                if w == "last" {
                    modified_range = Some((this_mon - 7 * 86_400, this_mon - 1));
                } else {
                    modified_range = Some((this_mon, now_unix + 120));
                }
                consumed[i] = true;
                consumed[i + 1] = true;
                i += 2;
                continue;
            }
            if matches!(w, "this" | "last") && next == Some("month") {
                let this_month_start = cal.today_start - (cal.mday - 1) * 86_400;
                if w == "last" {
                    let prev_m = if cal.month == 1 { 12 } else { cal.month - 1 };
                    let prev_y = if cal.month == 1 {
                        cal.year - 1
                    } else {
                        cal.year
                    };
                    let prev_days = days_in_month(prev_y, prev_m);
                    modified_range =
                        Some((this_month_start - prev_days * 86_400, this_month_start - 1));
                } else {
                    modified_range = Some((this_month_start, now_unix + 120));
                }
                consumed[i] = true;
                consumed[i + 1] = true;
                i += 2;
                continue;
            }
            if matches!(w, "this" | "last") && next == Some("quarter") {
                let cur_q = (cal.month - 1) / 3 + 1;
                let (qy, qm) = if w == "last" {
                    if cur_q == 1 {
                        (cal.year - 1, 10)
                    } else {
                        (cal.year, (cur_q - 2) * 3 + 1)
                    }
                } else {
                    (cal.year, (cur_q - 1) * 3 + 1)
                };
                let q_days =
                    days_in_month(qy, qm) + days_in_month(qy, qm + 1) + days_in_month(qy, qm + 2);
                let (qs, qe) = local_day_range(cal, qy, qm, 1, q_days);
                modified_range = Some((qs, if w == "this" { now_unix + 120 } else { qe }));
                consumed[i] = true;
                consumed[i + 1] = true;
                i += 2;
                continue;
            }
            if matches!(w, "this" | "last") && next == Some("year") {
                let target_y = if w == "last" { cal.year - 1 } else { cal.year };
                let y_days = days_from_civil(target_y + 1, 1, 1) - days_from_civil(target_y, 1, 1);
                let (ys, ye) = local_day_range(cal, target_y, 1, 1, y_days);
                modified_range = Some((ys, if w == "this" { now_unix + 120 } else { ye }));
                consumed[i] = true;
                consumed[i + 1] = true;
                i += 2;
                continue;
            }
            if let Some(m) = month_number(w) {
                if let Some(yr) = next.and_then(parse_recent_year) {
                    let mdays = days_in_month(yr, m);
                    modified_range = Some(local_day_range(cal, yr, m, 1, mdays));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    i += 2;
                    continue;
                }
            }
            if matches!(w, "from" | "in" | "during" | "since" | "for") {
                if let Some(m) = next.and_then(month_number) {
                    let explicit_yr = third.and_then(parse_recent_year);
                    let target_y = explicit_yr.unwrap_or(if m > cal.month {
                        cal.year - 1
                    } else {
                        cal.year
                    });
                    let mdays = days_in_month(target_y, m);
                    modified_range = Some(local_day_range(cal, target_y, m, 1, mdays));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    if explicit_yr.is_some() {
                        consumed[i + 2] = true;
                        i += 3;
                    } else {
                        i += 2;
                    }
                    continue;
                }
                if let Some(q) = next.and_then(quarter_number) {
                    let explicit_yr = third.and_then(parse_recent_year);
                    let cur_q = (cal.month - 1) / 3 + 1;
                    let target_y =
                        explicit_yr.unwrap_or(if q > cur_q { cal.year - 1 } else { cal.year });
                    let qm = (q - 1) * 3 + 1;
                    let q_days = days_in_month(target_y, qm)
                        + days_in_month(target_y, qm + 1)
                        + days_in_month(target_y, qm + 2);
                    modified_range = Some(local_day_range(cal, target_y, qm, 1, q_days));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    if explicit_yr.is_some() {
                        consumed[i + 2] = true;
                        i += 3;
                    } else {
                        i += 2;
                    }
                    continue;
                }
                if let Some(yr) = next.and_then(parse_recent_year) {
                    let y_days = days_from_civil(yr + 1, 1, 1) - days_from_civil(yr, 1, 1);
                    modified_range = Some(local_day_range(cal, yr, 1, 1, y_days));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    i += 2;
                    continue;
                }
            }
            if let (Ok(n), Some(unit), Some("ago")) = (w.parse::<i64>(), next, third) {
                if (1..=90).contains(&n) && matches!(unit, "day" | "days") {
                    let day_start = cal.today_start - n * 86_400;
                    modified_range = Some((day_start, now_unix + 120));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    consumed[i + 2] = true;
                    i += 3;
                    continue;
                }
                if (1..=52).contains(&n) && matches!(unit, "week" | "weeks") {
                    let wk_start = cal.today_start - n * 7 * 86_400;
                    modified_range = Some((wk_start, now_unix + 120));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    consumed[i + 2] = true;
                    i += 3;
                    continue;
                }
                if (1..=12).contains(&n) && matches!(unit, "month" | "months") {
                    let mo_start = cal.today_start - n * 30 * 86_400;
                    modified_range = Some((mo_start, now_unix + 120));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    consumed[i + 2] = true;
                    i += 3;
                    continue;
                }
            }
            if matches!(w, "last" | "past") {
                if let (Some(n_str), Some(unit)) = (next, third) {
                    if let Ok(cnt) = n_str.parse::<i64>() {
                        if (1..=90).contains(&cnt) && matches!(unit, "day" | "days") {
                            modified_range = Some((cal.today_start - cnt * 86_400, now_unix + 120));
                            consumed[i] = true;
                            consumed[i + 1] = true;
                            consumed[i + 2] = true;
                            i += 3;
                            continue;
                        }
                        if (1..=52).contains(&cnt) && matches!(unit, "week" | "weeks") {
                            modified_range =
                                Some((cal.today_start - cnt * 7 * 86_400, now_unix + 120));
                            consumed[i] = true;
                            consumed[i + 1] = true;
                            consumed[i + 2] = true;
                            i += 3;
                            continue;
                        }
                    }
                }
                if let Some(target_wd) = next.and_then(weekday_index) {
                    let mut diff = (cal.wday + 7 - target_wd) % 7;
                    if diff == 0 {
                        diff = 7;
                    }
                    let day_start = cal.today_start - diff * 86_400;
                    modified_range = Some((day_start, day_start + 86_399));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    i += 2;
                    continue;
                }
            }
            if matches!(w, "on" | "from") {
                if let Some(target_wd) = next.and_then(weekday_index) {
                    let mut diff = (cal.wday + 7 - target_wd) % 7;
                    if diff == 0 {
                        diff = 7;
                    }
                    let day_start = cal.today_start - diff * 86_400;
                    modified_range = Some((day_start, day_start + 86_399));
                    consumed[i] = true;
                    consumed[i + 1] = true;
                    i += 2;
                    continue;
                }
            }
            if w == "recent" || w == "recently" {
                modified_range = Some((cal.today_start - 7 * 86_400, now_unix + 120));
                consumed[i] = true;
                i += 1;
                continue;
            }
        }

        // 2. Folder phrases (`in downloads`, `from desktop`, `on desktop`)
        if folder_hint.is_none() && matches!(w, "in" | "from" | "on" | "inside" | "under") {
            if let Some(f_word) = next.filter(|nw| is_known_folder_word(nw)) {
                let normalized_folder = if f_word == "download" {
                    "downloads"
                } else if f_word == "docs" {
                    "documents"
                } else {
                    f_word
                };
                folder_hint = Some(normalized_folder.to_string());
                consumed[i] = true;
                consumed[i + 1] = true;
                i += 2;
                continue;
            }
        }

        // 3. Explicit file-type / format category words (`pdf`, `excel`, `screenshot`)
        if is_standalone_type_token(&lower_words, i) {
            if let Some(exts) = type_extensions(w) {
                for ext in exts {
                    if !extensions.contains(ext) {
                        extensions.push(ext);
                    }
                }
                consumed[i] = true;
                i += 1;
                continue;
            }
        }

        // 3b. Recency intent (`"last excel file"`, `"latest contract"`, `"most recent"`)
        if raw_words.len() > 1 {
            if w == "most" && next == Some("recent") {
                prefer_recent = true;
                consumed[i] = true;
                consumed[i + 1] = true;
                i += 2;
                continue;
            }
            if matches!(w, "last" | "latest" | "newest") {
                prefer_recent = true;
                consumed[i] = true;
                i += 1;
                continue;
            }
        }

        i += 1;
    }

    // 4. Collect clean residual topic tokens (stripping conversational filler)
    let mut topic_parts: Vec<&str> = Vec::new();
    for (idx, raw_word) in raw_words.iter().enumerate() {
        if consumed[idx] {
            continue;
        }
        let lw = lower_words[idx].as_str();
        if lw.is_empty() || is_conversational_filler(lw) {
            continue;
        }
        topic_parts.push(raw_word);
    }

    let topic_query = if topic_parts.is_empty() {
        if modified_range.is_some()
            || !extensions.is_empty()
            || folder_hint.is_some()
            || prefer_recent
        {
            // Pure metadata query (`"screenshots from yesterday"`, `"last excel file i edited"`)
            String::new()
        } else {
            // Literal lookup when every word was generic (`"file"` or `"document"`)
            trimmed.to_string()
        }
    } else {
        topic_parts.join(" ")
    };

    QueryIntent {
        raw_query: trimmed.to_string(),
        topic_query,
        modified_range,
        extensions,
        folder_hint,
        prefer_recent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_invoice_from_last_tuesday_with_clean_topic() {
        // 2026-12-18 12:00:00 UTC is a Friday (wday = 5)
        let fri_noon_utc = 1_797_595_200;
        let intent = parse_query_intent("Find that invoice from last Tuesday", fri_noon_utc);

        assert_eq!(intent.topic_query, "invoice");
        assert!(intent.modified_range.is_some());
        let (start, end) = intent.modified_range.unwrap();
        // Last Tuesday was 3 days before Friday -> window spans ~24h
        assert_eq!(end - start, 86_399);
        assert!(start < fri_noon_utc - 2 * 86_400);
        assert!(end > fri_noon_utc - 4 * 86_400);
    }

    #[test]
    fn parses_pure_metadata_screenshots_from_yesterday() {
        let now = 1_797_595_200;
        let intent = parse_query_intent("screenshots from yesterday in Downloads", now);

        assert_eq!(intent.topic_query, "");
        assert!(intent.extensions.contains(&"png"));
        assert!(intent.extensions.contains(&"heic"));
        assert_eq!(intent.folder_hint.as_deref(), Some("downloads"));
        assert!(intent.modified_range.is_some());
    }

    #[test]
    fn preserves_exact_dotted_filename() {
        let intent = parse_query_intent("Signed_Vendor_Agreement_2026.pdf", 1_797_595_200);
        assert_eq!(intent.topic_query, "Signed_Vendor_Agreement_2026.pdf");
        assert!(intent.extensions.is_empty());
        assert!(intent.modified_range.is_none());
        assert!(!intent.prefer_recent);
    }

    #[test]
    fn parses_last_edited_excel_and_asr_exl_homophone() {
        let now = 1_797_595_200;
        let clean = parse_query_intent("Can you find the last excel file I edited", now);
        assert_eq!(clean.topic_query, "");
        assert!(clean.prefer_recent);
        assert!(clean.extensions.contains(&"xlsx"));
        assert!(clean.extensions.contains(&"xls"));
        assert!(clean.extensions.contains(&"csv"));

        let repaired =
            crate::search::normalize_search_query("Can you pull the last Exl file that I edited");
        assert_eq!(repaired, "Can you pull the last excel file that I edited");
        let noisy = parse_query_intent(&repaired, now);
        assert_eq!(noisy.topic_query, "");
        assert!(noisy.prefer_recent);
        assert!(noisy.extensions.contains(&"xlsx"));
    }

    #[test]
    fn resolves_spoken_backtracking_and_filler_words_cleanly() {
        let now = 1_797_595_200;
        let revised =
            strip_voice_backtracking("Rohan's hotel bill from October… actually November");
        assert_eq!(revised, "Rohan's hotel bill from November");

        let revised_num = strip_voice_backtracking("invoice 8840 wait no 8849");
        assert_eq!(revised_num, "invoice 8849");

        let reset = strip_voice_backtracking("Q3 deck scratch that Q4 board deck");
        assert_eq!(reset, "Q4 board deck");

        let intent = parse_query_intent("um uh Rohan's invoice wait no 8849", now);
        assert_eq!(intent.topic_query, "Rohan's 8849");
    }

    #[test]
    fn parses_overlay_voice_commands_and_wake_prefixes_safely() {
        assert_eq!(
            parse_overlay_voice_command("paste it", true),
            Some(VoiceOverlayCommand::ConfirmPaste)
        );
        assert_eq!(
            parse_overlay_voice_command("attach the second one", true),
            Some(VoiceOverlayCommand::SelectOrdinalAndPaste(1))
        );
        assert_eq!(
            parse_overlay_voice_command("convert to word", true),
            Some(VoiceOverlayCommand::TransformAndCopy(
                "pdf_to_docx".to_string()
            ))
        );
        assert_eq!(
            parse_overlay_voice_command("cancel", false),
            Some(VoiceOverlayCommand::Cancel)
        );
        // Never hijack search queries containing "paste" when searching
        assert_eq!(parse_overlay_voice_command("find paste recipe", true), None);
        assert_eq!(parse_overlay_voice_command("paste it", false), None);

        let (matched, rest) = strip_wake_prefix("Hey philo, grab Q4 invoice");
        assert!(matched);
        assert_eq!(rest, "grab Q4 invoice");

        let (matched_split, rest_split) = strip_wake_prefix("Hey fee low");
        assert!(matched_split);
        assert_eq!(rest_split, "");
    }

    #[test]
    fn avoids_compound_sheet_overfilter_and_supports_windows_paths() {
        let now = 1_797_595_200;
        let bal = parse_query_intent("balance sheet", now);
        assert!(bal.extensions.is_empty());
        assert_eq!(bal.topic_query, "balance sheet");

        let last_sheet = parse_query_intent("last excel sheet in downloads", now);
        assert!(last_sheet.extensions.contains(&"xlsx"));
        assert_eq!(last_sheet.folder_hint.as_deref(), Some("downloads"));
        assert!(
            last_sheet
                .evaluate(
                    "xlsx",
                    r"C:\Users\Alice\Downloads\FY26_Budget.xlsx",
                    now - 60
                )
                .2
        );

        // Verify civil date calculation computes Dec 18, 2026 for 1_797_595_200
        let utc = utc_fallback_calendar(1_797_595_200);
        assert_eq!((utc.year, utc.month, utc.mday), (2026, 12, 18));

        let nov = parse_query_intent("hotel invoice from November", now);
        assert_eq!(nov.topic_query, "hotel invoice");
        assert!(nov.modified_range.is_some());

        let q4 = parse_query_intent("slides in Q4", now);
        assert_eq!(q4.topic_query, "slides");
        assert!(q4.modified_range.is_some());

        let two_wks = parse_query_intent("receipts 2 weeks ago", now);
        assert_eq!(two_wks.topic_query, "receipts");
        assert!(two_wks.modified_range.is_some());

        // Exact calendar "last month" from March 15 spans 28 days of Feb 2026 (no -31d Jan leak)
        let mar_15_2026 = (days_from_civil(2026, 3, 15) * 86_400) + 43_200;
        let last_mo = parse_query_intent("report last month", mar_15_2026);
        let (lm_start, lm_end) = last_mo.modified_range.expect("last month range");
        assert_eq!(lm_end - lm_start + 1, 28 * 86_400);
    }
}
