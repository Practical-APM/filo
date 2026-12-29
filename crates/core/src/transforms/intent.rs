//! Deterministic natural-language & voice action intent parser for Phase 4.
//!
//! Splits compound spoken or typed commands like:
//! - `"find my latest resume convert pdf to docx and stage it"`
//! - `"compress Q4 contract pdf and copy it"`
//! - `"split pages 1 to 3 of board deck"`
//! - `"remove background from signature png"`
//! - `"slice invoice 8849 from vendor ledger"`
//! - `"zip q4 vendor reports"`
//!
//! Returns a cleaned search query (free of action verbs/formats that would hurt FTS5)
//! paired with an optional structured action hint executed strictly locally in `/tmp/filo-cache/`.

use serde::{Deserialize, Serialize};

use crate::transforms::{ImageOutputFormat, TransformAction};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CommandActionHint {
    ConvertPdfToDocx,
    ConvertPdfToTxt,
    ConvertPdfToPng,
    RenderAllPdfPagesPng,
    CompressPdf,
    SplitPdf { page_range: String },
    ConvertDocToPdf,
    ConvertTextToDocx,
    ConvertImageToPdf,
    ConvertSpreadsheetToPdf { filter_query: String },
    ResizeImage { max_dimension: u32 },
    ConvertImage { format: ImageOutputFormat },
    StripBackground,
    SliceSpreadsheet { filter_query: String },
    ZipBundle,
    MergePdfs,
    ImagesToPdf,
    StageRenamedCopy { new_filename: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCommandIntent {
    pub raw_query: String,
    pub clean_search_query: String,
    pub action_hint: Option<CommandActionHint>,
    pub action_label: Option<String>,
    pub action_summary: Option<String>,
}

const ACTION_FILLER_PHRASES: &[&str] = &[
    "convert pdf to docx",
    "convert pdf to word",
    "convert pdf to text",
    "convert pdf to txt",
    "convert to docx",
    "convert to word",
    "convert to text",
    "convert to txt",
    "turn into docx",
    "into word",
    "to docx",
    "pdf to docx",
    "pdf to txt",
    "to text",
    "to txt",
    "as text",
    "as txt",
    "all pages as png",
    "all pages png",
    "convert pdf to png",
    "convert to png",
    "render as png",
    "to png",
    "sheet to pdf",
    "excel to pdf",
    "csv to pdf",
    "images to pdf",
    "receipts to pdf",
    "convert to pdf",
    "docx to pdf",
    "markdown to pdf",
    "markdown to docx",
    "notes to word",
    "export as pdf",
    "to pdf",
    "convert to webp",
    "into webp",
    "to webp",
    "convert to jpg",
    "convert to jpeg",
    "into jpg",
    "to jpg",
    "to jpeg",
    "remove background",
    "strip background",
    "transparent background",
    "make transparent",
    "compress this pdf",
    "compress pdf",
    "make it smaller",
    "make smaller",
    "shrink pdf",
    "shrink size",
    "compress",
    "slice matching rows",
    "extract matching rows",
    "slice rows",
    "bundle into zip",
    "bundle as zip",
    "bundle zip",
    "zip these files",
    "zip all",
    "zip it",
    "merge pdfs",
    "merge pdf",
    "combine pdfs",
    "combine pdf",
    "and stage it",
    "and copy it",
    "and paste it",
    "stage it",
    "and stage",
    "convert",
];

fn extract_page_range(lower: &str) -> Option<(String, String)> {
    // Match `pages 1 to 3`, `pages 1-3`, `page 2`
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        if *tok == "page" || *tok == "pages" {
            let next = tokens.get(i + 1).copied().unwrap_or("");
            if next.contains('-') {
                let parts: Vec<&str> = next.split('-').collect();
                if parts.len() == 2
                    && parts[0].chars().all(|c| c.is_ascii_digit())
                    && parts[1].chars().all(|c| c.is_ascii_digit())
                {
                    let phrase = format!("{tok} {next}");
                    return Some((next.to_string(), phrase));
                }
            }
            if !next.is_empty() && next.chars().all(|c| c.is_ascii_digit()) {
                let mid = tokens.get(i + 2).copied().unwrap_or("");
                let end = tokens.get(i + 3).copied().unwrap_or("");
                if (mid == "to" || mid == "through" || mid == "-")
                    && !end.is_empty()
                    && end.chars().all(|c| c.is_ascii_digit())
                {
                    return Some((format!("{next}-{end}"), format!("{tok} {next} {mid} {end}")));
                }
                return Some((next.to_string(), format!("{tok} {next}")));
            }
        }
    }
    None
}

fn extract_resize_px(lower: &str) -> Option<(u32, String)> {
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        if *tok == "resize" || *tok == "scale" {
            for offset in 1..=3 {
                if let Some(cand) = tokens.get(i + offset) {
                    let digits = cand.trim_end_matches("px");
                    if let Ok(val) = digits.parse::<u32>() {
                        if (128..=4096).contains(&val) {
                            return Some((val, cand.to_string()));
                        }
                    }
                }
            }
            return Some((1280, String::new()));
        }
    }
    None
}

