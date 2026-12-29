//! Hybrid search contracts, SQLite FTS5 + `sqlite-vec` search, and RRF scoring.

pub mod context;
pub mod intent;

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, types::Value, Connection};
use serde::{Deserialize, Serialize};
use zerocopy::IntoBytes;

pub use context::ScreenContextSnapshot;
pub use intent::{
    now_unix_secs, parse_overlay_voice_command, parse_query_intent, strip_wake_prefix, QueryIntent,
    VoiceOverlayCommand,
};

use crate::db::parse_source_type;
use crate::embeddings::EmbeddingEngine;
use crate::guardrails::{filter_sensitive_results, is_sensitive_path};
use crate::search::context::{
    alias_match_strength, compute_frecency_boost, context_app_boost, screen_context_boost,
    screen_context_expansion_terms,
};
use crate::Result;

/// Search execution mode matching `docs/CONTRACTS.md`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SearchMode {
    #[default]
    Hybrid,
    Exact,
    Semantic,
}

/// Origin of an indexed file (`local` in v1; `gdrive` / `onedrive` ready for v2).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SourceType {
    #[default]
    Local,
    Gdrive,
    Onedrive,
}

/// Match source classification for UI badge rendering.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatchType {
    Filename,
    Chunk,
    Cell,
    Semantic,
}

/// Search result returned to Tauri IPC and MCP consumers (`docs/CONTRACTS.md`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub file_id: String,
    pub filename: String,
    pub extension: String,
    pub uri: String,
    pub source_type: SourceType,
    pub match_type: MatchType,
    pub snippet: String,
    pub modified_at: i64,
    pub score: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_alias: Option<String>,
}

/// Phase 4 search-time context and safety guardrail options.
#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub target_app: Option<String>,
    pub sensitive_guardrail: bool,
    pub custom_blocked_terms: Vec<String>,
    pub screen_context: Option<ScreenContextSnapshot>,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            target_app: None,
            sensitive_guardrail: true,
            custom_blocked_terms: Vec::new(),
            screen_context: None,
        }
    }
}

/// RRF constant `k` and deterministic match boosts from `docs/CONTRACTS.md`.
pub const RRF_K: f64 = 60.0;
pub const FILENAME_SUBSTRING_BOOST: f64 = 0.05;
pub const TABULAR_EXACT_BOOST: f64 = 0.08;

/// Compute combined Reciprocal Rank Fusion score.
pub fn compute_rrf_score(
    fts_rank: Option<usize>,
    vec_rank: Option<usize>,
    filename_substring_match: bool,
    exact_cell_match: bool,
) -> f64 {
    let fts_term = fts_rank.map_or(0.0, |r| 1.0 / (RRF_K + r as f64));
    let vec_term = vec_rank.map_or(0.0, |r| 1.0 / (RRF_K + r as f64));
    let filename_boost = if filename_substring_match {
        FILENAME_SUBSTRING_BOOST
    } else {
        0.0
    };
    let cell_boost = if exact_cell_match {
        TABULAR_EXACT_BOOST
    } else {
        0.0
    };

    fts_term + vec_term + filename_boost + cell_boost
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumWord {
    Digit(u64), // 0..=9
    Teen(u64),  // 10..=19
    Ten(u64),   // 20, 30, ..., 90
    Scale(u64), // 100, 1000, 1_000_000
}

fn parse_number_word(word_lower: &str) -> Option<NumWord> {
    match word_lower {
        "zero" | "oh" => Some(NumWord::Digit(0)),
        "one" => Some(NumWord::Digit(1)),
        "two" => Some(NumWord::Digit(2)),
        "three" => Some(NumWord::Digit(3)),
        "four" => Some(NumWord::Digit(4)),
        "five" => Some(NumWord::Digit(5)),
        "six" => Some(NumWord::Digit(6)),
        "seven" => Some(NumWord::Digit(7)),
        "eight" => Some(NumWord::Digit(8)),
        "nine" => Some(NumWord::Digit(9)),
        "ten" => Some(NumWord::Teen(10)),
        "eleven" => Some(NumWord::Teen(11)),
        "twelve" => Some(NumWord::Teen(12)),
        "thirteen" => Some(NumWord::Teen(13)),
        "fourteen" => Some(NumWord::Teen(14)),
        "fifteen" => Some(NumWord::Teen(15)),
        "sixteen" => Some(NumWord::Teen(16)),
        "seventeen" => Some(NumWord::Teen(17)),
        "eighteen" => Some(NumWord::Teen(18)),
        "nineteen" => Some(NumWord::Teen(19)),
        "twenty" => Some(NumWord::Ten(20)),
        "thirty" => Some(NumWord::Ten(30)),
        "forty" | "fourty" => Some(NumWord::Ten(40)),
        "fifty" => Some(NumWord::Ten(50)),
        "sixty" => Some(NumWord::Ten(60)),
        "seventy" => Some(NumWord::Ten(70)),
        "eighty" => Some(NumWord::Ten(80)),
        "ninety" => Some(NumWord::Ten(90)),
        "hundred" => Some(NumWord::Scale(100)),
        "thousand" => Some(NumWord::Scale(1_000)),
        "million" => Some(NumWord::Scale(1_000_000)),
        _ => None,
    }
}

fn format_number_span(span: &[NumWord]) -> String {
    // Sequence of individual single-digit words (`"eight eight four nine"` -> `"8849"`).
    if span.len() >= 2 && span.iter().all(|w| matches!(w, NumWord::Digit(_))) {
        let mut s = String::with_capacity(span.len());
        for w in span {
            if let NumWord::Digit(d) = w {
                s.push(char::from_digit(*d as u32, 10).unwrap_or('0'));
            }
        }
        return s;
    }

    // Paired year/ID cadence like `"twenty twenty six"` -> `"2026"`.
    if span.len() >= 2
        && !span.iter().any(|w| matches!(w, NumWord::Scale(_)))
        && matches!(span[0], NumWord::Ten(20) | NumWord::Teen(19))
        && matches!(span[1], NumWord::Ten(_) | NumWord::Teen(_))
    {
        let first = match span[0] {
            NumWord::Ten(v) | NumWord::Teen(v) => v,
            _ => 0,
        };
        let second: u64 = span[1..]
            .iter()
            .map(|w| match w {
                NumWord::Digit(v) | NumWord::Teen(v) | NumWord::Ten(v) => *v,
                NumWord::Scale(_) => 0,
            })
            .sum();
        if second < 100 {
            return format!("{first}{second:02}");
        }
    }

    // Standard English cardinal aggregation (`"eight thousand eight hundred forty nine"` -> `8849`).
    let mut total = 0_u64;
    let mut group = 0_u64;
    for &w in span {
        match w {
            NumWord::Digit(v) | NumWord::Teen(v) | NumWord::Ten(v) => {
                group += v;
            }
            NumWord::Scale(100) => {
                group = group.max(1) * 100;
            }
            NumWord::Scale(scale) => {
                total += group.max(1) * scale;
                group = 0;
            }
        }
    }
    (total + group).to_string()
}

fn collapse_spoken_numbers(tokens: Vec<String>) -> Vec<String> {
    let mut expanded: Vec<(String, Option<NumWord>)> = Vec::with_capacity(tokens.len() + 4);
    for tok in tokens {
        let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '.');
        let lw = trimmed.to_ascii_lowercase();
        if lw.contains('-') {
            let parts: Vec<&str> = lw.split('-').collect();
            if parts.len() == 2 {
                if let (Some(a), Some(b)) =
                    (parse_number_word(parts[0]), parse_number_word(parts[1]))
                {
                    expanded.push((parts[0].to_string(), Some(a)));
                    expanded.push((parts[1].to_string(), Some(b)));
                    continue;
                }
            }
        }
        expanded.push((tok, parse_number_word(&lw)));
    }

    let mut out = Vec::with_capacity(expanded.len());
    let mut i = 0usize;
    while i < expanded.len() {
        let Some(first_nw) = expanded[i].1 else {
            out.push(expanded[i].0.clone());
            i += 1;
            continue;
        };

        // Ignore lone `"oh"` or `"hundred"`/`.million` without leading digit unless followed by another number.
        let mut j = i + 1;
        while j < expanded.len() && expanded[j].1.is_some() {
            // Do not merge `"twenty"` + `"twenty"`? Wait — allow year pairs, split only on impossible scales.
            j += 1;
        }
        let span_len = j - i;
        let prev_is_id_cue = out.last().is_some_and(|prev| {
            matches!(
                prev.to_ascii_lowercase().as_str(),
                "invoice"
                    | "row"
                    | "sheet"
                    | "page"
                    | "line"
                    | "id"
                    | "number"
                    | "no"
                    | "step"
                    | "tier"
                    | "version"
                    | "q"
            )
        });

        let should_convert = if span_len >= 2 {
            true
        } else {
            match first_nw {
                NumWord::Digit(0) | NumWord::Scale(_) => false, // don't rewrite standalone "oh"/"hundred"
                NumWord::Digit(1) => prev_is_id_cue, // keep standalone "one pdf" natural; convert "row one" -> "row 1"
                NumWord::Digit(_) | NumWord::Teen(_) | NumWord::Ten(_) => prev_is_id_cue,
            }
        };

        if should_convert {
            let span: Vec<NumWord> = expanded[i..j].iter().filter_map(|(_, nw)| *nw).collect();
            out.push(format_number_span(&span));
            i = j;
        } else {
            out.push(expanded[i].0.clone());
            i += 1;
        }
    }
    out
}

/// Normalize spoken ASR punctuation, `"dot md"` extensions, spoken numbers (`"eight eight four nine"`
/// or `"eight thousand eight hundred forty nine"` -> `"8849"`), and unambiguous file-type ASR slips
/// without mangling literal filenames.
pub fn normalize_search_query(raw: &str) -> String {
    let mut s = raw
        .trim()
        .trim_end_matches(['.', ',', '?', '!', ';'])
        .trim()
        .to_string();
    let lower = s.to_ascii_lowercase();
    for (spoken, ext) in [
        (" dot m d", ".md"),
        (" dot md", ".md"),
        (" dot pdf", ".pdf"),
        (" dot txt", ".txt"),
        (" dot text", ".txt"),
        (" dot csv", ".csv"),
        (" dot xlsx", ".xlsx"),
        (" dot exl", ".xlsx"),
        (" dot excel", ".xlsx"),
        (" dot docx", ".docx"),
        (" dot json", ".json"),
    ] {
        if lower.ends_with(spoken) && s.len() > spoken.len() {
            let cut = s.len() - spoken.len();
            s.truncate(cut);
            s.push_str(ext);
            break;
        }
    }

    // Repair standalone ASR homophones for multi-word spoken queries (keep dotted exact names intact).
    if s.contains(' ') {
        let mut repaired = Vec::new();
        let tokens: Vec<&str> = s.split_whitespace().collect();
        let mut idx = 0usize;
        while idx < tokens.len() {
            let tok = tokens[idx];
            let lw = tok
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_ascii_lowercase();
            let next_lw = tokens
                .get(idx + 1)
                .map(|t| {
                    t.trim_matches(|c: char| !c.is_alphanumeric())
                        .to_ascii_lowercase()
                })
                .unwrap_or_default();

            if lw == "mark" && next_lw == "down" {
                repaired.push("markdown".to_string());
                idx += 2;
                continue;
            }
            if matches!(lw.as_str(), "guard" | "godard" | "god") && next_lw == "rails" {
                repaired.push("guardrails".to_string());
                idx += 2;
                continue;
            }
            if lw == "form"
                && matches!(
                    next_lw.as_str(),
                    "last"
                        | "this"
                        | "past"
                        | "yesterday"
                        | "today"
                        | "monday"
                        | "tuesday"
                        | "wednesday"
                        | "thursday"
                        | "friday"
                        | "saturday"
                        | "sunday"
                        | "downloads"
                        | "desktop"
                        | "documents"
                )
            {
                repaired.push("from".to_string());
                idx += 1;
                continue;
            }
            let replaced = match lw.as_str() {
                "exl" | "exel" | "excell" | "xcel" => "excel",
                "mockdown" => "markdown",
                "qarterly" => "quarterly",
                "pbf" => "pdf",
                _ => tok,
            };
            repaired.push(replaced.to_string());
            idx += 1;
        }
        return collapse_spoken_numbers(repaired).join(" ");
    } else if matches!(
        s.to_ascii_lowercase().as_str(),
        "exl" | "exel" | "excell" | "xcel"
    ) {
        return "excel".to_string();
    } else if s.eq_ignore_ascii_case("mockdown") {
        return "markdown".to_string();
    } else if s.eq_ignore_ascii_case("qarterly") {
        return "quarterly".to_string();
    }
    s
}

fn is_known_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "md" | "pdf"
            | "txt"
            | "csv"
            | "xlsx"
            | "xls"
            | "docx"
            | "doc"
            | "json"
            | "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "pptx"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "py"
            | "toml"
            | "yaml"
            | "yml"
            | "html"
            | "htm"
            | "xml"
            | "css"
            | "scss"
            | "odp"
            | "odt"
            | "ods"
            | "tsv"
            | "rtf"
            | "eml"
            | "go"
            | "java"
            | "swift"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "db"
    )
}

/// Extract clean voice dictionary hints (screen context entities first, then user aliases,
/// learned nicknames, and recent filenames) for offline speech recognition biasing.
pub fn top_voice_context_hints_with_screen(
    conn: &Connection,
    screen_entities: &[String],
    limit: usize,
) -> Vec<String> {
    let cap = limit.clamp(1, 100);
    let mut out = Vec::with_capacity(cap);
    let mut seen = std::collections::HashSet::with_capacity(cap);

    for ent in screen_entities {
        let clean = ent.trim();
        if clean.len() >= 2 && seen.insert(clean.to_ascii_lowercase()) {
            out.push(clean.to_string());
            if out.len() >= cap {
                return out;
            }
        }
    }

    for hint in top_voice_context_hints(conn, cap) {
        if seen.insert(hint.to_ascii_lowercase()) {
            out.push(hint);
            if out.len() >= cap {
                break;
            }
        }
    }
    out
}

