//! Context-aware foreground app ranking & frecency boosts for Fi/o.
//!
//! Zero extra RAM and zero cloud calls: deterministically scores file extensions
//! and filenames against the active foreground app captured when the hotkey wakes Fi/o,
//! plus recency/frequency (`frecency`) from prior user picks.

use std::collections::HashSet;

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
        "spark",
        "superhuman",
        "slack",
        "discord",
        "teams",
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
}