fn strip_action_clauses(raw: &str, extra_strips: &[&str]) -> String {
    let mut cleaned = format!(" {} ", raw.trim().replace([',', ';'], " "));
    let mut lowered = cleaned.to_ascii_lowercase();

    for extra in extra_strips {
        let e = extra.trim().to_ascii_lowercase();
        if e.len() >= 2 {
            if let Some(idx) = lowered.find(&e) {
                cleaned.replace_range(idx..idx + e.len(), " ");
                lowered = cleaned.to_ascii_lowercase();
            }
        }
    }

    for phrase in ACTION_FILLER_PHRASES {
        let padded = format!(" {phrase} ");
        while let Some(idx) = lowered.find(&padded) {
            cleaned.replace_range(idx..idx + padded.len(), " ");
            lowered = cleaned.to_ascii_lowercase();
        }
    }

    // Remove stray action prepositions left behind at query edges.
    let stop_tokens = [
        "find", "pull", "grab", "get", "split", "extract", "slice", "zip", "merge", "combine",
        "resize", "scale", "rename", "from", "into", "of", "and", "please", "to",
    ];
    let mut words: Vec<&str> = cleaned.split_whitespace().collect();
    while words
        .first()
        .is_some_and(|w| stop_tokens.contains(&w.to_ascii_lowercase().as_str()))
    {
        words.remove(0);
    }
    while words
        .last()
        .is_some_and(|w| stop_tokens.contains(&w.to_ascii_lowercase().as_str()))
    {
        words.pop();
    }

    let joined = words.join(" ");
    if joined.is_empty() {
        raw.trim().to_string()
    } else {
        joined
    }
}