/// Extract clean voice dictionary hints (user aliases, learned nicknames, and recent filenames)
/// for offline speech recognition biasing and phonetic repair.
pub fn top_voice_context_hints(conn: &Connection, limit: usize) -> Vec<String> {
    let cap = limit.clamp(1, 100);
    let mut out = Vec::with_capacity(cap);
    let mut seen = std::collections::HashSet::with_capacity(cap);

    if let Ok(mut alias_stmt) =
        conn.prepare_cached("SELECT alias FROM file_aliases ORDER BY created_at DESC LIMIT 32")
    {
        if let Ok(rows) = alias_stmt.query_map([], |row| row.get::<_, String>(0)) {
            for alias in rows.flatten() {
                let clean = alias.trim();
                if clean.len() >= 2 && seen.insert(clean.to_ascii_lowercase()) {
                    out.push(clean.to_string());
                    if out.len() >= cap {
                        return out;
                    }
                }
            }
        }
    }

    if let Ok(mut learned_stmt) = conn.prepare_cached(
        "SELECT query_norm FROM learned_query_aliases ORDER BY (confirm_count - skip_count) DESC LIMIT 24",
    ) {
        if let Ok(rows) = learned_stmt.query_map([], |row| row.get::<_, String>(0)) {
            for q in rows.flatten() {
                let clean = q.trim();
                if clean.len() >= 3 && seen.insert(clean.to_ascii_lowercase()) {
                    out.push(clean.to_string());
                    if out.len() >= cap {
                        return out;
                    }
                }
            }
        }
    }

    if let Ok(mut corr_stmt) = conn.prepare_cached(
        "SELECT target_term FROM voice_corrections WHERE confirm_count >= 2 ORDER BY confirm_count DESC, last_used_at DESC LIMIT 24",
    ) {
        if let Ok(rows) = corr_stmt.query_map([], |row| row.get::<_, String>(0)) {
            for term in rows.flatten() {
                let clean = term.trim();
                if clean.len() >= 3 && seen.insert(clean.to_ascii_lowercase()) {
                    out.push(clean.to_string());
                    if out.len() >= cap {
                        return out;
                    }
                }
            }
        }
    }

    let Ok(mut stmt) =
        conn.prepare_cached("SELECT filename FROM files ORDER BY modified_at DESC LIMIT ?1")
    else {
        return out;
    };
    let Ok(rows) = stmt.query_map(params![cap as i64], |row| row.get::<_, String>(0)) else {
        return out;
    };

    for fname in rows.flatten() {
        let stem = fname.rsplit_once('.').map_or(fname.as_str(), |(s, _)| s);
        let clean = stem.replace(['_', '-'], " ");
        let trimmed = clean.trim();
        if trimmed.len() >= 3 && seen.insert(trimmed.to_ascii_lowercase()) {
            out.push(trimmed.to_string());
            if out.len() >= cap {
                break;
            }
        }
        if fname.len() >= 4 && seen.insert(fname.to_ascii_lowercase()) && out.len() < cap {
            out.push(fname);
            if out.len() >= cap {
                break;
            }
        }
    }
    out
}

/// Sanitize a free-form user query into a safe FTS5 prefix/exact query.
pub fn build_fts_match_query(raw: &str) -> String {
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|tok| {
            let escaped = tok.replace('"', "\"\"");
            format!("\"{escaped}\"*")
        })
        .collect();

    tokens.join(" AND ")
}

/// Format a concise two-level parent path (`Folder/Subfolder`) to disambiguate matching filenames.
pub fn short_parent_hint(uri: &str) -> String {
    let path = Path::new(uri);
    let mut parts: Vec<&str> = path
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| c.as_os_str().to_str())
                .filter(|s| *s != "/" && !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if parts.len() > 2 {
        parts = parts.split_off(parts.len() - 2);
    }
    if parts.is_empty() {
        "Local".to_string()
    } else {
        parts.join("/")
    }
}

fn parse_match_type(raw: &str) -> MatchType {
    match raw {
        "cell" => MatchType::Cell,
        "chunk" => MatchType::Chunk,
        "semantic" => MatchType::Semantic,
        _ => MatchType::Filename,
    }
}

struct RankedCandidate {
    result: SearchResult,
    fts_rank: Option<usize>,
    vec_rank: Option<usize>,
    vec_cos: Option<f64>,
    filename_match: bool,
    exact_cell_match: bool,
    phonetic_rescue: bool,
}

fn strip_spoken_media_suffix(joined: &str) -> &str {
    for suffix in [
        "markdown",
        "mockdown",
        "spreadsheet",
        "document",
        "workbook",
        "sheet",
        "file",
        "pdf",
        "xlsx",
        "docx",
        "csv",
        "txt",
        "md",
    ] {
        if let Some(stem) = joined.strip_suffix(suffix) {
            if stem.len() >= 3 {
                return stem;
            }
        }
    }
    joined
}

fn phonetic_skeleton(input: &str) -> String {
    let clean: String = input
        .bytes()
        .filter(|b| b.is_ascii_alphabetic())
        .map(|b| (b as char).to_ascii_lowercase())
        .collect();
    let bytes = clean.as_bytes();
    if bytes.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let cur = bytes[i];
        let next = bytes.get(i + 1).copied();
        let prev = if i > 0 { Some(bytes[i - 1]) } else { None };
        let mapped: Option<char> = match (cur, next) {
            (b'p', Some(b'h')) => {
                i += 1;
                Some('f')
            }
            (b'g', Some(b'h')) => {
                i += 1;
                if prev.is_none() {
                    Some('g')
                } else {
                    None
                }
            }
            (b'k', Some(b'n')) if prev.is_none() => {
                i += 1;
                Some('n')
            }
            (b'w', Some(b'r')) if prev.is_none() => {
                i += 1;
                Some('r')
            }
            (b'c', Some(b'k')) => {
                i += 1;
                Some('k')
            }
            (b'q', Some(b'u')) => {
                i += 1;
                Some('k')
            }
            (b'c', Some(b'e' | b'i' | b'y')) => Some('s'),
            (b'c', _) => Some('k'),
            (b'q', _) => Some('k'),
            (b'x', _) => {
                if !out.ends_with('k') {
                    out.push('k');
                }
                Some('s')
            }
            (b'z', _) => Some('s'),
            (b'a' | b'e' | b'i' | b'o' | b'u' | b'y', _) => {
                if i == 0 {
                    Some('a')
                } else {
                    None
                }
            }
            (c, _) => Some(c as char),
        };
        if let Some(ch) = mapped {
            if !out.ends_with(ch) {
                out.push(ch);
            }
        }
        i += 1;
    }
    out
}

fn best_fuzzy_filename_similarity(
    query_tokens: &[&str],
    q_joined: &str,
    filename: &str,
    scratch: &mut String,
) -> f64 {
    if query_tokens.is_empty() {
        return 0.0;
    }
    let stem = filename.rsplit_once('.').map_or(filename, |(s, _)| s);
    scratch.clear();
    scratch.push_str(stem);
    scratch.make_ascii_lowercase();

    let has_tokens = scratch
        .split(|c: char| !c.is_alphanumeric())
        .any(|t| t.len() >= 2);
    if !has_tokens {
        return 0.0;
    }

    let mut per_token_ok = true;
    let mut sum = 0.0;
    for q in query_tokens {
        let mut best = 0.0_f64;
        for ft in scratch
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.len() >= 2)
        {
            let sim = strsim::jaro_winkler(q, ft);
            if sim > best {
                best = sim;
            }
        }
        if best < 0.82 {
            per_token_ok = false;
            break;
        }
        sum += best;
    }
    let token_score = if per_token_ok {
        sum / query_tokens.len() as f64
    } else {
        0.0
    };

    // Compound-split recovery (e.g. voice "Guard rails" or "Techmark down" -> `guradrails.md` / `tech.md`).
    let mut compound_score = 0.0_f64;
    if q_joined.len() >= 4 {
        let file_joined: String = scratch
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if !file_joined.is_empty() {
            compound_score = strsim::jaro_winkler(q_joined, &file_joined);
            let stripped = strip_spoken_media_suffix(q_joined);
            if stripped.len() != q_joined.len() {
                compound_score = compound_score.max(strsim::jaro_winkler(stripped, &file_joined));
            }
        }
    }

    token_score.max(compound_score)
}

fn query_token_coverage(lowered_query: &str, filename: &str, snippet: &str) -> f64 {
    let tokens: Vec<&str> = lowered_query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 3)
        .collect();
    if tokens.is_empty() {
        return 0.0;
    }
    let hay = format!(
        "{} {}",
        filename.to_ascii_lowercase(),
        snippet.to_ascii_lowercase()
    );
    let hits = tokens.iter().filter(|t| hay.contains(*t)).count();
    hits as f64 / tokens.len() as f64
}

/// Extract a readable ~120-char excerpt centered around the first matched query token.
pub fn extract_centered_snippet(content: &str, tokens: &[&str], max_chars: usize) -> String {
    let normalized: String = content.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return String::new();
    }
    let total_chars = normalized.chars().count();
    if total_chars <= max_chars {
        return normalized;
    }

    let lower = normalized.to_ascii_lowercase();
    let match_byte = tokens
        .iter()
        .filter(|t| t.chars().count() >= 2)
        .filter_map(|tok| lower.find(&tok.to_ascii_lowercase()))
        .min();

    let match_char_idx = match_byte.map_or(0, |b| lower[..b].chars().count());
    let lead = (max_chars / 3).max(16);
    let mut start = match_char_idx.saturating_sub(lead);
    if start + max_chars > total_chars {
        start = total_chars.saturating_sub(max_chars);
    }

    let chars: Vec<char> = normalized.chars().collect();
    if start > 0 {
        // Snap forward to whitespace boundary so the snippet never starts mid-word.
        if let Some(rel_ws) = chars[start..]
            .iter()
            .take(18)
            .position(|c| c.is_whitespace())
        {
            start += rel_ws + 1;
        }
    }
    let mut end = (start + max_chars).min(total_chars);
    if end < total_chars {
        if let Some(rel_ws) = chars[start..end]
            .iter()
            .rev()
            .take(18)
            .position(|c| c.is_whitespace())
        {
            end = end.saturating_sub(rel_ws).max(start + 24).min(total_chars);
        }
    }

    let slice: String = chars[start..end].iter().collect();
    let trimmed = slice.trim();
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(trimmed);
    if end < total_chars {
        out.push('…');
    }
    out
}

/// Fetch constrained FTS5 matches (`modified_range` / `extensions` / `folder_hint`) so older
/// archive documents never crowd out content matches inside the user's requested slice.
fn collect_constrained_fts_candidates(
    conn: &Connection,
    topic_query: &str,
    intent: &QueryIntent,
    limit: usize,
) -> Result<Vec<SearchResult>> {
    if !intent.has_constraints() {
        return Ok(Vec::new());
    }
    let fts_query = build_fts_match_query(topic_query);
    if fts_query.is_empty() {
        return Ok(Vec::new());
    }

    let lowered = topic_query.to_ascii_lowercase();
    let tokens: Vec<&str> = lowered.split_whitespace().collect();
    let mut clauses = vec!["fts_index MATCH ?1".to_string()];
    let mut args: Vec<Value> = vec![Value::Text(fts_query)];

    if let Some((start, end)) = intent.modified_range {
        args.push(Value::Integer(start));
        let ps = args.len();
        args.push(Value::Integer(end));
        let pe = args.len();
        clauses.push(format!("f.modified_at BETWEEN ?{ps} AND ?{pe}"));
    }
    if !intent.extensions.is_empty() {
        let mut placeholders = Vec::with_capacity(intent.extensions.len());
        for ext in &intent.extensions {
            args.push(Value::Text((*ext).to_string()));
            placeholders.push(format!("?{}", args.len()));
        }
        clauses.push(format!(
            "LOWER(f.extension) IN ({})",
            placeholders.join(", ")
        ));
    }
    if let Some(ref folder) = intent.folder_hint {
        let escaped = folder
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        args.push(Value::Text(format!("%/{escaped}/%")));
        let p_sub = args.len();
        args.push(Value::Text(format!("%/{escaped}")));
        let p_end = args.len();
        clauses.push(format!(
            "(REPLACE(LOWER(f.uri), CHAR(92), '/') LIKE ?{p_sub} ESCAPE '\\' OR REPLACE(LOWER(f.uri), CHAR(92), '/') LIKE ?{p_end} ESCAPE '\\')"
        ));
    }

    args.push(Value::Integer(limit.clamp(1, 30) as i64));
    let p_lim = args.len();
    let sql = format!(
        "SELECT f.id, f.source_type, f.uri, f.filename, f.extension, f.modified_at,
                idx.entity_type, idx.context_meta, idx.searchable_text
         FROM fts_index idx
         JOIN files f ON f.id = idx.file_id
         WHERE {}
         ORDER BY bm25(fts_index) ASC
         LIMIT ?{p_lim}",
        clauses.join(" AND ")
    );

    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args), |row| {
        let st: String = row.get(1)?;
        let uri: String = row.get(2)?;
        let entity_type: String = row.get(6)?;
        let context_meta: String = row.get(7)?;
        let searchable_text: String = row.get(8)?;
        let match_type = parse_match_type(&entity_type);

        let snippet = if match_type == MatchType::Cell {
            format_matched_cell_snippet(&context_meta, &searchable_text, &tokens).0
        } else if match_type == MatchType::Filename {
            short_parent_hint(&uri)
        } else {
            let parent = short_parent_hint(&uri);
            let centered = extract_centered_snippet(&searchable_text, &tokens, 118);
            if centered.is_empty() {
                parent
            } else {
                format!("{parent} · {centered}")
            }
        };

        Ok(SearchResult {
            file_id: row.get(0)?,
            source_type: parse_source_type(&st),
            uri,
            filename: row.get(3)?,
            extension: row.get(4)?,
            match_type,
            snippet,
            modified_at: row.get(5)?,
            score: 0.0,
            matched_alias: None,
        })
    })?;

    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for res in rows.flatten() {
        if seen.insert(res.file_id.clone()) {
            out.push(res);
        }
    }
    Ok(out)
}

