//! Context-aware foreground app ranking & frecency boosts for Fi/o.
//!
//! Zero extra RAM and zero cloud calls: deterministically scores file extensions
//! and filenames against the active foreground app captured when the hotkey wakes Fi/o,
//! plus recency/frequency (`frecency`) from prior user picks.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// Ephemeral in-RAM screen context captured strictly at wake time (never persisted to disk/DB).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenContextSnapshot {
    pub app_name: Option<String>,
    pub bundle_id: Option<String>,
    pub window_title: Option<String>,
    pub document_hint: Option<String>,
    pub focused_excerpt: Option<String>,
    #[serde(default)]
    pub entities: Vec<String>,
    pub summary_label: Option<String>,
    pub suppressed_reason: Option<String>,
}

const APP_CHROME_SUFFIXES: &[&str] = &[
    " - google chrome",
    " - chrome",
    " - arc",
    " - safari",
    " - microsoft edge",
    " — mozilla firefox",
    " - mozilla firefox",
    " - brave",
    " - slack",
    " - discord",
    " - microsoft teams",
    " - microsoft outlook",
    " - mail",
    " - cursor",
    " - visual studio code",
];

const BOILERPLATE_SCREEN_WORDS: &[&str] = &[
    "compose",
    "inbox",
    "sent",
    "draft",
    "drafts",
    "untitled",
    "search",
    "settings",
    "preferences",
    "reply",
    "forward",
    "message",
    "messages",
    "channel",
    "window",
    "document",
    "home",
    "new tab",
    "gmail",
    "slack",
    "outlook",
    "chrome",
    "safari",
    "finder",
    "explorer",
    "with",
    "from",
    "that",
    "this",
    "your",
    "have",
    "will",
    "please",
    "send",
    "attach",
    "could",
    "would",
    "about",
];

fn strip_app_chrome_suffix(raw: &str) -> String {
    let mut trimmed = raw.trim().to_string();
    let lower = trimmed.to_ascii_lowercase();
    for suffix in APP_CHROME_SUFFIXES {
        if lower.ends_with(suffix) && trimmed.len() > suffix.len() {
            trimmed.truncate(trimmed.len() - suffix.len());
            break;
        }
    }
    trimmed.trim().to_string()
}

/// Extract up to 8 deduplicated nouns, IDs, client/project names, and filenames from ephemeral
/// window metadata + focused text after scrubbing credentials cleanly.
pub fn extract_screen_entities(
    window_title: Option<&str>,
    document_hint: Option<&str>,
    focused_excerpt: Option<&str>,
) -> Vec<String> {
    let mut sources: Vec<(String, i32)> = Vec::new();
    if let Some(t) = window_title {
        let clean = crate::guardrails::scrub_secrets(&strip_app_chrome_suffix(t));
        if !clean.is_empty() {
            sources.push((clean, 4));
        }
    }
    if let Some(d) = document_hint {
        let fname = std::path::Path::new(d)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(d);
        let clean = crate::guardrails::scrub_secrets(fname);
        if !clean.is_empty() {
            sources.push((clean, 3));
        }
    }
    if let Some(ex) = focused_excerpt {
        let capped: String = ex.chars().take(1_500).collect();
        let clean = crate::guardrails::scrub_secrets(&capped);
        if !clean.is_empty() {
            sources.push((clean, 2));
        }
    }

    let mut ranked: Vec<(String, i32, usize)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut seq = 0usize;

    for (src, base_weight) in sources {
        for raw_tok in src.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-' && c != '.')
        {
            let tok = raw_tok.trim_matches(|c: char| c == '.' || c == '-' || c == '_');
            if tok.len() < 2 || tok.len() > 48 {
                continue;
            }
            let lower = tok.to_ascii_lowercase();
            if BOILERPLATE_SCREEN_WORDS.contains(&lower.as_str()) {
                continue;
            }
            if lower.chars().all(|c| c.is_ascii_digit()) && tok.len() < 3 {
                continue;
            }

            let mut score = base_weight;
            if tok.chars().any(|c| c.is_ascii_digit()) {
                score += 2;
            }
            if tok.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                score += 2;
            }
            if tok.contains('.') || tok.contains('_') || tok.contains('-') {
                score += 1;
            }
            if tok.len() >= 4 {
                score += 1;
            }

            if seen.insert(lower) {
                ranked.push((tok.to_string(), score, seq));
                seq += 1;
            }
        }
    }

    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
    ranked.into_iter().take(8).map(|(tok, _, _)| tok).collect()
}