fn contains_whole_word(lower: &str, needle: &str) -> bool {
    let mut start = 0usize;
    while let Some(rel) = lower[start..].find(needle) {
        let idx = start + rel;
        let end = idx + needle.len();
        let left_ok = idx == 0
            || !lower[..idx]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        let right_ok = end == lower.len()
            || !lower[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        start = idx + needle.len();
    }
    false
}

fn contains_zip_bundle_intent(lower: &str) -> bool {
    if lower.contains("zip code")
        || lower.contains("zip codes")
        || lower.contains("postal zip")
        || lower.contains("zipcode")
    {
        return false;
    }
    (lower.contains("bundle") && contains_whole_word(lower, "zip"))
        || lower.starts_with("zip ")
        || lower.contains(" zip ")
        || lower.contains("as zip")
        || lower.contains("to zip")
}

/// Extract optional Phase 4 transform/batch action intent alongside a clean file-search query.
pub fn parse_command_intent(raw_query: &str) -> ParsedCommandIntent {
    let trimmed = raw_query.trim();
    let lower = trimmed.to_ascii_lowercase();

    if trimmed.is_empty() {
        return ParsedCommandIntent {
            raw_query: String::new(),
            clean_search_query: String::new(),
            action_hint: None,
            action_label: None,
            action_summary: None,
        };
    }

    // 0. Fast slash-command reflex shortcuts anywhere in query (e.g., `Q4 contract /pdf`, `/nobg logo`).
    if let Some(slash_intent) = parse_slash_command(trimmed) {
        return slash_intent;
    }

    // 1. Check multi-file batch intents first (`merge pdfs`, `images to pdf`, `zip`).
    if (lower.contains("merge") || lower.contains("combine")) && lower.contains("pdf") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::MergePdfs),
            action_label: Some("Merge PDFs".to_string()),
            action_summary: Some("Select matching PDFs & combine cleanly in cache".to_string()),
        };
    }

    if lower.contains("images to pdf") || lower.contains("receipts to pdf") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ImagesToPdf),
            action_label: Some("Images -> PDF".to_string()),
            action_summary: Some("Wrap selected image(s) cleanly into a PDF".to_string()),
        };
    }

    if contains_zip_bundle_intent(&lower) {
        let clean = strip_action_clauses(trimmed, &["zip"]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ZipBundle),
            action_label: Some("Bundle to .zip".to_string()),
            action_summary: Some("Pack matched files cleanly into a zip archive".to_string()),
        };
    }

    // 2. Rename staged copy: `... rename copy <new_name>` or `rename as <new_name>`
    for kw in [
        "rename copy to ",
        "rename copy ",
        "rename as ",
        "rename to ",
    ] {
        if let Some(pos) = lower.find(kw) {
            let after = trimmed[pos + kw.len()..].trim();
            let new_name = after.split_whitespace().next().unwrap_or("").trim();
            if new_name.len() >= 2 {
                let extra = format!("{kw}{new_name}");
                let clean = strip_action_clauses(trimmed, &[extra.as_str()]);
                return ParsedCommandIntent {
                    raw_query: trimmed.to_string(),
                    clean_search_query: clean,
                    action_hint: Some(CommandActionHint::StageRenamedCopy {
                        new_filename: new_name.to_string(),
                    }),
                    action_label: Some(format!("Stage copy as {new_name}")),
                    action_summary: Some(
                        "Stages a cleanly named copy without editing original".to_string(),
                    ),
                };
            }
        }
    }

    // 3. PDF / Doc / Text / Sheet -> DOCX / TXT / PNG / PDF / Split / Compress
    if lower.contains("to docx") || lower.contains("to word") || lower.contains("markdown to docx")
    {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ConvertPdfToDocx),
            action_label: Some("Extract text to Word (.docx)".to_string()),
            action_summary: Some(
                "Extract readable text paragraphs into an editable Word file".to_string(),
            ),
        };
    }

    if lower.contains("extract text")
        || lower.contains("to text")
        || lower.contains("to txt")
        || lower.contains("as text")
    {
        let clean = strip_action_clauses(trimmed, &["extract text"]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ConvertPdfToTxt),
            action_label: Some("Extract -> Text (.txt)".to_string()),
            action_summary: Some("Extract clean plain text file in cache".to_string()),
        };
    }

    if lower.contains("all pages") && lower.contains("png") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::RenderAllPdfPagesPng),
            action_label: Some("All Pages -> PNG (.zip)".to_string()),
            action_summary: Some("Render every PDF page as crisp PNGs inside a zip".to_string()),
        };
    }

    if lower.contains("sheet to pdf")
        || lower.contains("excel to pdf")
        || lower.contains("csv to pdf")
    {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean.clone(),
            action_hint: Some(CommandActionHint::ConvertSpreadsheetToPdf {
                filter_query: clean,
            }),
            action_label: Some("Sheet -> PDF Table".to_string()),
            action_summary: Some(
                "Render spreadsheet rows cleanly into a shareable PDF".to_string(),
            ),
        };
    }

    if lower.contains("to pdf")
        || lower.contains("into pdf")
        || lower.contains("as pdf")
        || lower.contains("make pdf")
        || lower.contains("export as pdf")
    {
        let clean = strip_action_clauses(trimmed, &["into pdf", "as pdf", "make pdf"]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ConvertDocToPdf),
            action_label: Some("Export -> PDF (.pdf)".to_string()),
            action_summary: Some("Generate clean PDF copy from doc, image, or sheet".to_string()),
        };
    }

    if lower.contains("to png") || lower.contains("as png") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ConvertPdfToPng),
            action_label: Some("Render -> Image (.png)".to_string()),
            action_summary: Some("Render clean PNG copy in cache".to_string()),
        };
    }

    if lower.contains("split") || lower.contains("extract page") || lower.contains("pages ") {
        if let Some((range, phrase)) = extract_page_range(&lower) {
            let clean = strip_action_clauses(trimmed, &[phrase.as_str()]);
            return ParsedCommandIntent {
                raw_query: trimmed.to_string(),
                clean_search_query: clean,
                action_hint: Some(CommandActionHint::SplitPdf {
                    page_range: range.clone(),
                }),
                action_label: Some(format!("Split pages {range} (.pdf)")),
                action_summary: Some(
                    "Extract exact PDF pages cleanly without altering original".to_string(),
                ),
            };
        }
    }

    if !lower.contains("compressed air")
        && (contains_whole_word(&lower, "compress")
            || contains_whole_word(&lower, "shrink")
            || lower.contains("make smaller")
            || lower.contains("make it smaller"))
    {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::CompressPdf),
            action_label: Some("Compress & Stage".to_string()),
            action_summary: Some("Create lighter compressed copy in cache".to_string()),
        };
    }

    // 4. Image Background Strip / Resize / WebP / JPG
    if lower.contains("strip background")
        || lower.contains("remove background")
        || lower.contains("transparent background")
        || lower.contains("make transparent")
    {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::StripBackground),
            action_label: Some("Strip Background (.png)".to_string()),
            action_summary: Some(
                "Remove solid background cleanly & stage transparent PNG".to_string(),
            ),
        };
    }

    if let Some((px, extra_tok)) = extract_resize_px(&lower) {
        let clean = strip_action_clauses(trimmed, &[extra_tok.as_str()]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ResizeImage { max_dimension: px }),
            action_label: Some(format!("Resize {px}px")),
            action_summary: Some("Resize cleanly & strip EXIF metadata".to_string()),
        };
    }

    if lower.contains("to webp") || lower.contains("into webp") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ConvertImage {
                format: ImageOutputFormat::Webp,
            }),
            action_label: Some("Convert -> WebP".to_string()),
            action_summary: Some("Convert to lightweight WebP & strip EXIF".to_string()),
        };
    }

    if lower.contains("to jpg") || lower.contains("to jpeg") || lower.contains("into jpg") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean,
            action_hint: Some(CommandActionHint::ConvertImage {
                format: ImageOutputFormat::Jpg,
            }),
            action_label: Some("Convert -> JPG".to_string()),
            action_summary: Some("Compact JPEG & strip EXIF".to_string()),
        };
    }

    // 5. Spreadsheet row slicing: `slice ...` or `extract matching rows ...`
    if lower.starts_with("slice ") || lower.contains(" slice ") || lower.contains("matching rows") {
        let clean = strip_action_clauses(trimmed, &[]);
        return ParsedCommandIntent {
            raw_query: trimmed.to_string(),
            clean_search_query: clean.clone(),
            action_hint: Some(CommandActionHint::SliceSpreadsheet {
                filter_query: clean,
            }),
            action_label: Some("Slice Matching Rows (.csv)".to_string()),
            action_summary: Some("Extract only matching rows into standalone CSV".to_string()),
        };
    }

    ParsedCommandIntent {
        raw_query: trimmed.to_string(),
        clean_search_query: trimmed.to_string(),
        action_hint: None,
        action_label: None,
        action_summary: None,
    }
}