fn merge_constraint_candidates(
    conn: &Connection,
    topic_query: &str,
    intent: &QueryIntent,
    merged: &mut HashMap<String, RankedCandidate>,
) {
    if !intent.has_constraints() {
        return;
    }
    if let Ok(scoped_hits) = collect_constrained_fts_candidates(conn, topic_query, intent, 25) {
        let lowered = topic_query.to_ascii_lowercase();
        for (idx, hit) in scoped_hits.into_iter().enumerate() {
            let rank = idx + 1;
            let fname_match = hit.filename.to_ascii_lowercase().contains(&lowered);
            let is_cell = hit.match_type == MatchType::Cell;
            merged
                .entry(hit.file_id.clone())
                .and_modify(|existing| {
                    if existing.fts_rank.is_none_or(|r| rank < r) {
                        existing.fts_rank = Some(rank);
                    }
                    if existing.result.match_type == MatchType::Filename
                        && hit.match_type != MatchType::Filename
                    {
                        existing.result.match_type = hit.match_type;
                        existing.result.snippet = hit.snippet.clone();
                    }
                })
                .or_insert(RankedCandidate {
                    result: hit,
                    fts_rank: Some(rank),
                    vec_rank: None,
                    vec_cos: None,
                    filename_match: fname_match,
                    exact_cell_match: is_cell,
                    phonetic_rescue: false,
                });
        }
    }
    // Only backfill broad metadata hits when the user gave no topic words (pure date/type query).
    // When a specific topic like `"unicorn report pdf"` matched zero text/filenames, return empty
    // ("No results found") instead of dumping unrelated recent PDFs.
    if topic_query.trim().is_empty() {
        if let Ok(meta_hits) = collect_metadata_candidates(conn, intent, 25) {
            for (idx, hit) in meta_hits.into_iter().enumerate() {
                merged
                    .entry(hit.file_id.clone())
                    .or_insert(RankedCandidate {
                        result: hit,
                        fts_rank: Some(40 + idx),
                        vec_rank: None,
                        vec_cos: None,
                        filename_match: false,
                        exact_cell_match: false,
                        phonetic_rescue: false,
                    });
            }
        }
    }
}

fn collect_metadata_candidates(
    conn: &Connection,
    intent: &QueryIntent,
    limit: usize,
) -> Result<Vec<SearchResult>> {
    if !intent.has_constraints() {
        return Ok(Vec::new());
    }

    let mut clauses: Vec<String> = Vec::new();
    let mut args: Vec<Value> = Vec::new();

    if let Some((start, end)) = intent.modified_range {
        args.push(Value::Integer(start));
        let p_start = args.len();
        args.push(Value::Integer(end));
        let p_end = args.len();
        clauses.push(format!("modified_at BETWEEN ?{p_start} AND ?{p_end}"));
    }

    if !intent.extensions.is_empty() {
        let mut placeholders = Vec::with_capacity(intent.extensions.len());
        for ext in &intent.extensions {
            args.push(Value::Text(
                ext.trim_start_matches('.').to_ascii_lowercase(),
            ));
            placeholders.push(format!("?{}", args.len()));
        }
        clauses.push(format!("extension IN ({})", placeholders.join(", ")));
    }

    if let Some(ref folder) = intent.folder_hint {
        let escaped = folder
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        args.push(Value::Text(format!("%/{escaped}/%")));
        let p_sub = args.len();
        args.push(Value::Text(format!("%/{escaped}")));
        let p_end = args.len();
        clauses.push(format!(
            "(REPLACE(LOWER(uri), CHAR(92), '/') LIKE ?{p_sub} ESCAPE '\\' OR REPLACE(LOWER(uri), CHAR(92), '/') LIKE ?{p_end} ESCAPE '\\')"
        ));
    }

    args.push(Value::Integer(limit.clamp(1, 50) as i64));
    let p_lim = args.len();
    let sql = format!(
        "SELECT id, source_type, uri, filename, extension, modified_at
         FROM files
         WHERE {}
         ORDER BY modified_at DESC
         LIMIT ?{p_lim}",
        clauses.join(" AND ")
    );

    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(args), |row| {
        let st: String = row.get(1)?;
        let uri: String = row.get(2)?;
        Ok(SearchResult {
            file_id: row.get(0)?,
            source_type: parse_source_type(&st),
            snippet: short_parent_hint(&uri),
            uri,
            filename: row.get(3)?,
            extension: row.get(4)?,
            match_type: MatchType::Filename,
            modified_at: row.get(5)?,
            score: 0.0,
            matched_alias: None,
        })
    })?;

    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn apply_recency_and_sort(results: &mut [SearchResult], prefer_recent: bool, now_unix: i64) {
    if results.len() > 1 {
        for r in results.iter_mut() {
            let age_days = ((now_unix - r.modified_at).max(0) as f64) / 86_400.0;
            // Mild exponential freshness tie-breaker across all queries + outlier-safe boost when user asks for "last"/"latest".
            r.score += 0.006 * (-age_days / 90.0).exp();
            if prefer_recent {
                r.score += 0.045 * (-age_days / 14.0).exp();
            }
        }
    }
    results.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.modified_at.cmp(&a.modified_at))
    });
}

fn dedupe_results_by_content_hash(conn: &Connection, results: &mut Vec<SearchResult>) {
    if results.len() <= 1 {
        return;
    }
    let placeholders = vec!["?"; results.len()].join(", ");
    let sql = format!("SELECT id, content_hash FROM files WHERE id IN ({placeholders})");
    let mut hash_by_id = std::collections::HashMap::with_capacity(results.len());
    if let Ok(mut stmt) = conn.prepare(&sql) {
        let params = rusqlite::params_from_iter(results.iter().map(|r| r.file_id.as_str()));
        if let Ok(rows) = stmt.query_map(params, |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        }) {
            for row in rows.flatten() {
                if let Some(h) = row.1 {
                    hash_by_id.insert(row.0, h);
                }
            }
        }
    }
    let mut seen_hashes = std::collections::HashSet::with_capacity(results.len());
    results.retain(|res| {
        if let Some(h) = hash_by_id.get(&res.file_id) {
            let trimmed = h.trim();
            if !trimmed.is_empty()
                && !trimmed.starts_with("cloud-stub")
                && !trimmed.starts_with("meta:")
            {
                return seen_hashes.insert(trimmed.to_string());
            }
        }
        true
    });
}

fn compute_metadata_boost(intent: &QueryIntent, res: &SearchResult) -> f64 {
    if !intent.has_constraints() {
        return 0.0;
    }
    let (date_ok, ext_ok, folder_ok) = intent.evaluate(&res.extension, &res.uri, res.modified_at);
    let mut boost = 0.0;
    if date_ok {
        boost += 0.095;
    }
    if ext_ok {
        boost += 0.055;
    }
    if folder_ok {
        boost += 0.045;
    }
    boost
}

fn matches_explicit_constraints(intent: &QueryIntent, res: &SearchResult) -> bool {
    let (date_ok, ext_ok, folder_ok) = intent.evaluate(&res.extension, &res.uri, res.modified_at);
    (intent.modified_range.is_none() || date_ok)
        && (intent.extensions.is_empty() || ext_ok)
        && (intent.folder_hint.is_none() || folder_ok)
}

fn merge_soft_screen_candidates(
    conn: &Connection,
    entities: &[String],
    merged: &mut HashMap<String, RankedCandidate>,
) {
    for ent in entities {
        if let Ok(ent_hits) = collect_fts_candidates(conn, ent, 12) {
            for (fid, mut cand) in ent_hits {
                cand.fts_rank = cand.fts_rank.map(|r| r + 24);
                merged.entry(fid).or_insert(cand);
            }
        }
    }
}

/// Execute sub-2ms FTS5 + metadata search across filenames, text chunks, and structured Excel cells.
pub fn search_fts(conn: &Connection, query: &str, limit: usize) -> Result<Vec<SearchResult>> {
    search_fts_with_options_at(
        conn,
        query,
        limit,
        now_unix_secs(),
        &SearchOptions::default(),
    )
}

/// Deterministic timestamp-injectable version of [`search_fts`] for natural-language date tests.
pub fn search_fts_at(
    conn: &Connection,
    query: &str,
    limit: usize,
    now_unix: i64,
) -> Result<Vec<SearchResult>> {
    search_fts_with_options_at(conn, query, limit, now_unix, &SearchOptions::default())
}

/// FTS5 + metadata + alias + context-aware search honoring sensitive-file guardrails.
pub fn search_fts_with_options(
    conn: &Connection,
    query: &str,
    limit: usize,
    options: &SearchOptions,
) -> Result<Vec<SearchResult>> {
    search_fts_with_options_at(conn, query, limit, now_unix_secs(), options)
}

/// Apply locally learned ASR word/token corrections with zero allocations when empty or unmatched.
fn apply_learned_voice_corrections<'a>(
    conn: &Connection,
    query: &'a str,
) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;

    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Cow::Borrowed("");
    }
    let Ok(mut stmt) = conn.prepare_cached(
        "SELECT heard_norm, target_term
         FROM voice_corrections
         WHERE confirm_count >= 2
         ORDER BY confirm_count DESC, last_used_at DESC
         LIMIT 64",
    ) else {
        return Cow::Borrowed(trimmed);
    };
    let Ok(rows) = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    }) else {
        return Cow::Borrowed(trimmed);
    };
    let mut map: Vec<(String, String)> = Vec::new();
    for pair in rows.flatten() {
        if !map.iter().any(|(h, _)| h == &pair.0) {
            map.push(pair);
        }
    }
    if map.is_empty() {
        return Cow::Borrowed(trimmed);
    }

    let mut changed = false;
    let out_tokens: Vec<String> = trimmed
        .split_whitespace()
        .map(|tok| {
            if tok.starts_with('/') {
                return tok.to_string();
            }
            let leading: String = tok.chars().take_while(|c| !c.is_alphanumeric()).collect();
            let trailing_rev: String = tok
                .chars()
                .rev()
                .take_while(|c| !c.is_alphanumeric())
                .collect();
            let trailing: String = trailing_rev.chars().rev().collect();
            let core_start = leading.len();
            let core_end = tok.len().saturating_sub(trailing.len());
            if core_end <= core_start {
                return tok.to_string();
            }
            let core = &tok[core_start..core_end];
            if let Some((_, target)) = map
                .iter()
                .find(|(heard, _)| core.eq_ignore_ascii_case(heard))
            {
                changed = true;
                format!("{leading}{target}{trailing}")
            } else {
                tok.to_string()
            }
        })
        .collect();

    if changed {
        Cow::Owned(out_tokens.join(" "))
    } else {
        Cow::Borrowed(trimmed)
    }
}