/// Assemble an ephemeral [`ScreenContextSnapshot`] enforcing sensitive-app guardrails.
pub fn build_screen_context_snapshot(
    app_name: Option<String>,
    bundle_id: Option<String>,
    window_title: Option<String>,
    document_hint: Option<String>,
    focused_excerpt: Option<String>,
    blocked_apps: &[String],
) -> ScreenContextSnapshot {
    if crate::guardrails::is_sensitive_screen_context(
        app_name.as_deref(),
        bundle_id.as_deref(),
        window_title.as_deref(),
        blocked_apps,
    ) {
        return ScreenContextSnapshot {
            app_name,
            bundle_id,
            suppressed_reason: Some("Screen context paused for sensitive window".to_string()),
            ..ScreenContextSnapshot::default()
        };
    }

    if let Some(doc_path) = document_hint.as_deref() {
        let fname = std::path::Path::new(doc_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(doc_path);
        if crate::guardrails::is_sensitive_path(doc_path, fname, blocked_apps) {
            return ScreenContextSnapshot {
                app_name,
                bundle_id,
                suppressed_reason: Some("Screen context paused for sensitive document".to_string()),
                ..ScreenContextSnapshot::default()
            };
        }
    }

    let entities = extract_screen_entities(
        window_title.as_deref(),
        document_hint.as_deref(),
        focused_excerpt.as_deref(),
    );
    let clean_title = window_title
        .as_deref()
        .map(strip_app_chrome_suffix)
        .map(|s| crate::guardrails::scrub_secrets(&s))
        .filter(|s| !s.is_empty());

    let summary_label = match (app_name.as_deref(), clean_title.as_deref()) {
        (Some(app), Some(title)) => {
            let short_title: String = title.chars().take(34).collect();
            let ellipsis = if title.chars().count() > 34 {
                "…"
            } else {
                ""
            };
            Some(format!("{app} · {short_title}{ellipsis}"))
        }
        (Some(app), None) => entities
            .first()
            .map(|first_ent| format!("{app} · {first_ent}")),
        (None, Some(title)) => Some(title.chars().take(36).collect()),
        (None, None) => None,
    };

    ScreenContextSnapshot {
        app_name,
        bundle_id,
        window_title: clean_title,
        document_hint: document_hint.map(|d| crate::guardrails::scrub_secrets(&d)),
        focused_excerpt: focused_excerpt.map(|s| crate::guardrails::scrub_secrets(&s)),
        entities,
        summary_label,
        suppressed_reason: None,
    }
}

/// Resolve deictic pronouns (`"this"`, `"that"`, `"their"`) or bare document nouns against screen entities.
pub fn screen_context_expansion_terms(
    query: &str,
    snapshot: &ScreenContextSnapshot,
) -> Vec<String> {
    if snapshot.suppressed_reason.is_some() || snapshot.entities.is_empty() {
        return Vec::new();
    }
    let lower_q = query.trim().to_ascii_lowercase();
    if lower_q.is_empty() {
        return Vec::new();
    }

    let deictic_cues = [
        "this",
        "that",
        "their",
        "them",
        "same",
        "current",
        "here",
        "she",
        "he",
        "mentioned",
        "asked",
    ];
    let has_deictic = lower_q
        .split_whitespace()
        .any(|w| deictic_cues.contains(&w.trim_matches(|c: char| !c.is_alphanumeric())));

    let generic_doc_nouns = [
        "contract",
        "invoice",
        "receipt",
        "deck",
        "slides",
        "presentation",
        "resume",
        "cv",
        "proposal",
        "report",
        "agreement",
        "nda",
        "file",
        "document",
        "doc",
        "sheet",
        "spreadsheet",
    ];
    let non_stop_words: Vec<&str> = lower_q
        .split_whitespace()
        .filter(|w| {
            w.len() >= 2
                && !matches!(
                    *w,
                    "my" | "the" | "a" | "an" | "latest" | "last" | "find" | "pull" | "attach"
                )
        })
        .collect();
    let sparse_generic = non_stop_words.len() <= 2
        && non_stop_words
            .iter()
            .any(|w| generic_doc_nouns.contains(&w.trim_matches(|c: char| !c.is_alphanumeric())));

    if !has_deictic && !sparse_generic {
        return Vec::new();
    }

    snapshot
        .entities
        .iter()
        .filter(|ent| !lower_q.contains(&ent.to_ascii_lowercase()))
        .take(3)
        .cloned()
        .collect()
}

/// Deterministic rank boost when a file's name or matched snippet reflects active screen entities.
pub fn screen_context_boost(
    snapshot: Option<&ScreenContextSnapshot>,
    filename: &str,
    snippet: &str,
) -> f64 {
    let Some(snap) = snapshot else {
        return 0.0;
    };
    if snap.suppressed_reason.is_some() || snap.entities.is_empty() {
        return 0.0;
    }
    let fname_lower = filename.to_ascii_lowercase();
    let snip_lower = snippet.to_ascii_lowercase();
    let mut hits = 0usize;
    for ent in &snap.entities {
        let e = ent.to_ascii_lowercase();
        if e.len() >= 3 && (fname_lower.contains(&e) || snip_lower.contains(&e)) {
            hits += 1;
        }
    }
    (hits.min(3) as f64) * 0.015
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppContextCategory {
    Developer,
    Communication,
    Design,
    Productivity,
}

/// Classify the captured foreground application into a clean ranking profile.
pub fn classify_target_app(target_app: Option<&str>) -> Option<AppContextCategory> {
    let raw = target_app?.trim().to_ascii_lowercase();
    if raw.is_empty() {
        return None;
    }

    if [
        "cursor",
        "visual studio code",
        "code",
        "vscode",
        "xcode",
        "zed",
        "terminal",
        "iterm",
        "warp",
        "ghostty",
        "alacritty",
        "intellij",
        "pycharm",
        "webstorm",
        "rustrover",
        "windsurf",
        "windows terminal",
        "powershell",
        "pwsh",
        "command prompt",
        "sublime",
        "neovim",
    ]
    .iter()
    .any(|k| raw.contains(k))
    {
        return Some(AppContextCategory::Developer);
    }

    if [
        "mail",
        "gmail",
        "outlook",
        "thunderbird",
        "spark",
        "superhuman",
        "slack",
        "discord",
        "teams",
        "microsoft teams",
        "messages",
        "whatsapp",
        "telegram",
        "chrome",
        "google chrome",
        "safari",
        "arc",
        "firefox",
        "edge",
        "brave",
        "notion",
        "linear",
    ]
    .iter()
    .any(|k| raw.contains(k))
    {
        return Some(AppContextCategory::Communication);
    }

    if [
        "figma",
        "sketch",
        "photoshop",
        "illustrator",
        "canva",
        "preview",
        "pixelmator",
    ]
    .iter()
    .any(|k| raw.contains(k))
    {
        return Some(AppContextCategory::Design);
    }

    if ["excel", "numbers", "word", "pages", "keynote", "powerpoint"]
        .iter()
        .any(|k| raw.contains(k))
    {
        return Some(AppContextCategory::Productivity);
    }

    None
}

/// Short human label displayed subtly in the overlay header when active.
pub fn context_app_profile_label(target_app: Option<&str>) -> Option<&'static str> {
    match classify_target_app(target_app)? {
        AppContextCategory::Developer => Some("Code & Docs priority"),
        AppContextCategory::Communication => Some("Docs, Decks & Sheets priority"),
        AppContextCategory::Design => Some("Images & PDFs priority"),
        AppContextCategory::Productivity => Some("Sheets & Office priority"),
    }
}

/// Deterministic context score boost applied during result fusion.
pub fn context_app_boost(target_app: Option<&str>, extension: &str, filename: &str) -> f64 {
    let Some(category) = classify_target_app(target_app) else {
        return 0.0;
    };
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    let lower_name = filename.to_ascii_lowercase();

    match category {
        AppContextCategory::Developer => {
            if matches!(
                ext.as_str(),
                "rs" | "ts"
                    | "tsx"
                    | "js"
                    | "jsx"
                    | "py"
                    | "go"
                    | "java"
                    | "kt"
                    | "swift"
                    | "c"
                    | "cpp"
                    | "h"
                    | "sql"
                    | "sh"
                    | "toml"
                    | "yaml"
                    | "yml"
                    | "json"
                    | "md"
                    | "markdown"
                    | "txt"
            ) {
                0.032
            } else {
                0.0
            }
        }
        AppContextCategory::Communication => {
            let mut boost = if matches!(
                ext.as_str(),
                "pdf"
                    | "docx"
                    | "doc"
                    | "xlsx"
                    | "xls"
                    | "csv"
                    | "pptx"
                    | "ppt"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "webp"
            ) {
                0.028
            } else {
                0.0
            };
            if [
                "invoice",
                "deck",
                "pitch",
                "resume",
                "cv",
                "contract",
                "proposal",
                "report",
                "receipt",
                "statement",
            ]
            .iter()
            .any(|kw| lower_name.contains(kw))
            {
                boost += 0.008;
            }
            boost
        }
        AppContextCategory::Design => {
            if matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "svg" | "pdf" | "tiff" | "bmp" | "heic"
            ) {
                0.030
            } else {
                0.0
            }
        }
        AppContextCategory::Productivity => {
            if matches!(
                ext.as_str(),
                "xlsx" | "xls" | "csv" | "docx" | "doc" | "pptx" | "pdf"
            ) {
                0.028
            } else {
                0.0
            }
        }
    }
}