/// Parse `/pdf`, `/docx`, `/txt`, `/png`, `/jpg`, `/webp`, `/resize`, `/nobg`, `/compress`, `/split`, `/slice`, `/zip`, `/merge`, `/rename` shortcuts.
fn parse_slash_command(raw: &str) -> Option<ParsedCommandIntent> {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    let slash_idx = tokens
        .iter()
        .position(|t| t.starts_with('/') && t.len() >= 2)?;
    let cmd = tokens[slash_idx].to_ascii_lowercase();
    let mut consumed = vec![slash_idx];
    let next_tok = tokens.get(slash_idx + 1).copied();

    let (hint, label, summary): (CommandActionHint, &str, &str) = match cmd.as_str() {
        "/pdf" => (
            CommandActionHint::ConvertDocToPdf,
            "Export -> PDF (.pdf)",
            "Wrap matched doc, image, or sheet into a clean PDF",
        ),
        "/docx" | "/word" => (
            CommandActionHint::ConvertPdfToDocx,
            "Extract text to Word (.docx)",
            "Extract readable paragraphs into an editable .docx",
        ),
        "/txt" | "/text" => (
            CommandActionHint::ConvertPdfToTxt,
            "Extract -> Text (.txt)",
            "Extract clean plain text file into cache",
        ),
        "/png" => (
            CommandActionHint::ConvertPdfToPng,
            "Render -> PNG",
            "Render PDF page or convert image cleanly to PNG",
        ),
        "/pages" | "/allpng" => (
            CommandActionHint::RenderAllPdfPagesPng,
            "All Pages -> PNG (.zip)",
            "Render up to 12 PDF pages as PNGs inside a zip archive",
        ),
        "/jpg" | "/jpeg" => (
            CommandActionHint::ConvertImage {
                format: ImageOutputFormat::Jpg,
            },
            "Compact JPG",
            "Convert to clean JPEG & strip EXIF metadata",
        ),
        "/webp" => (
            CommandActionHint::ConvertImage {
                format: ImageOutputFormat::Webp,
            },
            "Convert -> WebP",
            "Convert to lightweight WebP & strip EXIF metadata",
        ),
        "/nobg" | "/transparent" => (
            CommandActionHint::StripBackground,
            "Strip Background (.png)",
            "Remove solid outer matte -> transparent PNG",
        ),
        "/compress" | "/shrink" => (
            CommandActionHint::CompressPdf,
            "Compress & Stage",
            "Create lightweight compressed PDF or JPEG copy",
        ),
        "/resize" => {
            let px = next_tok
                .and_then(|t| t.trim_end_matches("px").parse::<u32>().ok())
                .filter(|v| (128..=4096).contains(v));
            if px.is_some() {
                consumed.push(slash_idx + 1);
            }
            let dim = px.unwrap_or(1280);
            let remaining = tokens
                .iter()
                .enumerate()
                .filter(|(idx, _)| !consumed.contains(idx))
                .map(|(_, tok)| *tok)
                .collect::<Vec<_>>()
                .join(" ");
            let clean = if remaining.trim().is_empty() {
                String::new()
            } else {
                strip_action_clauses(&remaining, &[])
            };
            return Some(ParsedCommandIntent {
                raw_query: raw.to_string(),
                clean_search_query: clean,
                action_hint: Some(CommandActionHint::ResizeImage { max_dimension: dim }),
                action_label: Some(format!("Resize {dim}px")),
                action_summary: Some("Resize cleanly & strip EXIF metadata".to_string()),
            });
        }
        "/800" => (
            CommandActionHint::ResizeImage { max_dimension: 800 },
            "Resize 800px",
            "Resize to 800px width & strip EXIF metadata",
        ),
        "/1280" => (
            CommandActionHint::ResizeImage {
                max_dimension: 1280,
            },
            "Resize 1280px",
            "Resize to 1280px width & strip EXIF metadata",
        ),
        "/split" => {
            let mut range = "1".to_string();
            if let Some(first_tok) = next_tok {
                if first_tok
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '-' || c == ',')
                {
                    consumed.push(slash_idx + 1);
                    let mid = tokens.get(slash_idx + 2).copied().unwrap_or("");
                    let end = tokens.get(slash_idx + 3).copied().unwrap_or("");
                    if (mid.eq_ignore_ascii_case("to")
                        || mid.eq_ignore_ascii_case("through")
                        || mid == "-")
                        && !end.is_empty()
                        && end.chars().all(|c| c.is_ascii_digit())
                    {
                        consumed.push(slash_idx + 2);
                        consumed.push(slash_idx + 3);
                        range = format!("{first_tok}-{end}");
                    } else {
                        range = first_tok.to_string();
                    }
                }
            }
            let remaining = tokens
                .iter()
                .enumerate()
                .filter(|(i, _)| !consumed.contains(i))
                .map(|(_, t)| *t)
                .collect::<Vec<_>>()
                .join(" ");
            let clean = if remaining.trim().is_empty() {
                String::new()
            } else {
                strip_action_clauses(&remaining, &[])
            };
            return Some(ParsedCommandIntent {
                raw_query: raw.to_string(),
                clean_search_query: clean,
                action_hint: Some(CommandActionHint::SplitPdf {
                    page_range: range.clone(),
                }),
                action_label: Some(format!("Split pages {range} (.pdf)")),
                action_summary: Some("Extract lossless vector PDF pages".to_string()),
            });
        }
        "/slice" => {
            let remaining: String = tokens
                .iter()
                .enumerate()
                .filter(|(i, _)| !consumed.contains(i))
                .map(|(_, t)| *t)
                .collect::<Vec<_>>()
                .join(" ");
            let clean = if remaining.trim().is_empty() {
                String::new()
            } else {
                strip_action_clauses(&remaining, &[])
            };
            return Some(ParsedCommandIntent {
                raw_query: raw.to_string(),
                clean_search_query: clean.clone(),
                action_hint: Some(CommandActionHint::SliceSpreadsheet {
                    filter_query: clean,
                }),
                action_label: Some("Slice Rows (.csv)".to_string()),
                action_summary: Some("Extract matching spreadsheet rows cleanly".to_string()),
            });
        }
        "/zip" => (
            CommandActionHint::ZipBundle,
            "Bundle to .zip",
            "Pack matched files cleanly into a zip archive",
        ),
        "/merge" => (
            CommandActionHint::MergePdfs,
            "Merge PDFs",
            "Combine multiple matched PDFs cleanly",
        ),
        "/imgpdf" | "/receipts" => (
            CommandActionHint::ImagesToPdf,
            "Images -> PDF",
            "Wrap selected images into a clean PDF",
        ),
        "/rename" => {
            let target = next_tok.unwrap_or("").trim();
            if target.is_empty() {
                return None;
            }
            consumed.push(slash_idx + 1);
            let clean: String = tokens
                .iter()
                .enumerate()
                .filter(|(i, _)| !consumed.contains(i))
                .map(|(_, t)| *t)
                .collect::<Vec<_>>()
                .join(" ");
            return Some(ParsedCommandIntent {
                raw_query: raw.to_string(),
                clean_search_query: clean,
                action_hint: Some(CommandActionHint::StageRenamedCopy {
                    new_filename: target.to_string(),
                }),
                action_label: Some(format!("Stage copy as {target}")),
                action_summary: Some(
                    "Stages a cleanly named copy without editing original".to_string(),
                ),
            });
        }
        _ => return None,
    };

    let remaining: String = tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| !consumed.contains(i))
        .map(|(_, t)| *t)
        .collect::<Vec<_>>()
        .join(" ");
    let clean = if remaining.trim().is_empty() {
        String::new()
    } else {
        strip_action_clauses(&remaining, &[])
    };
    Some(ParsedCommandIntent {
        raw_query: raw.to_string(),
        clean_search_query: clean,
        action_hint: Some(hint),
        action_label: Some(label.to_string()),
        action_summary: Some(summary.to_string()),
    })
}