/// Deterministic timestamp-injectable version of [`search_fts_with_options`].
pub fn search_fts_with_options_at(
    conn: &Connection,
    query: &str,
    limit: usize,
    now_unix: i64,
    options: &SearchOptions,
) -> Result<Vec<SearchResult>> {
    let max_results = limit.clamp(1, 50);
    let fetch_cap = if options.sensitive_guardrail {
        (max_results * 3).clamp(32, 120)
    } else {
        max_results
    };
    let trimmed = query.trim();

    if trimmed.is_empty() {
        let mut stmt = conn.prepare(
            "SELECT id, source_type, uri, filename, extension, modified_at FROM files ORDER BY modified_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![fetch_cap as i64], |row| {
            let st: String = row.get(1)?;
            let uri: String = row.get(2)?;
            let parent = short_parent_hint(&uri);
            Ok(SearchResult {
                file_id: row.get(0)?,
                source_type: parse_source_type(&st),
                uri,
                filename: row.get(3)?,
                extension: row.get(4)?,
                match_type: MatchType::Filename,
                snippet: parent,
                modified_at: row.get(5)?,
                score: 1.0,
                matched_alias: None,
            })
        })?;
        let mut list: Vec<SearchResult> = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        if options.sensitive_guardrail {
            filter_sensitive_results(&mut list, &options.custom_blocked_terms);
        }
        apply_context_and_frecency(conn, &mut list, options, now_unix);
        list.sort_by(|a, b| {
            b.modified_at.cmp(&a.modified_at).then_with(|| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        list.truncate(max_results);
        return Ok(list);
    }

    let corrected = apply_learned_voice_corrections(conn, trimmed);
    let cleaned = normalize_search_query(corrected.as_ref());
    let normalized = if cleaned.is_empty() {
        corrected.as_ref()
    } else {
        cleaned.as_str()
    };
    let intent = parse_query_intent(normalized, now_unix);

    // Pure metadata / recency query (`"screenshots from yesterday"`, `"last excel file i edited"`)
    if intent.topic_query.is_empty() && (intent.has_constraints() || intent.prefer_recent) {
        if !intent.has_constraints() && intent.prefer_recent {
            return search_fts_with_options_at(conn, "", max_results, now_unix, options);
        }
        let mut meta_hits = collect_metadata_candidates(conn, &intent, fetch_cap)?;
        if options.sensitive_guardrail {
            filter_sensitive_results(&mut meta_hits, &options.custom_blocked_terms);
        }
        for (idx, hit) in meta_hits.iter_mut().enumerate() {
            hit.score = 1.0 + compute_metadata_boost(&intent, hit) - (idx as f64) * 0.001;
        }
        apply_context_and_frecency(conn, &mut meta_hits, options, now_unix);
        meta_hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.modified_at.cmp(&a.modified_at))
        });
        dedupe_results_by_content_hash(conn, &mut meta_hits);
        meta_hits.truncate(max_results);
        return Ok(meta_hits);
    }

    let search_text = if intent.topic_query.is_empty() {
        normalized
    } else {
        intent.topic_query.as_str()
    };
    let screen_extra = options
        .screen_context
        .as_ref()
        .map(|ctx| screen_context_expansion_terms(search_text, ctx))
        .unwrap_or_default();

    let fts_fetch = if options.sensitive_guardrail { 120 } else { 60 };
    let mut candidates = collect_fts_candidates(conn, search_text, fts_fetch)?;
    merge_constraint_candidates(conn, search_text, &intent, &mut candidates);
    if !screen_extra.is_empty() {
        merge_soft_screen_candidates(conn, &screen_extra, &mut candidates);
    }
    let alias_boosts = collect_alias_candidates(
        conn,
        &trimmed.to_ascii_lowercase(),
        normalized,
        &mut candidates,
    );
    if options.sensitive_guardrail {
        candidates.retain(|_, cand| {
            !is_sensitive_path(
                &cand.result.uri,
                &cand.result.filename,
                &options.custom_blocked_terms,
            )
        });
    }

    let mut results: Vec<SearchResult> = candidates
        .into_values()
        .map(|mut cand| {
            let meta_boost = compute_metadata_boost(&intent, &cand.result);
            let alias_bonus = alias_boosts
                .get(&cand.result.file_id)
                .copied()
                .unwrap_or(0.0);
            cand.result.score = compute_rrf_score(
                cand.fts_rank,
                None,
                cand.filename_match,
                cand.exact_cell_match,
            ) + meta_boost
                + alias_bonus;
            cand.result
        })
        .collect();

    if options.sensitive_guardrail {
        filter_sensitive_results(&mut results, &options.custom_blocked_terms);
    }
    if intent.has_constraints() {
        results.retain(|r| r.matched_alias.is_some() || matches_explicit_constraints(&intent, r));
    }
    apply_context_and_frecency(conn, &mut results, options, now_unix);
    apply_recency_and_sort(&mut results, intent.prefer_recent, now_unix);
    dedupe_results_by_content_hash(conn, &mut results);
    results.truncate(max_results);
    Ok(results)
}

fn format_matched_cell_snippet(row_meta: &str, row_text: &str, tokens: &[&str]) -> (String, bool) {
    let mut best_pair: Option<&str> = None;
    let mut best_hits = 0usize;
    let mut exact_val_match = false;

    for pair in row_text.split(" | ") {
        let lower_pair = pair.to_ascii_lowercase();
        let hits = tokens.iter().filter(|t| lower_pair.contains(*t)).count();
        if hits > best_hits {
            best_hits = hits;
            best_pair = Some(pair);
        }
        if let Some((_, val)) = pair.split_once(": ") {
            let lower_val = val.trim().to_ascii_lowercase();
            if tokens
                .iter()
                .any(|t| lower_val == *t || lower_val.contains(*t))
            {
                exact_val_match = true;
            }
        }
    }

    let snippet = match best_pair {
        Some(pair) => format!("{row_meta} · {pair}"),
        None => row_meta.to_string(),
    };
    (snippet, exact_val_match)
}