/// Frecency boost rewarding files that the user actually picked/dragged/copied recently.
pub fn compute_frecency_boost(select_count: i64, last_selected_at: i64, now_unix: i64) -> f64 {
    if select_count <= 0 {
        return 0.0;
    }
    let count_weight = (select_count.min(24) as f64) * 0.003;
    let age_secs = (now_unix - last_selected_at).max(0) as f64;
    let decay = if age_secs <= 3_600.0 {
        1.25
    } else if age_secs <= 86_400.0 {
        1.0
    } else if age_secs <= 7.0 * 86_400.0 {
        0.75
    } else {
        0.45
    };
    count_weight * decay
}

/// Token overlap score `[0.0..=1.0]` for personal alias matching.
pub fn alias_match_strength(query_norm: &str, alias_norm: &str) -> f64 {
    if query_norm.is_empty() || alias_norm.is_empty() {
        return 0.0;
    }
    if query_norm == alias_norm {
        return 0.28;
    }
    if alias_norm.contains(query_norm) || query_norm.contains(alias_norm) {
        return 0.20;
    }

    let q_tokens: HashSet<&str> = query_norm
        .split_whitespace()
        .filter(|t| t.chars().count() >= 2)
        .collect();
    let a_tokens: Vec<&str> = alias_norm
        .split_whitespace()
        .filter(|t| t.chars().count() >= 2)
        .collect();
    if q_tokens.is_empty() || a_tokens.is_empty() {
        return 0.0;
    }
    let matched = a_tokens.iter().filter(|t| q_tokens.contains(*t)).count();
    if matched == a_tokens.len() {
        0.22
    } else if matched > 0 {
        0.12 * (matched as f64 / a_tokens.len() as f64)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn developer_vs_communication_boosts_diverge_cleanly() {
        let code_in_cursor = context_app_boost(Some("Cursor"), "rs", "search.rs");
        let pdf_in_cursor = context_app_boost(Some("Cursor"), "pdf", "deck.pdf");
        assert!(code_in_cursor > pdf_in_cursor);

        let pdf_in_slack = context_app_boost(Some("Slack"), "pdf", "Q4_Deck.pdf");
        let code_in_slack = context_app_boost(Some("Slack"), "rs", "search.rs");
        assert!(pdf_in_slack > code_in_slack);
    }

    #[test]
    fn frecency_and_alias_boost_resolve_ties() {
        let fresh_frequent = compute_frecency_boost(8, 1_800_000_000, 1_800_000_120);
        let unused = compute_frecency_boost(0, 0, 1_800_000_120);
        assert!(fresh_frequent > unused);

        assert!(alias_match_strength("my pan card", "my pan card") > 0.25);
        assert!(alias_match_strength("send my pan card", "my pan card") >= 0.20);
    }

    #[test]
    fn screen_context_extracts_entities_and_expands_deictic_queries() {
        let snap = build_screen_context_snapshot(
            Some("Google Chrome".to_string()),
            Some("com.google.Chrome".to_string()),
            Some("Re: Horizon Labs Series A NDA - Gmail".to_string()),
            None,
            Some("Could you send the signed Horizon NDA from December?".to_string()),
            &[],
        );
        assert!(snap.suppressed_reason.is_none());
        assert!(snap
            .entities
            .iter()
            .any(|e| e.eq_ignore_ascii_case("Horizon")));
        assert!(snap
            .summary_label
            .as_deref()
            .unwrap_or("")
            .contains("Horizon"));

        let expanded = screen_context_expansion_terms("attach contract for this email", &snap);
        assert!(!expanded.is_empty());
        assert!(expanded.iter().any(|e| e.eq_ignore_ascii_case("Horizon")));

        // Sensitive window stays strictly empty
        let blocked = build_screen_context_snapshot(
            Some("1Password".to_string()),
            None,
            Some("Acme API Secrets".to_string()),
            None,
            Some("secret=xyz".to_string()),
            &[],
        );
        assert!(blocked.suppressed_reason.is_some());
        assert!(blocked.entities.is_empty());
    }
}