/// Map a parsed `CommandActionHint` onto a concrete `TransformAction` if compatible with `extension`.
pub fn resolve_transform_for_file(
    hint: &CommandActionHint,
    extension: &str,
    active_query: &str,
) -> Option<TransformAction> {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    match hint {
        CommandActionHint::ConvertPdfToDocx if ext == "pdf" => Some(TransformAction::PdfToDocx),
        CommandActionHint::ConvertPdfToDocx | CommandActionHint::ConvertTextToDocx
            if matches!(
                ext.as_str(),
                "md" | "markdown" | "txt" | "log" | "json" | "html" | "htm" | "xml"
            ) =>
        {
            Some(TransformAction::TextToDocx)
        }
        CommandActionHint::ConvertPdfToTxt if ext == "pdf" => Some(TransformAction::PdfToTxt),
        CommandActionHint::ConvertPdfToTxt
            if matches!(
                ext.as_str(),
                "docx" | "md" | "markdown" | "txt" | "log" | "html" | "htm" | "xml"
            ) =>
        {
            Some(TransformAction::DocToText)
        }
        CommandActionHint::ConvertPdfToPng if ext == "pdf" => {
            Some(TransformAction::PdfToPng { page_index: 0 })
        }
        CommandActionHint::RenderAllPdfPagesPng if ext == "pdf" => {
            Some(TransformAction::PdfPagesToPngZip)
        }
        CommandActionHint::ConvertPdfToPng if matches!(ext.as_str(), "jpg" | "jpeg" | "webp") => {
            Some(TransformAction::ImageConvert {
                format: ImageOutputFormat::Png,
                quality: 90,
            })
        }
        CommandActionHint::CompressPdf if ext == "pdf" => Some(TransformAction::PdfCompress),
        CommandActionHint::CompressPdf
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") =>
        {
            Some(TransformAction::ImageConvert {
                format: ImageOutputFormat::Jpg,
                quality: 76,
            })
        }
        CommandActionHint::SplitPdf { page_range } if ext == "pdf" => {
            Some(TransformAction::PdfSplit {
                page_range: page_range.clone(),
            })
        }
        CommandActionHint::ConvertDocToPdf
            if matches!(
                ext.as_str(),
                "docx"
                    | "md"
                    | "markdown"
                    | "txt"
                    | "log"
                    | "json"
                    | "ts"
                    | "tsx"
                    | "js"
                    | "jsx"
                    | "rs"
                    | "py"
                    | "html"
                    | "htm"
            ) =>
        {
            Some(TransformAction::DocToPdf)
        }
        CommandActionHint::ConvertDocToPdf
        | CommandActionHint::ConvertImageToPdf
        | CommandActionHint::ImagesToPdf
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") =>
        {
            Some(TransformAction::ImageToPdf)
        }
        CommandActionHint::ConvertDocToPdf
            if matches!(ext.as_str(), "csv" | "tsv" | "xlsx" | "xls" | "ods") =>
        {
            Some(TransformAction::SpreadsheetToPdf {
                filter_query: active_query.trim().to_string(),
                max_rows: 160,
            })
        }
        CommandActionHint::ConvertSpreadsheetToPdf { filter_query }
            if matches!(ext.as_str(), "csv" | "tsv" | "xlsx" | "xls" | "ods") =>
        {
            let q = if filter_query.trim().is_empty() {
                active_query.trim().to_string()
            } else {
                filter_query.trim().to_string()
            };
            Some(TransformAction::SpreadsheetToPdf {
                filter_query: q,
                max_rows: 160,
            })
        }
        CommandActionHint::ResizeImage { max_dimension }
            if matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif"
            ) =>
        {
            Some(TransformAction::ImageResize {
                max_dimension: *max_dimension,
            })
        }
        CommandActionHint::ConvertImage { format }
            if matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif"
            ) =>
        {
            Some(TransformAction::ImageConvert {
                format: *format,
                quality: 80,
            })
        }
        CommandActionHint::StripBackground
            if matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif"
            ) =>
        {
            Some(TransformAction::ImageStripBackground)
        }
        CommandActionHint::SliceSpreadsheet { filter_query }
            if matches!(ext.as_str(), "csv" | "tsv" | "xlsx" | "xls" | "ods") =>
        {
            let q = if filter_query.trim().is_empty() {
                active_query.trim().to_string()
            } else {
                filter_query.trim().to_string()
            };
            Some(TransformAction::SpreadsheetSlice {
                filter_query: q,
                max_rows: 250,
            })
        }
        CommandActionHint::StageRenamedCopy { new_filename } => {
            Some(TransformAction::StageRenamedCopy {
                new_filename: new_filename.clone(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compound_voice_and_typed_actions() {
        let p1 = parse_command_intent("find my latest resume convert pdf to docx and stage it");
        assert_eq!(p1.clean_search_query, "my latest resume");
        assert_eq!(p1.action_hint, Some(CommandActionHint::ConvertPdfToDocx));

        let p2 = parse_command_intent("split pages 1 to 3 of Q4 board deck");
        assert_eq!(p2.clean_search_query, "Q4 board deck");
        assert_eq!(
            p2.action_hint,
            Some(CommandActionHint::SplitPdf {
                page_range: "1-3".to_string()
            })
        );

        let p3 = parse_command_intent("remove background from company signature png");
        assert_eq!(p3.clean_search_query, "company signature png");
        assert_eq!(p3.action_hint, Some(CommandActionHint::StripBackground));

        let p4 = parse_command_intent("zip q4 vendor invoices");
        assert_eq!(p4.clean_search_query, "q4 vendor invoices");
        assert_eq!(p4.action_hint, Some(CommandActionHint::ZipBundle));

        let s1 = parse_command_intent("Q4 travel receipt /pdf");
        assert_eq!(s1.clean_search_query, "Q4 travel receipt");
        assert_eq!(s1.action_hint, Some(CommandActionHint::ConvertDocToPdf));
        assert_eq!(
            resolve_transform_for_file(s1.action_hint.as_ref().unwrap(), "png", ""),
            Some(TransformAction::ImageToPdf)
        );
        assert_eq!(
            resolve_transform_for_file(s1.action_hint.as_ref().unwrap(), "xlsx", "8849"),
            Some(TransformAction::SpreadsheetToPdf {
                filter_query: "8849".to_string(),
                max_rows: 160
            })
        );

        let s2 = parse_command_intent("/resize 800 hero banner");
        assert_eq!(s2.clean_search_query, "hero banner");
        assert_eq!(
            s2.action_hint,
            Some(CommandActionHint::ResizeImage { max_dimension: 800 })
        );
        assert_eq!(s2.action_label.as_deref(), Some("Resize 800px"));

        let s2_custom = parse_command_intent("/resize 512 hero banner");
        assert_eq!(s2_custom.clean_search_query, "hero banner");
        assert_eq!(
            s2_custom.action_hint,
            Some(CommandActionHint::ResizeImage { max_dimension: 512 })
        );
        assert_eq!(s2_custom.action_label.as_deref(), Some("Resize 512px"));

        let s3 = parse_command_intent("quarterly ledger /txt");
        assert_eq!(s3.clean_search_query, "quarterly ledger");
        assert_eq!(s3.action_hint, Some(CommandActionHint::ConvertPdfToTxt));

        let s4 = parse_command_intent("Q4 contract /split 1 to 3 and copy it");
        assert_eq!(s4.clean_search_query, "Q4 contract");
        assert_eq!(
            s4.action_hint,
            Some(CommandActionHint::SplitPdf {
                page_range: "1-3".to_string()
            })
        );

        let s5 = parse_command_intent("extract text from vendor invoice");
        assert_eq!(s5.clean_search_query, "vendor invoice");
        assert_eq!(s5.action_hint, Some(CommandActionHint::ConvertPdfToTxt));

        let g1 = parse_command_intent("customer zip code table california");
        assert_eq!(g1.action_hint, None);
        assert_eq!(g1.clean_search_query, "customer zip code table california");

        let g2 = parse_command_intent("compressed air compressor maintenance manual");
        assert_eq!(g2.action_hint, None);
    }
}