fn collect_fts_candidates(
    conn: &Connection,
    trimmed_query: &str,
    raw_limit: usize,
) -> Result<HashMap<String, RankedCandidate>> {
    let cleaned_query = normalize_search_query(trimmed_query);
    let effective_query = if cleaned_query.is_empty() {
        trimmed_query
    } else {
        cleaned_query.as_str()
    };
    let lowered_query = effective_query.to_ascii_lowercase();
    let mut best_by_file: HashMap<String, RankedCandidate> = HashMap::new();

    // 1. Sub-millisecond filename index scan FIRST so typing file names never stalls.
    if !lowered_query.is_empty() {
        let escaped_like = lowered_query
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped_like}%");
        let normalized_spaced_pattern = format!("%{}%", escaped_like.replace([' ', '-', '_'], "%"));
        let mut fname_stmt = conn.prepare(
            "SELECT id, source_type, uri, filename, extension, modified_at
             FROM files
             WHERE LOWER(filename) LIKE ?1 ESCAPE '\\'
                OR REPLACE(REPLACE(LOWER(filename), '_', ' '), '-', ' ') LIKE ?3 ESCAPE '\\'
             ORDER BY (LOWER(filename) = ?2) DESC, modified_at DESC
             LIMIT 20",
        )?;
        let fname_rows = fname_stmt.query_map(
            params![pattern, lowered_query, normalized_spaced_pattern],
            |row| {
                let st: String = row.get(1)?;
                let uri: String = row.get(2)?;
                Ok(SearchResult {
                    file_id: row.get(0)?,
                    source_type: parse_source_type(&st),
                    snippet: short_parent_hint(&uri),
                    uri,
                    filename: row.get(3)?,
                    extension: row.get(4)?,
                    match_type: MatchType::Filename,
                    modified_at: row.get(5)?,
                    score: 0.0,
                    matched_alias: None,
                })
            },
        )?;
        for (idx, row_res) in fname_rows.enumerate() {
            let hit = row_res?;
            let rank = idx + 1;
            best_by_file.insert(
                hit.file_id.clone(),
                RankedCandidate {
                    result: hit,
                    fts_rank: Some(rank),
                    vec_rank: None,
                    vec_cos: None,
                    filename_match: true,
                    exact_cell_match: false,
                    phonetic_rescue: false,
                },
            );
        }
    }

    // 2. Skip expensive 1-character full-text wildcard scans (`"d"*` matches tens of thousands
    // of postings); run FTS5 once at least one token has `>= 2` characters.
    let has_searchable_token = effective_query
        .split(|c: char| !c.is_alphanumeric())
        .any(|t| t.chars().count() >= 2);
    if !has_searchable_token {
        return Ok(best_by_file);
    }

    let fts_query = build_fts_match_query(effective_query);
    if fts_query.is_empty() {
        return Ok(best_by_file);
    }

    let tokens: Vec<&str> = lowered_query.split_whitespace().collect();
    let mut stmt = conn.prepare(
        "SELECT f.id, f.source_type, f.uri, f.filename, f.extension, f.modified_at,
                idx.entity_type, idx.context_meta, idx.searchable_text, bm25(fts_index) AS rank_score
         FROM fts_index idx
         JOIN files f ON f.id = idx.file_id
         WHERE fts_index MATCH ?1
         ORDER BY rank_score ASC
         LIMIT ?2",
    )?;

    let raw_hits = stmt.query_map(params![fts_query, raw_limit as i64], |row| {
        let st: String = row.get(1)?;
        let entity_type: String = row.get(6)?;
        Ok((
            row.get::<_, String>(0)?,
            parse_source_type(&st),
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, i64>(5)?,
            parse_match_type(&entity_type),
            row.get::<_, String>(7)?,
            row.get::<_, String>(8)?,
        ))
    })?;

    for (rank_idx, row_res) in raw_hits.enumerate() {
        let (
            file_id,
            source_type,
            uri,
            filename,
            extension,
            modified_at,
            match_type,
            context_meta,
            searchable_text,
        ) = row_res?;

        let (snippet, exact_cell_match) = if match_type == MatchType::Cell {
            format_matched_cell_snippet(&context_meta, &searchable_text, &tokens)
        } else if match_type == MatchType::Filename {
            (short_parent_hint(&uri), false)
        } else {
            let parent = short_parent_hint(&uri);
            let centered = extract_centered_snippet(&searchable_text, &tokens, 118);
            let ctx = if centered.is_empty() {
                if context_meta.is_empty() {
                    parent
                } else {
                    format!("{parent} · {context_meta}")
                }
            } else {
                format!("{parent} · {centered}")
            };
            (ctx, false)
        };

        let normalized_filename = filename.to_ascii_lowercase().replace(['_', '-'], " ");
        let filename_match = filename.to_ascii_lowercase().contains(&lowered_query)
            || normalized_filename.contains(&lowered_query);
        let rank = rank_idx + 1;

        best_by_file
            .entry(file_id.clone())
            .and_modify(|existing| {
                existing.filename_match |= filename_match;
                existing.exact_cell_match |= exact_cell_match;
                if existing.fts_rank.is_none_or(|r| rank < r) {
                    existing.fts_rank = Some(rank);
                }
                if match_type == MatchType::Cell && existing.result.match_type != MatchType::Cell {
                    existing.result.match_type = match_type;
                    existing.result.snippet = snippet.clone();
                } else if match_type == MatchType::Filename
                    && existing.result.match_type == MatchType::Chunk
                {
                    existing.result.match_type = MatchType::Filename;
                    existing.result.snippet = snippet.clone();
                }
            })
            .or_insert(RankedCandidate {
                result: SearchResult {
                    file_id,
                    filename,
                    extension,
                    uri,
                    source_type,
                    match_type,
                    snippet,
                    modified_at,
                    score: 0.0,
                    matched_alias: None,
                },
                fts_rank: Some(rank),
                vec_rank: None,
                vec_cos: None,
                filename_match,
                exact_cell_match,
                phonetic_rescue: false,
            });
    }

    // 3. Fast sub-millisecond Jaro-Winkler, compound-split, ancestor-folder, and phonetic recovery
    // when exact/FTS hits lack a direct filename or cell hit.
    let has_direct_hit = best_by_file
        .values()
        .any(|c| c.exact_cell_match || c.filename_match);
    if !has_direct_hit && best_by_file.len() < 8 && effective_query.chars().count() >= 4 {
        // Strip unknown bogus ASR-garbled extension (e.g. `Guardrails.nd`) before building tokens.
        let fuzzy_base = match lowered_query.rsplit_once('.') {
            Some((stem, ext)) if !ext.is_empty() && !is_known_extension(ext) && stem.len() >= 3 => {
                stem
            }
            _ => lowered_query.as_str(),
        };
        let q_tokens: Vec<&str> = fuzzy_base
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.chars().count() >= 3 && t.chars().any(|c| c.is_ascii_alphabetic()))
            .collect();
        let path_tokens: Vec<&str> = lowered_query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| t.chars().count() >= 2)
            .collect();
        let check_path_multi = (2..=5).contains(&path_tokens.len());
        let q_joined_raw: String = fuzzy_base
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let q_joined = strip_spoken_media_suffix(&q_joined_raw).to_string();
        let allow_phonetic =
            !q_tokens.is_empty() && q_tokens.len() <= 3 && (5..=24).contains(&q_joined.len());
        let q_phonetic = if allow_phonetic {
            phonetic_skeleton(&q_joined)
        } else {
            String::new()
        };

        if !q_tokens.is_empty() || check_path_multi {
            let mut fuzzy_stmt = conn.prepare_cached(
                "SELECT id, filename, uri
                 FROM files
                 ORDER BY modified_at DESC
                 LIMIT 50000",
            )?;
            let mut rows = fuzzy_stmt.query([])?;
            let mut scratch = String::with_capacity(96);
            let mut uri_scratch = String::with_capacity(160);
            let mut candidate_ids: Vec<(f64, String, bool)> = Vec::new();
            let mut phonetic_ids: Vec<(f64, String, bool)> = Vec::new();
            while let Some(row) = rows.next()? {
                let id_ref = row.get_ref(0)?.as_str().unwrap_or("");
                if best_by_file.contains_key(id_ref) {
                    continue;
                }
                let fname_ref = row.get_ref(1)?.as_str().unwrap_or("");
                let sim = if !q_tokens.is_empty() {
                    best_fuzzy_filename_similarity(
                        &q_tokens,
                        &q_joined_raw,
                        fname_ref,
                        &mut scratch,
                    )
                } else {
                    0.0
                };
                if sim >= 0.84 {
                    candidate_ids.push((sim, id_ref.to_string(), false));
                    continue;
                }
                if check_path_multi {
                    let uri_ref = row.get_ref(2)?.as_str().unwrap_or("");
                    uri_scratch.clear();
                    uri_scratch.push_str(uri_ref);
                    uri_scratch.make_ascii_lowercase();
                    if path_tokens.iter().all(|tok| uri_scratch.contains(tok)) {
                        candidate_ids.push((0.95, id_ref.to_string(), false));
                        continue;
                    }
                }
                if allow_phonetic && candidate_ids.is_empty() && q_phonetic.len() >= 2 {
                    let f_joined: String = scratch
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .collect();
                    if !f_joined.is_empty()
                        && (f_joined.len() as isize - q_joined.len() as isize).abs() <= 4
                    {
                        let f_phon = phonetic_skeleton(&f_joined);
                        if f_phon.len() >= 2 && f_phon.as_bytes()[0] == q_phonetic.as_bytes()[0] {
                            let p_sim = strsim::jaro_winkler(&q_phonetic, &f_phon);
                            if p_sim >= 0.74 {
                                phonetic_ids.push((p_sim, id_ref.to_string(), true));
                            }
                        }
                    }
                }
            }
            if candidate_ids.is_empty() && !phonetic_ids.is_empty() {
                candidate_ids = phonetic_ids;
            }
            candidate_ids
                .sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut hydrate_stmt = conn.prepare_cached(
                "SELECT source_type, uri, filename, extension, modified_at
                 FROM files
                 WHERE id = ?1",
            )?;
            for (idx, (sim, file_id, is_phonetic)) in candidate_ids.into_iter().take(6).enumerate()
            {
                if let Ok((source_type, uri, filename, extension, modified_at)) = hydrate_stmt
                    .query_row(params![&file_id], |row| {
                        let st: String = row.get(0)?;
                        Ok((
                            parse_source_type(&st),
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, i64>(4)?,
                        ))
                    })
                {
                    let hit = SearchResult {
                        file_id: file_id.clone(),
                        filename,
                        extension,
                        snippet: short_parent_hint(&uri),
                        uri,
                        source_type,
                        match_type: MatchType::Filename,
                        modified_at,
                        score: sim,
                        matched_alias: None,
                    };
                    best_by_file.insert(
                        file_id,
                        RankedCandidate {
                            result: hit,
                            fts_rank: Some(if is_phonetic { 12 + idx } else { 25 + idx }),
                            vec_rank: None,
                            vec_cos: None,
                            filename_match: !is_phonetic && sim >= 0.92,
                            exact_cell_match: false,
                            phonetic_rescue: is_phonetic,
                        },
                    );
                }
            }
        }
    }

    // 4. Cross-chunk multi-word rescue (runs only when exact FTS + fuzzy filename/folder hits are empty
    // so multi-page queries match across different pages via native SQLite INTERSECT in sub-0.2ms).
    let cross_tokens: Vec<&str> = lowered_query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| {
            t.chars().count() >= 3
                && !matches!(
                    *t,
                    "the"
                        | "and"
                        | "for"
                        | "with"
                        | "from"
                        | "that"
                        | "this"
                        | "who"
                        | "what"
                        | "when"
                        | "where"
                        | "how"
                        | "our"
                        | "was"
                        | "are"
                        | "have"
                        | "has"
                )
        })
        .take(4)
        .collect();
    if (2..=4).contains(&cross_tokens.len()) && best_by_file.is_empty() {
        let intersect_sql = (1..=cross_tokens.len())
            .map(|i| format!("SELECT DISTINCT file_id FROM fts_index WHERE fts_index MATCH ?{i}"))
            .collect::<Vec<_>>()
            .join(" INTERSECT ");
        let bounded_sql = format!("{intersect_sql} LIMIT 12");
        let fts_terms: Vec<Value> = cross_tokens
            .iter()
            .map(|t| Value::Text(format!("\"{}\"*", t.replace('"', "\"\""))))
            .collect();
        if let Ok(mut stmt_cross) = conn.prepare(&bounded_sql) {
            if let Ok(fid_rows) = stmt_cross
                .query_map(rusqlite::params_from_iter(fts_terms), |row| {
                    row.get::<_, String>(0)
                })
            {
                let matched_fids: Vec<String> = fid_rows.flatten().collect();
                if !matched_fids.is_empty() {
                    if let Ok(mut hyd) = conn.prepare_cached(
                        "SELECT f.source_type, f.uri, f.filename, f.extension, f.modified_at,
                                (SELECT searchable_text FROM fts_index WHERE rowid = (SELECT fts_rowid FROM fts_refs WHERE file_id = f.id AND entity_type = 'chunk' LIMIT 1))
                         FROM files f
                         WHERE f.id = ?1",
                    ) {
                        for (rank_idx, fid) in matched_fids.into_iter().enumerate() {
                            if let Ok((st, uri, fname, ext, mtime, sample_chunk)) =
                                hyd.query_row(params![&fid], |row| {
                                    let s: String = row.get(0)?;
                                    Ok((
                                        parse_source_type(&s),
                                        row.get::<_, String>(1)?,
                                        row.get::<_, String>(2)?,
                                        row.get::<_, String>(3)?,
                                        row.get::<_, i64>(4)?,
                                        row.get::<_, Option<String>>(5)?,
                                    ))
                                })
                            {
                                let parent = short_parent_hint(&uri);
                                let snippet = sample_chunk
                                    .as_deref()
                                    .map(|c| extract_centered_snippet(c, &cross_tokens, 118))
                                    .filter(|s| !s.is_empty())
                                    .map_or_else(
                                        || parent.clone(),
                                        |c| format!("{parent} · {c}"),
                                    );
                                let mt = if sample_chunk.is_some() {
                                    MatchType::Chunk
                                } else {
                                    MatchType::Filename
                                };
                                best_by_file.insert(
                                    fid.clone(),
                                    RankedCandidate {
                                        result: SearchResult {
                                            file_id: fid,
                                            filename: fname,
                                            extension: ext,
                                            uri,
                                            source_type: st,
                                            match_type: mt,
                                            snippet,
                                            modified_at: mtime,
                                            score: 0.0,
                                            matched_alias: None,
                                        },
                                        fts_rank: Some(4 + rank_idx),
                                        vec_rank: None,
                                        vec_cos: None,
                                        filename_match: false,
                                        exact_cell_match: false,
                                        phonetic_rescue: false,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(best_by_file)
}

/// Query top-K vector hits from `sqlite-vec`, over-fetching chunks without join overhead
/// and hydrating file/snippet metadata only for winning unique files.
pub fn search_vec(
    conn: &Connection,
    query_embedding: &[f32],
    limit: usize,
) -> Result<Vec<SearchResult>> {
    search_vec_with_tokens(conn, query_embedding, &[], limit)
}

/// Vector KNN lookup that centers returned snippets around matching query terms when present.
pub fn search_vec_with_tokens(
    conn: &Connection,
    query_embedding: &[f32],
    query_tokens: &[&str],
    limit: usize,
) -> Result<Vec<SearchResult>> {
    search_vec_with_options(
        conn,
        query_embedding,
        query_tokens,
        limit,
        &SearchOptions {
            sensitive_guardrail: false,
            ..Default::default()
        },
    )
}

fn search_vec_with_options(
    conn: &Connection,
    query_embedding: &[f32],
    query_tokens: &[&str],
    limit: usize,
    options: &SearchOptions,
) -> Result<Vec<SearchResult>> {
    let fetch_k = (limit.max(1) * 5).clamp(48, 120);
    let mut vec_stmt = conn.prepare_cached(
        "SELECT chunk_id, file_id, distance
         FROM vec_chunks
         WHERE embedding MATCH ?1 AND k = ?2
         ORDER BY distance ASC",
    )?;

    let rows = vec_stmt.query_map(params![query_embedding.as_bytes(), fetch_k as i64], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, f64>(2)?,
        ))
    })?;

    // Aggregate top-2 chunk similarities per file (`best + 0.12 * second_best`)
    let mut per_file: HashMap<String, (f64, f64, i64)> = HashMap::new();
    for row in rows {
        let (chunk_id, file_id, distance) = row?;
        // Exact cosine similarity on L2-normalized vectors: cos = 1 - d^2 / 2
        let cos = (1.0 - 0.5 * distance * distance).clamp(-1.0, 1.0);
        if cos < 0.55 {
            continue;
        }
        per_file
            .entry(file_id)
            .and_modify(|(best, second, best_cid)| {
                if cos > *best {
                    *second = *best;
                    *best = cos;
                    *best_cid = chunk_id;
                } else if cos > *second {
                    *second = cos;
                }
            })
            .or_insert((cos, 0.0, chunk_id));
    }

    let mut ranked: Vec<(String, i64, f64)> = per_file
        .into_iter()
        .map(|(fid, (best, second, cid))| (fid, cid, (best + 0.12 * second.max(0.0)).min(1.2)))
        .collect();
    ranked.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

    let mut detail_stmt = conn.prepare_cached(
        "SELECT f.source_type, f.uri, f.filename, f.extension, f.modified_at, c.content
         FROM files f
         JOIN chunks c ON c.id = ?2
         WHERE f.id = ?1",
    )?;

    let mut results = Vec::with_capacity(limit.min(ranked.len()));
    for (file_id, chunk_id, score) in ranked {
        let mut details = detail_stmt.query_map(params![file_id, chunk_id], |row| {
            let st: String = row.get(0)?;
            let uri: String = row.get(1)?;
            let filename: String = row.get(2)?;
            let content: String = row.get(5)?;
            let preview = extract_centered_snippet(&content, query_tokens, 118);
            let snippet = format!("{} · {preview}", short_parent_hint(&uri));
            Ok(SearchResult {
                file_id: file_id.clone(),
                source_type: parse_source_type(&st),
                uri,
                filename,
                extension: row.get(3)?,
                match_type: MatchType::Semantic,
                snippet,
                modified_at: row.get(4)?,
                score,
                matched_alias: None,
            })
        })?;
        if let Some(res_row) = details.next() {
            let res = res_row?;
            if options.sensitive_guardrail
                && is_sensitive_path(&res.uri, &res.filename, &options.custom_blocked_terms)
            {
                continue;
            }
            results.push(res);
            if results.len() >= limit {
                break;
            }
        }
    }

    Ok(results)
}

/// Hybrid FTS5 + `sqlite-vec` + Metadata search using Reciprocal Rank Fusion (`docs/CONTRACTS.md`).
pub fn search_hybrid(
    conn: &Connection,
    query: &str,
    mode: SearchMode,
    embedder: Option<&EmbeddingEngine>,
    limit: usize,
) -> Result<Vec<SearchResult>> {
    search_hybrid_with_options_at(
        conn,
        query,
        mode,
        embedder,
        limit,
        now_unix_secs(),
        &SearchOptions::default(),
    )
}

/// Deterministic timestamp-injectable version of [`search_hybrid`].
pub fn search_hybrid_at(
    conn: &Connection,
    query: &str,
    mode: SearchMode,
    embedder: Option<&EmbeddingEngine>,
    limit: usize,
    now_unix: i64,
) -> Result<Vec<SearchResult>> {
    search_hybrid_with_options_at(
        conn,
        query,
        mode,
        embedder,
        limit,
        now_unix,
        &SearchOptions::default(),
    )
}

/// Context-aware & guardrail-enforced hybrid search entrypoint used by the desktop overlay & MCP.
pub fn search_hybrid_with_options(
    conn: &Connection,
    query: &str,
    mode: SearchMode,
    embedder: Option<&EmbeddingEngine>,
    limit: usize,
    options: &SearchOptions,
) -> Result<Vec<SearchResult>> {
    search_hybrid_with_options_at(conn, query, mode, embedder, limit, now_unix_secs(), options)
}

/// Deterministic timestamp-injectable version of [`search_hybrid_with_options`].
pub fn search_hybrid_with_options_at(
    conn: &Connection,
    query: &str,
    mode: SearchMode,
    embedder: Option<&EmbeddingEngine>,
    limit: usize,
    now_unix: i64,
    options: &SearchOptions,
) -> Result<Vec<SearchResult>> {
    let max_results = limit.clamp(1, 50);
    let trimmed = query.trim();

    if trimmed.is_empty() || mode == SearchMode::Exact {
        return search_fts_with_options_at(conn, trimmed, max_results, now_unix, options);
    }

    let corrected = apply_learned_voice_corrections(conn, trimmed);
    let clean_query = normalize_search_query(corrected.as_ref());
    let normalized_query = if clean_query.is_empty() {
        corrected.as_ref()
    } else {
        clean_query.as_str()
    };
    let intent = parse_query_intent(normalized_query, now_unix);

    // Pure metadata / recency query (`"screenshots from yesterday"`, `"last excel file i edited"`)
    if intent.topic_query.is_empty() && (intent.has_constraints() || intent.prefer_recent) {
        return search_fts_with_options_at(conn, trimmed, max_results, now_unix, options);
    }

    let effective_query = if intent.topic_query.is_empty() {
        normalized_query
    } else {
        intent.topic_query.as_str()
    };
    let screen_extra = options
        .screen_context
        .as_ref()
        .map(|ctx| screen_context_expansion_terms(effective_query, ctx))
        .unwrap_or_default();

    struct SearchActiveGuard<'a>(Option<&'a EmbeddingEngine>);
    impl Drop for SearchActiveGuard<'_> {
        fn drop(&mut self) {
            if let Some(eng) = self.0 {
                eng.set_search_active(false);
            }
        }
    }
    let _active_guard = embedder.map(|eng| {
        eng.set_search_active(true);
        SearchActiveGuard(Some(eng))
    });

    let fts_fetch = if options.sensitive_guardrail { 100 } else { 50 };
    let mut merged: HashMap<String, RankedCandidate> = if mode == SearchMode::Hybrid {
        collect_fts_candidates(conn, effective_query, fts_fetch)?
    } else {
        HashMap::new()
    };

    merge_constraint_candidates(conn, effective_query, &intent, &mut merged);
    if !screen_extra.is_empty() {
        merge_soft_screen_candidates(conn, &screen_extra, &mut merged);
    }
    let alias_boosts = collect_alias_candidates(
        conn,
        &trimmed.to_ascii_lowercase(),
        normalized_query,
        &mut merged,
    );

    let looks_like_exact_filename = effective_query.contains('.')
        && !effective_query.contains(' ')
        && effective_query
            .rsplit('.')
            .next()
            .is_some_and(is_known_extension);

    let lowered = effective_query.to_ascii_lowercase();
    let topic_tokens: Vec<&str> = lowered.split_whitespace().collect();
    if !looks_like_exact_filename || merged.is_empty() {
        if let Some(engine) = embedder.filter(|e| e.is_available()) {
            let vec_fetch = if options.sensitive_guardrail { 50 } else { 25 };
            if let Ok(query_vec) = engine.embed_query(effective_query) {
                if let Ok(vec_hits) =
                    search_vec_with_options(conn, &query_vec, &topic_tokens, vec_fetch, options)
                {
                    for (idx, hit) in vec_hits.into_iter().enumerate() {
                        let cos_score = hit.score;
                        // For extension-shaped queries with no FTS hit, require strong semantic confidence.
                        if looks_like_exact_filename && cos_score < 0.63 {
                            continue;
                        }
                        let rank = idx + 1;
                        let fname_match = hit.filename.to_ascii_lowercase().contains(&lowered);
                        merged
                            .entry(hit.file_id.clone())
                            .and_modify(|existing| {
                                if existing.vec_rank.is_none() {
                                    existing.vec_rank = Some(rank);
                                }
                                existing.vec_cos = Some(
                                    existing
                                        .vec_cos
                                        .map_or(cos_score, |prev| prev.max(cos_score)),
                                );
                                existing.filename_match |= fname_match;
                            })
                            .or_insert(RankedCandidate {
                                result: hit,
                                fts_rank: None,
                                vec_rank: Some(rank),
                                vec_cos: Some(cos_score),
                                filename_match: fname_match,
                                exact_cell_match: false,
                                phonetic_rescue: false,
                            });
                    }
                }
            }
        }
    }

    if merged.is_empty() && mode == SearchMode::Semantic {
        // Graceful fallback to FTS5 if semantic models are still downloading.
        return search_fts_with_options_at(conn, trimmed, max_results, now_unix, options);
    }

    let mut results: Vec<SearchResult> = merged
        .into_values()
        .filter(|cand| {
            // Keep all keyword, exact cell, filename, phonetic, alias, or constraint-matched candidates.
            if cand.fts_rank.is_some()
                || cand.filename_match
                || cand.exact_cell_match
                || cand.phonetic_rescue
                || cand.result.matched_alias.is_some()
            {
                return true;
            }
            // For pure vector hits with zero keyword/FTS overlap, require confident semantic similarity
            // so nonsensical or missing-file queries cleanly show "No results found".
            let cos = cand.vec_cos.unwrap_or(0.0);
            let token_cov =
                query_token_coverage(&lowered, &cand.result.filename, &cand.result.snippet);
            cos >= 0.60 || (cos >= 0.55 && token_cov > 0.0)
        })
        .map(|mut cand| {
            let base_rrf = compute_rrf_score(
                cand.fts_rank,
                cand.vec_rank,
                cand.filename_match,
                cand.exact_cell_match,
            );
            let cos_boost = cand.vec_cos.map_or(0.0, |c| (c - 0.45).max(0.0) * 0.08);
            let overlap_boost =
                query_token_coverage(&lowered, &cand.result.filename, &cand.result.snippet) * 0.025;
            let phonetic_boost = if cand.phonetic_rescue { 0.022 } else { 0.0 };
            let meta_boost = compute_metadata_boost(&intent, &cand.result);
            let alias_bonus = alias_boosts
                .get(&cand.result.file_id)
                .copied()
                .unwrap_or(0.0);
            cand.result.score =
                base_rrf + cos_boost + overlap_boost + phonetic_boost + meta_boost + alias_bonus;
            cand.result
        })
        .collect();

    if options.sensitive_guardrail {
        filter_sensitive_results(&mut results, &options.custom_blocked_terms);
    }
    if intent.has_constraints() {
        results.retain(|r| r.matched_alias.is_some() || matches_explicit_constraints(&intent, r));
    }
    apply_context_and_frecency(conn, &mut results, options, now_unix);
    apply_recency_and_sort(&mut results, intent.prefer_recent, now_unix);
    dedupe_results_by_content_hash(conn, &mut results);
    results.truncate(max_results);
    Ok(results)
}

fn collect_alias_candidates(
    conn: &Connection,
    raw_lower: &str,
    cleaned: &str,
    merged: &mut HashMap<String, RankedCandidate>,
) -> HashMap<String, f64> {
    let mut boosts = HashMap::new();
    let cleaned_lower = cleaned.trim().to_ascii_lowercase();
    let Ok(mut stmt) = conn.prepare_cached(
        "SELECT a.file_id, a.alias, a.alias_norm, f.source_type, f.uri, f.filename, f.extension, f.modified_at
         FROM file_aliases a
         JOIN files f ON f.id = a.file_id",
    ) else {
        return boosts;
    };

    let Ok(rows) = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, i64>(7)?,
        ))
    }) else {
        return boosts;
    };

    for row in rows.flatten() {
        let (file_id, alias, alias_norm, st, uri, filename, extension, modified_at) = row;
        let strength = alias_match_strength(raw_lower, &alias_norm)
            .max(alias_match_strength(&cleaned_lower, &alias_norm));
        if strength <= 0.05 {
            continue;
        }
        boosts
            .entry(file_id.clone())
            .and_modify(|prev: &mut f64| *prev = prev.max(strength))
            .or_insert(strength);

        let parent = short_parent_hint(&uri);
        merged
            .entry(file_id.clone())
            .and_modify(|cand| {
                cand.filename_match = true;
                cand.result.matched_alias = Some(alias.clone());
                if cand.result.match_type != MatchType::Cell {
                    cand.result.snippet = format!("Alias · \"{alias}\" · {parent}");
                }
            })
            .or_insert(RankedCandidate {
                result: SearchResult {
                    file_id,
                    filename,
                    extension,
                    uri,
                    source_type: parse_source_type(&st),
                    match_type: MatchType::Filename,
                    snippet: format!("Alias · \"{alias}\" · {parent}"),
                    modified_at,
                    score: strength,
                    matched_alias: Some(alias),
                },
                fts_rank: Some(1),
                vec_rank: None,
                vec_cos: None,
                filename_match: true,
                exact_cell_match: false,
                phonetic_rescue: false,
            });
    }

    // Also blend silently auto-learned `(query_norm -> chosen_file)` dictionary associations.
    if let Ok(mut learned_stmt) = conn.prepare_cached(
        "SELECT l.file_id, l.query_norm, l.confirm_count, l.skip_count, f.source_type, f.uri, f.filename, f.extension, f.modified_at
         FROM learned_query_aliases l
         JOIN files f ON f.id = l.file_id",
    ) {
        if let Ok(rows) = learned_stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, i64>(8)?,
            ))
        }) {
            for row in rows.flatten() {
                let (
                    file_id,
                    query_norm,
                    confirm_count,
                    skip_count,
                    st,
                    uri,
                    filename,
                    extension,
                    modified_at,
                ) = row;
                if skip_count > confirm_count + 1 {
                    continue;
                }
                let base_strength = alias_match_strength(raw_lower, &query_norm)
                    .max(alias_match_strength(&cleaned_lower, &query_norm));
                if base_strength <= 0.08 {
                    continue;
                }
                let net_confirms = (confirm_count - (skip_count / 2)).clamp(1, 10);
                let skip_penalty = (skip_count.clamp(0, 6) as f64) * 0.045;
                let learned_bonus =
                    (base_strength * 0.72 + (net_confirms as f64) * 0.012 - skip_penalty).max(0.05);
                if learned_bonus <= 0.14 {
                    continue;
                }
                boosts
                    .entry(file_id.clone())
                    .and_modify(|prev: &mut f64| *prev = prev.max(learned_bonus))
                    .or_insert(learned_bonus);

                let parent = short_parent_hint(&uri);
                merged
                    .entry(file_id.clone())
                    .and_modify(|cand| {
                        if cand.result.matched_alias.is_none() {
                            cand.result.matched_alias = Some(format!("{query_norm} (learned)"));
                        }
                    })
                    .or_insert(RankedCandidate {
                        result: SearchResult {
                            file_id,
                            filename,
                            extension,
                            uri,
                            source_type: parse_source_type(&st),
                            match_type: MatchType::Filename,
                            snippet: format!("Learned · \"{query_norm}\" · {parent}"),
                            modified_at,
                            score: learned_bonus,
                            matched_alias: Some(format!("{query_norm} (learned)")),
                        },
                        fts_rank: Some(2),
                        vec_rank: None,
                        vec_cos: None,
                        filename_match: true,
                        exact_cell_match: false,
                        phonetic_rescue: false,
                    });
            }
        }
    }

    boosts
}

fn apply_context_and_frecency(
    conn: &Connection,
    results: &mut [SearchResult],
    options: &SearchOptions,
    now_unix: i64,
) {
    if results.is_empty() {
        return;
    }

    // Batch-load usage counts strictly for the matched candidate file_ids (never scan full table).
    let mut usage_map: HashMap<String, (i64, i64)> = HashMap::with_capacity(results.len());
    let placeholders: String = (1..=results.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let usage_sql = format!(
        "SELECT file_id, select_count, last_selected_at FROM file_usage WHERE file_id IN ({placeholders})"
    );
    if let Ok(mut stmt) = conn.prepare_cached(&usage_sql) {
        let id_vals: Vec<Value> = results
            .iter()
            .map(|r| Value::Text(r.file_id.clone()))
            .collect();
        if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(id_vals), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        }) {
            for (fid, cnt, ts) in rows.flatten() {
                usage_map.insert(fid, (cnt, ts));
            }
        }
    }

    for res in results.iter_mut() {
        let ctx_boost =
            context_app_boost(options.target_app.as_deref(), &res.extension, &res.filename);
        let screen_boost =
            screen_context_boost(options.screen_context.as_ref(), &res.filename, &res.snippet);
        let frecency_boost = usage_map
            .get(&res.file_id)
            .map(|&(cnt, last_ts)| compute_frecency_boost(cnt, last_ts, now_unix))
            .unwrap_or(0.0);
        res.score += ctx_boost + screen_boost + frecency_boost;
    }
}

/// Returns how many sensitive-vault matches were excluded by the active guardrail for transparency.
pub fn count_hidden_sensitive_matches(
    conn: &Connection,
    query: &str,
    options: &SearchOptions,
) -> usize {
    if !options.sensitive_guardrail {
        return 0;
    }
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let mut unrestricted_opts = options.clone();
    unrestricted_opts.sensitive_guardrail = false;
    search_fts_with_options(conn, trimmed, 10, &unrestricted_opts)
        .map(|hits| {
            hits.into_iter()
                .filter(|r| is_sensitive_path(&r.uri, &r.filename, &options.custom_blocked_terms))
                .count()
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Database, FileMetadata};
    use crate::parsers::{ParsedDocument, TabularCell};
    use std::time::Instant;

    #[test]
    fn rrf_prioritizes_exact_cell_and_dual_hits() {
        let dual_hit = compute_rrf_score(Some(1), Some(2), false, false);
        let single_hit = compute_rrf_score(Some(1), None, false, false);
        let cell_hit = compute_rrf_score(Some(1), None, false, true);

        assert!(dual_hit > single_hit);
        assert!(cell_hit > dual_hit);
    }

    #[test]
    fn benchmark_1000x20_excel_cell_lookup_under_5ms() {
        let mut db = Database::open_in_memory().expect("open db");
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/tmp/Q4_Vendor_Ledger.xlsx".to_string(),
            filename: "Q4_Vendor_Ledger.xlsx".to_string(),
            extension: "xlsx".to_string(),
            size_bytes: 256_000,
            modified_at: 1_700_000_000,
            content_hash: Some("hash".to_string()),
            local_cache_path: None,
        };

        let mut cells = Vec::with_capacity(20_000);
        for row in 1..=1_000 {
            for col in 1..=20 {
                let value = if row == 412 && col == 3 {
                    "8849".to_string()
                } else {
                    format!("VAL_{row}_{col}")
                };
                cells.push(TabularCell {
                    sheet_name: "Sheet1".to_string(),
                    row_index: row,
                    col_header: if col == 3 {
                        "Invoice_ID".to_string()
                    } else {
                        format!("Col_{col}")
                    },
                    cell_value: value,
                });
            }
        }

        let doc = ParsedDocument {
            chunks: vec![
                "Spreadsheet sheet 'Sheet1' columns: Col_1, Col_2, Invoice_ID".to_string(),
            ],
            tabular_cells: cells,
            warnings: vec![],
        };
        db.upsert_indexed_file(&meta, &doc)
            .expect("index 20k cells");

        let _ = search_fts(db.conn(), "VAL_1_1", 5).expect("warmup");
        let started = Instant::now();
        let hits = search_fts(db.conn(), "8849", 5).expect("search cell");
        let elapsed = started.elapsed();

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].match_type, MatchType::Cell);
        assert_eq!(hits[0].snippet, "Sheet1 · Row 412 · Invoice_ID: 8849");
        assert!(
            elapsed.as_millis() < 5,
            "expected <5ms 1000x20 Excel lookup, took {:?}",
            elapsed
        );
    }

    #[test]
    fn benchmark_sqlite_vec_384d_lookup_under_25ms() {
        let mut db = Database::open_in_memory().expect("open db");
        let mut target_vec = vec![0.0_f32; 384];
        target_vec[0] = 1.0;

        for i in 0..500 {
            let meta = FileMetadata {
                source_type: SourceType::Local,
                external_id: None,
                uri: format!("/tmp/doc_{i}.txt"),
                filename: format!("doc_{i}.txt"),
                extension: "txt".to_string(),
                size_bytes: 128,
                modified_at: 1_700_000_000 + i as i64,
                content_hash: None,
                local_cache_path: None,
            };
            let doc = ParsedDocument {
                chunks: vec![format!("Document chunk content number {i}")],
                tabular_cells: vec![],
                warnings: vec![],
            };
            db.upsert_indexed_file(&meta, &doc).expect("upsert");
        }

        for (chunk_id, file_id, _) in db.unembedded_chunks(600).expect("unembedded") {
            let mut v = vec![0.0_f32; 384];
            if chunk_id == 42 {
                v[0] = 1.0;
            } else {
                v[1] = 1.0;
            }
            db.insert_chunk_embedding(chunk_id, &file_id, &v)
                .expect("insert vec");
        }

        let started = Instant::now();
        let hits = search_vec(db.conn(), &target_vec, 20).expect("vec search");
        let elapsed = started.elapsed();

        assert!(!hits.is_empty());
        assert_eq!(hits[0].match_type, MatchType::Semantic);
        assert!(
            elapsed.as_millis() < 25,
            "expected <25ms sqlite-vec query, took {:?}",
            elapsed
        );
    }

    #[test]
    fn underscore_filename_matches_without_unrelated_noise() {
        let mut db = Database::open_in_memory().expect("open db");
        let target = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/test/Filo/design_fundamentals.md".to_string(),
            filename: "design_fundamentals.md".to_string(),
            extension: "md".to_string(),
            size_bytes: 2048,
            modified_at: 1_700_000_200,
            content_hash: Some("abc".to_string()),
            local_cache_path: None,
        };
        let noise = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/test/Desktop/review.json".to_string(),
            filename: "review.json".to_string(),
            extension: "json".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_100,
            content_hash: Some("def".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(
            &target,
            &ParsedDocument {
                chunks: vec!["Wispr Flow and Granola craft rules".to_string()],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .expect("upsert target");
        db.upsert_indexed_file(
            &noise,
            &ParsedDocument {
                chunks: vec![r#"{"bbox": [5, 8, 187, 199]}"#.to_string()],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .expect("upsert noise");

        let hits = search_fts(db.conn(), "design_fundamentals.md", 5).expect("search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].filename, "design_fundamentals.md");
        assert_eq!(hits[0].snippet, "test/Filo");

        // Space-separated query also matches underscored filename cleanly.
        let space_hits = search_fts(db.conn(), "design fundamentals", 5).expect("spaced search");
        assert_eq!(space_hits.len(), 1);
        assert_eq!(space_hits[0].filename, "design_fundamentals.md");
    }

    #[test]
    fn admits_broad_semantic_paraphrase_and_filters_json_blob_chunks() {
        let mut db = Database::open_in_memory().expect("open db");
        let target = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/test/Documents/tax_summary.pdf".to_string(),
            filename: "tax_summary.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 2048,
            modified_at: 1_700_000_200,
            content_hash: Some("abc".to_string()),
            local_cache_path: None,
        };
        let blob = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/test/Desktop/bbox.json".to_string(),
            filename: "bbox.json".to_string(),
            extension: "json".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_100,
            content_hash: Some("def".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(
            &target,
            &ParsedDocument {
                chunks: vec!["Annual quarterly payroll deduction worksheet".to_string()],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .expect("upsert target");
        db.upsert_indexed_file(
            &blob,
            &ParsedDocument {
                chunks: vec![r#"{"bbox": [5, 8, 187, 199], "w": 42}"#.to_string()],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .expect("upsert blob");

        let pending = db.unembedded_chunks(10).expect("pending");
        assert_eq!(pending.len(), 1);
        assert_eq!(
            pending[0].1,
            db.get_file_by_id(&pending[0].1).unwrap().unwrap().id
        );

        // Simulate a real bge-small paraphrase hit at cosine ~0.62 (L2 distance ~0.87).
        let mut emb = vec![0.0_f32; 384];
        emb[0] = 0.62;
        emb[1] = (1.0_f32 - 0.62 * 0.62).sqrt();
        db.insert_chunk_embedding(pending[0].0, &pending[0].1, &emb)
            .expect("insert vec");

        let mut qvec = vec![0.0_f32; 384];
        qvec[0] = 1.0;
        let hits = search_vec(db.conn(), &qvec, 5).expect("search vec");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].filename, "tax_summary.pdf");
    }

    #[test]
    fn fuzzy_typo_recovery_and_multi_chunk_diversity() {
        let mut db = Database::open_in_memory().expect("open db");
        let typo_target = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/test/Documents/Signed_Vendor_Agreement.pdf".to_string(),
            filename: "Signed_Vendor_Agreement.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 2048,
            modified_at: 1_700_000_200,
            content_hash: Some("abc".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(
            &typo_target,
            &ParsedDocument {
                chunks: vec!["Northwind contract".to_string()],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .expect("upsert typo target");

        let hits = search_fts(db.conn(), "vendr agrement", 5).expect("fuzzy search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].filename, "Signed_Vendor_Agreement.pdf");

        // Long 40-chunk doc should not starve a second matching file out of search_vec.
        let long_doc = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/test/Documents/Huge_Report.pdf".to_string(),
            filename: "Huge_Report.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 80_000,
            modified_at: 1_700_000_100,
            content_hash: Some("def".to_string()),
            local_cache_path: None,
        };
        let chunks: Vec<String> = (0..40)
            .map(|i| format!("Verbose quarterly financial addendum section {i}"))
            .collect();
        db.upsert_indexed_file(
            &long_doc,
            &ParsedDocument {
                chunks,
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .expect("upsert long doc");

        for (chunk_id, file_id, _) in db.unembedded_chunks(60).expect("pending") {
            let mut emb = vec![0.0_f32; 384];
            if file_id == db.get_file_by_id(&file_id).unwrap().unwrap().id {
                emb[0] = 0.85;
                emb[1] = (1.0_f32 - 0.85 * 0.85).sqrt();
            }
            db.insert_chunk_embedding(chunk_id, &file_id, &emb)
                .expect("embed");
        }
        let mut qvec = vec![0.0_f32; 384];
        qvec[0] = 1.0;
        let vec_hits = search_vec(db.conn(), &qvec, 5).expect("diverse vec search");
        assert_eq!(vec_hits.len(), 2);
    }

    #[test]
    fn voice_transcript_variants_recover_misspelled_and_compound_filenames() {
        let mut db = Database::open_in_memory().expect("open mem db");
        for (idx, (fname, content)) in [
            ("guradrails.md", "Engineering & design guardrails for Filo."),
            ("tech.md", "Local SQLite WAL notes and schema."),
            ("performance_analysis.md", "Latency and RSS memory audit."),
        ]
        .iter()
        .enumerate()
        {
            let meta = FileMetadata {
                source_type: SourceType::Local,
                external_id: None,
                uri: format!("/Users/test/Downloads/{fname}"),
                filename: (*fname).to_string(),
                extension: "md".to_string(),
                size_bytes: 512,
                modified_at: 1_700_000_500 + idx as i64,
                content_hash: Some(format!("v{idx}")),
                local_cache_path: None,
            };
            db.upsert_indexed_file(
                &meta,
                &ParsedDocument {
                    chunks: vec![(*content).to_string()],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
        }

        for q in [
            "guardrails.md",
            "Guard rails",
            "Guardrails.nd",
            "Guardrails mock down",
            "Godard rails Markdown",
            "God reads.",
            "guard rails dot md",
        ] {
            let hits = search_fts(db.conn(), q, 5).expect("search variant");
            assert_eq!(
                hits.first().map(|h| h.filename.as_str()),
                Some("guradrails.md"),
                "expected guradrails.md top-1 for spoken/misspelled query '{q}', got {:?}",
                hits.iter().map(|h| &h.filename).collect::<Vec<_>>()
            );
        }

        for q in ["Techmark down", "Tech mock down"] {
            let tech_hits = search_fts(db.conn(), q, 5).expect("tech markdown split");
            assert_eq!(
                tech_hits.first().map(|h| h.filename.as_str()),
                Some("tech.md")
            );
        }

        let hints = top_voice_context_hints(db.conn(), 20);
        assert!(hints.iter().any(|h| h == "guradrails"));
    }

    #[test]
    fn resolves_temporal_and_type_natural_language_queries() {
        let mut db = Database::open_in_memory().expect("open db");
        // Reference: Friday noon UTC 2026-12-18 -> Last Tuesday = 3 days earlier
        let fri_noon = 1_797_595_200;
        let tue_ts = fri_noon - 3 * 86_400;
        let old_ts = fri_noon - 14 * 86_400;

        for (uri, name, ext, ts, text) in [
            (
                "/Users/sakar/Downloads/Receipt_Old.pdf",
                "Receipt_Old.pdf",
                "pdf",
                old_ts,
                "Monthly invoice payment record for ACME",
            ),
            (
                "/Users/sakar/Downloads/Northwind_Bill.pdf",
                "Northwind_Bill.pdf",
                "pdf",
                tue_ts,
                "Page 1 (OCR) · Vendor invoice 9941 from Tuesday delivery",
            ),
            (
                "/Users/sakar/Downloads/IMG_4821.png",
                "IMG_4821.png",
                "png",
                fri_noon - 86_400,
                "STARBUCKS COFFEE RECEIPT 6194",
            ),
        ] {
            db.upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: uri.to_string(),
                    filename: name.to_string(),
                    extension: ext.to_string(),
                    size_bytes: 1024,
                    modified_at: ts,
                    content_hash: Some(name.to_string()),
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec![text.to_string()],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
        }

        let hits = search_fts_at(
            db.conn(),
            "Find that invoice from last Tuesday",
            5,
            fri_noon,
        )
        .expect("temporal invoice search");
        assert_eq!(
            hits.first().map(|h| h.filename.as_str()),
            Some("Northwind_Bill.pdf"),
            "expected Tuesday's invoice top-1, got {:?}",
            hits.iter()
                .map(|h| (&h.filename, h.score))
                .collect::<Vec<_>>()
        );

        let img_hits = search_fts_at(
            db.conn(),
            "screenshots from yesterday in Downloads",
            5,
            fri_noon,
        )
        .expect("yesterday screenshots search");
        assert_eq!(
            img_hits.first().map(|h| h.filename.as_str()),
            Some("IMG_4821.png")
        );
    }

    #[test]
    fn centers_snippet_around_matched_term_inside_long_chunk() {
        let filler = "boilerplate preamble ".repeat(18);
        let long_chunk = format!("{filler} critical termination fee 8849 applies immediately.");
        let snippet = extract_centered_snippet(&long_chunk, &["termination", "8849"], 90);
        assert!(
            snippet.contains("termination") && snippet.contains("8849"),
            "expected centered snippet to reveal matched terms, got: {snippet:?}"
        );
    }

    #[test]
    fn normalizes_spoken_numbers_and_asr_homophones() {
        assert_eq!(
            normalize_search_query(
                "Invoice eight thousand eight hundred forty nine in Vendor Ledger"
            ),
            "Invoice 8849 in Vendor Ledger"
        );
        assert_eq!(
            normalize_search_query("ledger eight eight four nine"),
            "ledger 8849"
        );
        assert_eq!(
            normalize_search_query("Find that invoice form last Tuesday"),
            "Find that invoice from last Tuesday"
        );
        assert_eq!(
            normalize_search_query("God rails Markdown"),
            "guardrails Markdown"
        );
        assert_eq!(
            normalize_search_query("Qarterly revenue twenty twenty six"),
            "quarterly revenue 2026"
        );
        assert_eq!(normalize_search_query("one pdf form"), "one pdf form");
    }

    #[test]
    fn ledger_flight_filename_ranks_top1_above_ocr_semantic_posters() {
        let mut db = Database::open_in_memory().expect("open db");
        let now = 1_797_700_000_i64;
        for (idx, (uri, name, ext, mtime, body)) in [
            (
                "/Users/sakar/Filo/public/videos/demo-excel-voice-poster.png",
                "demo-excel-voice-poster.png",
                "png",
                now - 100,
                "Page 1 (OCR) · Fi/o invoice Q4_Vendor_Ledger.xlsx Sheet1 Row 412",
            ),
            (
                "/Users/sakar/Filo/docs/PRD.md",
                "PRD.md",
                "md",
                now - 200,
                "Zero-Friction Onboarding & Privacy local search",
            ),
            (
                "/Users/sakar/Downloads/Target Files/Ledger Flight 1-30.09.2026 - New.xlsx",
                "Ledger Flight 1-30.09.2026 - New.xlsx",
                "xlsx",
                now - 5000,
                "Spreadsheet sheet PNR columns Trip ID PNR Number",
            ),
        ]
        .iter()
        .enumerate()
        {
            db.upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: (*uri).to_string(),
                    filename: (*name).to_string(),
                    extension: (*ext).to_string(),
                    size_bytes: 2048,
                    modified_at: *mtime,
                    content_hash: Some(format!("h_{idx}")),
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec![(*body).to_string()],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
        }

        let hits = search_hybrid(db.conn(), "ledger flight", SearchMode::Hybrid, None, 3)
            .expect("hybrid search");
        assert_eq!(
            hits.first().map(|h| h.filename.as_str()),
            Some("Ledger Flight 1-30.09.2026 - New.xlsx"),
            "expected Ledger Flight xlsx at Top-1, got {:?}",
            hits
        );
    }

    #[test]
    fn unrelated_query_returns_empty_instead_of_unrelated_files() {
        let mut db = Database::open_in_memory().expect("open db");
        let now = 1_797_700_000_i64;
        for (idx, (name, ext, body)) in [
            (
                "Annual_Report.pdf",
                "pdf",
                "FY2026 revenue projection and operating margin",
            ),
            ("Northwind_Invoice.pdf", "pdf", "Invoice 8849 due net 30"),
            ("Quarterly_Budget.xlsx", "xlsx", "Marketing travel spend Q3"),
        ]
        .iter()
        .enumerate()
        {
            db.upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: format!("/Users/sakar/Downloads/{name}"),
                    filename: (*name).to_string(),
                    extension: (*ext).to_string(),
                    size_bytes: 1024,
                    modified_at: now - idx as i64 * 100,
                    content_hash: Some(format!("h_{idx}")),
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec![(*body).to_string()],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
        }

        let no_hits_plain = search_hybrid(
            db.conn(),
            "purple dinosaur trampoline recipe",
            SearchMode::Hybrid,
            None,
            3,
        )
        .expect("hybrid search");
        assert!(
            no_hits_plain.is_empty(),
            "expected 0 hits, got {:?}",
            no_hits_plain
        );

        let no_hits_with_ext = search_hybrid(
            db.conn(),
            "unicorn spaceship pdf",
            SearchMode::Hybrid,
            None,
            3,
        )
        .expect("hybrid ext search");
        assert!(
            no_hits_with_ext.is_empty(),
            "unmatched topic + pdf filter must return 0 hits instead of arbitrary pdfs, got {:?}",
            no_hits_with_ext
        );
    }

    #[test]
    fn phase4_alias_frecency_context_and_guardrail_work_together() {
        let mut db = Database::open_in_memory().expect("open db");
        let now = 1_797_700_000;

        let id_pan = db
            .upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: "/Users/alice/Documents/scan_2024_final.pdf".to_string(),
                    filename: "scan_2024_final.pdf".to_string(),
                    extension: "pdf".to_string(),
                    size_bytes: 2048,
                    modified_at: now - 500,
                    content_hash: None,
                    local_cache_path: None,
                },
                &ParsedDocument::default(),
            )
            .unwrap();
        let _id_secret = db
            .upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: "/Users/alice/Documents/Passwords/aws_credentials.txt".to_string(),
                    filename: "aws_credentials.txt".to_string(),
                    extension: "txt".to_string(),
                    size_bytes: 256,
                    modified_at: now - 10,
                    content_hash: None,
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec!["AWS access credentials and secret token".to_string()],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();

        db.set_file_alias(&id_pan, "my PAN card").unwrap();
        let opts = SearchOptions {
            target_app: Some("Slack".to_string()),
            sensitive_guardrail: true,
            custom_blocked_terms: vec![],
            screen_context: None,
        };

        let alias_hits = search_hybrid_with_options_at(
            db.conn(),
            "my PAN card",
            SearchMode::Hybrid,
            None,
            5,
            now,
            &opts,
        )
        .unwrap();
        assert_eq!(alias_hits[0].file_id, id_pan);
        assert_eq!(alias_hits[0].matched_alias.as_deref(), Some("my PAN card"));

        let blocked = search_hybrid_with_options_at(
            db.conn(),
            "aws credentials",
            SearchMode::Hybrid,
            None,
            5,
            now,
            &opts,
        )
        .unwrap();
        assert!(
            blocked.is_empty(),
            "guardrail must hide aws_credentials.txt"
        );

        let unblocked = search_hybrid_with_options_at(
            db.conn(),
            "aws credentials",
            SearchMode::Hybrid,
            None,
            5,
            now,
            &SearchOptions {
                sensitive_guardrail: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(unblocked.len(), 1);

        // Silent auto-learned query-to-file alias promotes ugly filename to Top-1 + appears in voice hints
        let ugly_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Documents/FINAL_v7_reviewed_2.pdf".to_string(),
            filename: "FINAL_v7_reviewed_2.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 2048,
            modified_at: now - 3600,
            content_hash: None,
            local_cache_path: None,
        };
        let ugly_id = db
            .upsert_indexed_file(&ugly_meta, &ParsedDocument::default())
            .unwrap();
        assert!(db
            .record_query_selection("Q3 board deck", &ugly_id)
            .unwrap());
        assert!(db
            .record_query_selection("Q3 board deck", &ugly_id)
            .unwrap());
        let learned_hits = search_hybrid_with_options_at(
            db.conn(),
            "Q3 board deck",
            SearchMode::Hybrid,
            None,
            5,
            now,
            &opts,
        )
        .unwrap();
        assert_eq!(learned_hits[0].file_id, ugly_id);
        let hints = top_voice_context_hints(db.conn(), 10);
        assert!(hints.iter().any(|h| h == "my PAN card"));
        assert!(hints.iter().any(|h| h == "q3 board deck"));

        // Portable team alias pack export/import skips sensitive paths cleanly
        let pack = db.export_team_alias_pack("Finance Team", &[]).unwrap();
        assert!(pack.entries.iter().any(|e| e.alias == "my PAN card"));
        let report = db.import_team_alias_pack(&pack, &[]).unwrap();
        assert_eq!(report.imported, pack.entries.len());

        // Voice-correction dictionary expansion + skip demotion verification
        let excel_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Documents/excel_forecast_q4.xlsx".to_string(),
            filename: "excel_forecast_q4.xlsx".to_string(),
            extension: "xlsx".to_string(),
            size_bytes: 2048,
            modified_at: now - 100,
            content_hash: None,
            local_cache_path: None,
        };
        let excel_id = db
            .upsert_indexed_file(&excel_meta, &ParsedDocument::default())
            .unwrap();
        // Single unconfirmed pick must not auto-rewrite future queries; 2+ confirmations activate cleanly
        db.record_voice_correction("exl", "excel").unwrap();
        let before_second = top_voice_context_hints(db.conn(), 20);
        assert!(!before_second.iter().any(|h| h == "excel"));

        db.record_voice_correction("exl", "excel").unwrap();
        let corr_hits = search_fts_with_options_at(db.conn(), "exl sheet", 5, now, &opts).unwrap();
        assert!(
            corr_hits.iter().any(|h| h.file_id == excel_id),
            "expected learned voice correction exl -> excel to surface excel_forecast_q4.xlsx"
        );
        let updated_hints = top_voice_context_hints(db.conn(), 20);
        assert!(updated_hints.iter().any(|h| h == "excel"));

        let stale_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Documents/old_budget.pdf".to_string(),
            filename: "old_budget.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 1024,
            modified_at: now - 2000,
            content_hash: None,
            local_cache_path: None,
        };
        let fresh_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Documents/new_budget.pdf".to_string(),
            filename: "new_budget.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 1024,
            modified_at: now - 50,
            content_hash: None,
            local_cache_path: None,
        };
        let stale_id = db
            .upsert_indexed_file(&stale_meta, &ParsedDocument::default())
            .unwrap();
        let fresh_id = db
            .upsert_indexed_file(&fresh_meta, &ParsedDocument::default())
            .unwrap();
        db.record_query_selection("q4 ops deck", &stale_id).unwrap();
        for _ in 0..3 {
            db.record_query_selection_with_skips(
                "q4 ops deck",
                &fresh_id,
                std::slice::from_ref(&stale_id),
            )
            .unwrap();
        }
        let ranked_after_skips =
            search_fts_with_options_at(db.conn(), "q4 ops deck", 5, now, &opts).unwrap();
        assert_eq!(ranked_after_skips[0].file_id, fresh_id);
    }

    #[test]
    fn phase_b_dedupes_hash_handles_cross_chunk_folder_balance_sheet_and_windows() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("phase_b_search.db");
        let mut db = crate::db::Database::open(&db_path).expect("open db");
        let now = 1_797_595_200_i64;
        let opts = SearchOptions::default();

        // 1. Two identical copies sharing SHA-256 content_hash -> deduped to latest copy
        let dup_old = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Archive/Signed_MSA_copy.pdf".to_string(),
            filename: "Signed_MSA_copy.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 2048,
            modified_at: now - 40_000,
            content_hash: Some("sha256_same_msa".to_string()),
            local_cache_path: None,
        };
        let dup_new = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Documents/Signed_MSA_final.pdf".to_string(),
            filename: "Signed_MSA_final.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 2048,
            modified_at: now - 10,
            content_hash: Some("sha256_same_msa".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(&dup_old, &ParsedDocument::default())
            .unwrap();
        db.upsert_indexed_file(&dup_new, &ParsedDocument::default())
            .unwrap();
        let dedup_hits =
            search_fts_with_options_at(db.conn(), "Signed_MSA", 5, now, &opts).unwrap();
        assert_eq!(dedup_hits.len(), 1);
        assert_eq!(dedup_hits[0].filename, "Signed_MSA_final.pdf");

        // 2. Compound noun "balance sheet" still surfaces Balance_Sheet_FY26.pdf
        let bal_pdf = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Finance/Balance_Sheet_FY26.pdf".to_string(),
            filename: "Balance_Sheet_FY26.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 4096,
            modified_at: now - 200,
            content_hash: Some("sha256_bal".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(&bal_pdf, &ParsedDocument::default())
            .unwrap();
        let bal_hits =
            search_fts_with_options_at(db.conn(), "balance sheet", 5, now, &opts).unwrap();
        assert!(bal_hits
            .iter()
            .any(|r| r.filename == "Balance_Sheet_FY26.pdf"));

        // 3. Cross-chunk multi-word query ("zenith" in chunk 0, "escrow" in chunk 1)
        let multi_chunk_doc = ParsedDocument {
            chunks: vec![
                "Zenith Aerospace manufacturing services proposal section one".to_string(),
                "Confidential escrow release schedule payable on completion".to_string(),
            ],
            ..Default::default()
        };
        let multi_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Legal/Master_Vendor_2026.pdf".to_string(),
            filename: "Master_Vendor_2026.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 8192,
            modified_at: now - 300,
            content_hash: Some("sha256_cross".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(&multi_meta, &multi_chunk_doc)
            .unwrap();
        let cross_hits =
            search_fts_with_options_at(db.conn(), "zenith escrow", 5, now, &opts).unwrap();
        assert!(cross_hits
            .iter()
            .any(|r| r.filename == "Master_Vendor_2026.pdf"));

        // 4. Ancestor folder + filename multi-word ("northstar tax") + Windows backslash Downloads filter
        let win_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: r"C:\Users\Alice\Clients\Northstar\2026\Downloads\tax_filing.pdf".to_string(),
            filename: "tax_filing.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 1024,
            modified_at: now - 100,
            content_hash: Some("sha256_win".to_string()),
            local_cache_path: None,
        };
        db.upsert_indexed_file(&win_meta, &ParsedDocument::default())
            .unwrap();
        let folder_hits =
            search_fts_with_options_at(db.conn(), "northstar tax", 5, now, &opts).unwrap();
        assert!(folder_hits.iter().any(|r| r.filename == "tax_filing.pdf"));

        let win_dl_hits =
            search_fts_with_options_at(db.conn(), "pdf in downloads", 5, now, &opts).unwrap();
        assert!(win_dl_hits.iter().any(|r| r.filename == "tax_filing.pdf"));

        // 5. Outlier-safe prefer_recent ("last proposal") ignores a 1970 timestamp outlier
        let epoch_old = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Docs/proposal_1970.txt".to_string(),
            filename: "proposal_1970.txt".to_string(),
            extension: "txt".to_string(),
            size_bytes: 100,
            modified_at: 0,
            content_hash: Some("sha256_p0".to_string()),
            local_cache_path: None,
        };
        let year_old = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Docs/proposal_2025.txt".to_string(),
            filename: "proposal_2025.txt".to_string(),
            extension: "txt".to_string(),
            size_bytes: 100,
            modified_at: now - 300 * 86_400,
            content_hash: Some("sha256_p1".to_string()),
            local_cache_path: None,
        };
        let week_new = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Docs/proposal_fresh.txt".to_string(),
            filename: "proposal_fresh.txt".to_string(),
            extension: "txt".to_string(),
            size_bytes: 100,
            modified_at: now - 86_400,
            content_hash: Some("sha256_p2".to_string()),
            local_cache_path: None,
        };
        for m in [&epoch_old, &year_old, &week_new] {
            db.upsert_indexed_file(m, &ParsedDocument::default())
                .unwrap();
        }
        let recent_hits =
            search_fts_with_options_at(db.conn(), "last proposal", 5, now, &opts).unwrap();
        assert_eq!(recent_hits[0].filename, "proposal_fresh.txt");

        // 6. Screen context enriches ranking softly without AND-pruning base topic matches,
        // and explicit folder+extension filters exclude mismatched items.
        for (uri, name, ext, chunk) in [
            (
                "/Users/sakar/Downloads/Horizon_Invoice.pdf",
                "Horizon_Invoice.pdf",
                "pdf",
                "Monthly vendor billing statement",
            ),
            (
                "/Users/sakar/Downloads/Generic_Invoice.pdf",
                "Generic_Invoice.pdf",
                "pdf",
                "General consulting invoice total",
            ),
            (
                "/Users/sakar/Desktop/Generic_Invoice.xlsx",
                "Generic_Invoice.xlsx",
                "xlsx",
                "Desktop invoice ledger",
            ),
        ] {
            db.upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: uri.to_string(),
                    filename: name.to_string(),
                    extension: ext.to_string(),
                    size_bytes: 512,
                    modified_at: now - 30,
                    content_hash: None,
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec![chunk.to_string()],
                    ..Default::default()
                },
            )
            .unwrap();
        }
        let ctx = crate::search::context::build_screen_context_snapshot(
            Some("Mail".to_string()),
            None,
            Some("Re: Sarah Jenkins - Horizon Q4 Billing".to_string()),
            None,
            None,
            &[],
        );
        let screen_opts = SearchOptions {
            screen_context: Some(ctx),
            ..Default::default()
        };
        let screen_hits =
            search_fts_with_options_at(db.conn(), "invoice", 10, now, &screen_opts).unwrap();
        assert_eq!(screen_hits[0].filename, "Horizon_Invoice.pdf");
        assert!(screen_hits
            .iter()
            .any(|r| r.filename == "Generic_Invoice.pdf"));

        let filtered =
            search_fts_with_options_at(db.conn(), "invoice pdf in downloads", 10, now, &opts)
                .unwrap();
        assert!(filtered
            .iter()
            .all(|r| r.extension == "pdf" && r.uri.contains("/Downloads/")));
    }
}
