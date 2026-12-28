//! Document & tabular file parsers (strictly read-only).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use calamine::{open_workbook_auto, Data, Reader};
use pdfium_render::prelude::*;
use quick_xml::events::Event;
use quick_xml::Reader as XmlReader;
use zip::ZipArchive;

use crate::indexer::{MAX_CONTENT_BYTES, MAX_SPREADSHEET_ROWS};
use crate::{FiloError, Result};

/// Supported v1 deep-content file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportedFormat {
    Pdf,
    Docx,
    Spreadsheet,
    Csv,
    PlainText,
    Image,
    MetadataOnly,
}

/// Structured spreadsheet cell preserving sheet, column header, row index, and value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabularCell {
    pub sheet_name: String,
    pub row_index: usize,
    pub col_header: String,
    pub cell_value: String,
}

/// Extracted text chunks and structured spreadsheet cells for a single file.
#[derive(Debug, Default, Clone)]
pub struct ParsedDocument {
    pub chunks: Vec<String>,
    pub tabular_cells: Vec<TabularCell>,
    pub warnings: Vec<String>,
}

/// Classify a file extension for v1 parsing (`calamine`, `csv`, `pdfium-render`, `zip`/`quick-xml`, text).
pub fn classify_extension(path: &Path) -> SupportedFormat {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    match ext.as_str() {
        "pdf" => SupportedFormat::Pdf,
        "docx" => SupportedFormat::Docx,
        "xlsx" | "xls" => SupportedFormat::Spreadsheet,
        "csv" => SupportedFormat::Csv,
        "txt" | "md" | "markdown" | "json" | "log" | "yaml" | "yml" | "toml" => {
            SupportedFormat::PlainText
        }
        _ if crate::ocr::is_image_extension(&ext) => SupportedFormat::Image,
        _ => SupportedFormat::MetadataOnly,
    }
}

/// Parse a file read-only while enforcing the 50 MB size cap, 50,000-row spreadsheet cap,
/// and built-in local OCR on images and scanned PDF pages.
pub fn parse_file(
    path: &Path,
    size_bytes: u64,
    pdfium_dir: Option<&Path>,
) -> Result<ParsedDocument> {
    parse_file_with_options(path, size_bytes, pdfium_dir, true)
}

/// Read-only parser entry point allowing callers to enable or disable local Vision OCR.
pub fn parse_file_with_options(
    path: &Path,
    size_bytes: u64,
    pdfium_dir: Option<&Path>,
    ocr_enabled: bool,
) -> Result<ParsedDocument> {
    if size_bytes > MAX_CONTENT_BYTES {
        return Ok(ParsedDocument {
            warnings: vec![format!(
                "skipped content extraction (>50MB): {}",
                path.display()
            )],
            ..Default::default()
        });
    }

    match classify_extension(path) {
        SupportedFormat::Spreadsheet => parse_excel(path),
        SupportedFormat::Csv => parse_csv(path),
        SupportedFormat::Pdf => parse_pdf(path, pdfium_dir, ocr_enabled),
        SupportedFormat::Docx => parse_docx(path),
        SupportedFormat::PlainText => parse_plain_text(path),
        SupportedFormat::Image => {
            if ocr_enabled {
                parse_image(path, size_bytes)
            } else {
                Ok(ParsedDocument::default())
            }
        }
        SupportedFormat::MetadataOnly => Ok(ParsedDocument::default()),
    }
}

fn snap_chunk_boundary(chars: &[char], target_end: usize, min_end: usize) -> usize {
    if target_end >= chars.len() {
        return chars.len();
    }
    let search_start = min_end.min(target_end);
    // Prefer paragraph/sentence boundaries first, then word whitespace so tokens never split mid-word.
    for i in (search_start..target_end).rev() {
        if chars[i] == '\n' {
            return i + 1;
        }
    }
    for i in (search_start..target_end).rev() {
        if i + 1 < chars.len()
            && matches!(chars[i], '.' | '!' | '?')
            && chars[i + 1].is_whitespace()
        {
            return i + 1;
        }
    }
    for i in (search_start..target_end).rev() {
        if chars[i].is_whitespace() {
            return i + 1;
        }
    }
    target_end
}

fn chunk_text(text: &str, max_chars: usize, overlap: usize) -> Vec<String> {
    let cleaned = text.trim();
    if cleaned.is_empty() {
        return Vec::new();
    }

    let chars: Vec<char> = cleaned.chars().collect();
    if chars.len() <= max_chars {
        return vec![cleaned.to_string()];
    }

    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < chars.len() {
        let raw_end = (start + max_chars).min(chars.len());
        let min_end = (start + (max_chars * 2) / 3).min(raw_end);
        let end = snap_chunk_boundary(&chars, raw_end, min_end);

        let segment: String = chars[start..end].iter().collect();
        let trimmed = segment.trim();
        if !trimmed.is_empty() {
            chunks.push(trimmed.to_string());
        }
        if end >= chars.len() {
            break;
        }

        let mut next_start = end.saturating_sub(overlap);
        while next_start > start
            && next_start < chars.len()
            && !chars[next_start - 1].is_whitespace()
        {
            next_start += 1;
        }
        if next_start <= start || next_start >= end {
            next_start = end;
        }
        start = next_start;
    }
    chunks
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract().abs() < f64::EPSILON {
                format!("{f:.0}")
            } else {
                f.to_string()
            }
        }
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
        Data::Error(e) => format!("{e:?}"),
    }
}

fn default_col_name(idx: usize) -> String {
    format!("Col_{}", idx + 1)
}

fn parse_excel(path: &Path) -> Result<ParsedDocument> {
    // Verify read-only access upfront.
    let _ro_guard = File::open(path)?;
    let mut workbook = match open_workbook_auto(path) {
        Ok(wb) => wb,
        Err(err) => {
            return Ok(ParsedDocument {
                warnings: vec![format!("excel parse failed: {err}")],
                ..Default::default()
            });
        }
    };

    let mut doc = ParsedDocument::default();
    let mut total_rows_indexed = 0usize;
    let sheet_names = workbook.sheet_names();

    for sheet_name in sheet_names {
        if total_rows_indexed >= MAX_SPREADSHEET_ROWS {
            break;
        }
        let Ok(range) = workbook.worksheet_range(&sheet_name) else {
            continue;
        };

        let mut rows_iter = range.rows().enumerate();
        let mut headers: Vec<String> = Vec::new();
        let mut summary_headers: Vec<String> = Vec::new();

        // Find first non-empty row as column headers.
        for (idx, row) in rows_iter.by_ref() {
            let values: Vec<String> = row.iter().map(cell_to_string).collect();
            if values.iter().any(|v| !v.is_empty()) {
                headers = values
                    .iter()
                    .enumerate()
                    .map(|(c, v)| {
                        if v.is_empty() {
                            default_col_name(c)
                        } else {
                            v.clone()
                        }
                    })
                    .collect();
                summary_headers = headers.clone();
                // Also index header cells on their actual 1-based row.
                for (c, val) in values.into_iter().enumerate() {
                    if !val.is_empty() {
                        doc.tabular_cells.push(TabularCell {
                            sheet_name: sheet_name.clone(),
                            row_index: idx + 1,
                            col_header: headers[c].clone(),
                            cell_value: val,
                        });
                    }
                }
                total_rows_indexed += 1;
                break;
            }
        }

        if !summary_headers.is_empty() {
            doc.chunks.push(format!(
                "Spreadsheet sheet '{sheet_name}' columns: {}",
                summary_headers.join(", ")
            ));
        }

        for (idx, row) in rows_iter {
            if total_rows_indexed >= MAX_SPREADSHEET_ROWS {
                doc.warnings.push(format!(
                    "capped spreadsheet row indexing at {MAX_SPREADSHEET_ROWS} rows"
                ));
                break;
            }

            let mut row_has_data = false;
            for (c, cell) in row.iter().enumerate() {
                let value = cell_to_string(cell);
                if value.is_empty() {
                    continue;
                }
                row_has_data = true;
                let col_header = headers
                    .get(c)
                    .cloned()
                    .unwrap_or_else(|| default_col_name(c));
                doc.tabular_cells.push(TabularCell {
                    sheet_name: sheet_name.clone(),
                    row_index: idx + 1,
                    col_header,
                    cell_value: value,
                });
            }
            if row_has_data {
                total_rows_indexed += 1;
            }
        }
    }

    Ok(doc)
}

fn parse_csv(path: &Path) -> Result<ParsedDocument> {
    let file = File::open(path)?;
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(file);

    let mut doc = ParsedDocument::default();
    let mut headers: Vec<String> = Vec::new();
    let sheet_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("CSV")
        .to_string();

    for (idx, record) in reader.records().enumerate() {
        if idx >= MAX_SPREADSHEET_ROWS {
            doc.warnings.push(format!(
                "capped CSV row indexing at {MAX_SPREADSHEET_ROWS} rows"
            ));
            break;
        }
        let Ok(row) = record else {
            continue;
        };

        if headers.is_empty() {
            headers = row
                .iter()
                .enumerate()
                .map(|(c, v)| {
                    let trimmed = v.trim();
                    if trimmed.is_empty() {
                        default_col_name(c)
                    } else {
                        trimmed.to_string()
                    }
                })
                .collect();
            if !headers.is_empty() {
                doc.chunks.push(format!(
                    "CSV '{sheet_name}' columns: {}",
                    headers.join(", ")
                ));
            }
            continue;
        }

        for (c, raw_val) in row.iter().enumerate() {
            let val = raw_val.trim();
            if val.is_empty() {
                continue;
            }
            let col_header = headers
                .get(c)
                .cloned()
                .unwrap_or_else(|| default_col_name(c));
            doc.tabular_cells.push(TabularCell {
                sheet_name: sheet_name.clone(),
                row_index: idx + 1,
                col_header,
                cell_value: val.to_string(),
            });
        }
    }

    Ok(doc)
}

fn find_pdfium_library(explicit_dir: Option<&Path>) -> Option<PathBuf> {
    let lib_name = Pdfium::pdfium_platform_library_name();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(dir) = explicit_dir {
        candidates.push(dir.join(&lib_name));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join(&lib_name));
            candidates.push(parent.join("../Resources").join(&lib_name));
            candidates.push(parent.join("../Resources/resources").join(&lib_name));
        }
    }
    candidates.push(PathBuf::from("desktop/src-tauri/resources").join(&lib_name));
    candidates.push(PathBuf::from("resources").join(&lib_name));

    candidates.into_iter().find(|p| p.exists())
}

const MIN_NATIVE_PDF_ALNUM: usize = 16;
const MAX_OCR_PDF_PAGES: usize = 20;
const PDF_OCR_TARGET_WIDTH: i32 = 1600;
const PDF_OCR_MAX_HEIGHT: i32 = 2400;

fn parse_image(path: &Path, size_bytes: u64) -> Result<ParsedDocument> {
    if size_bytes > crate::ocr::MAX_OCR_IMAGE_BYTES {
        return Ok(ParsedDocument {
            warnings: vec![format!("skipped OCR (>25MB image cap): {}", path.display())],
            ..Default::default()
        });
    }

    let extracted = crate::ocr::recognize_image_file(path)?;
    let trimmed = extracted.trim();
    if trimmed.is_empty() {
        return Ok(ParsedDocument::default());
    }

    Ok(ParsedDocument {
        chunks: chunk_text(trimmed, 720, 96),
        ..Default::default()
    })
}

pub(crate) fn acquire_pdfium(pdfium_dir: Option<&Path>) -> Option<Pdfium> {
    use pdfium_render::prelude::PdfiumError;
    static PDFIUM_INIT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = PDFIUM_INIT_LOCK.lock().ok()?;

    let bindings = if let Some(lib_path) = find_pdfium_library(pdfium_dir) {
        Pdfium::bind_to_library(lib_path)
    } else {
        Pdfium::bind_to_system_library()
    };

    match bindings {
        Ok(b) => Some(Pdfium::new(b)),
        Err(PdfiumError::PdfiumLibraryBindingsAlreadyInitialized) => Some(Pdfium::default()),
        Err(_) => None,
    }
}

fn parse_pdf(path: &Path, pdfium_dir: Option<&Path>, ocr_enabled: bool) -> Result<ParsedDocument> {
    use pdfium_render::prelude::{PdfBitmapFormat, PdfRenderConfig};

    let _ro_guard = File::open(path)?;

    let Some(pdfium) = acquire_pdfium(pdfium_dir) else {
        return Ok(ParsedDocument {
            warnings: vec![format!(
                "libpdfium unavailable; indexed metadata only for {}",
                path.display()
            )],
            ..Default::default()
        });
    };
    let Ok(document) = pdfium.load_pdf_from_file(path, None) else {
        return Ok(ParsedDocument {
            warnings: vec![format!("could not decode PDF: {}", path.display())],
            ..Default::default()
        });
    };

    let mut doc = ParsedDocument::default();
    let mut ocr_pages = 0usize;
    let render_cfg = PdfRenderConfig::new()
        .set_target_width(PDF_OCR_TARGET_WIDTH)
        .set_maximum_width(PDF_OCR_TARGET_WIDTH)
        .set_maximum_height(PDF_OCR_MAX_HEIGHT)
        .set_format(PdfBitmapFormat::BGRA);

    for (page_idx, page) in document.pages().iter().enumerate() {
        let raw_text = page.text().map(|tp| tp.all()).unwrap_or_default();
        let trimmed = raw_text.trim();
        let alnum_count = trimmed.chars().filter(|c| c.is_alphanumeric()).count();

        if alnum_count >= MIN_NATIVE_PDF_ALNUM {
            let prefixed = format!("Page {} · {trimmed}", page_idx + 1);
            doc.chunks.extend(chunk_text(&prefixed, 720, 96));
            continue;
        }

        if ocr_enabled && ocr_pages < MAX_OCR_PDF_PAGES {
            if let Ok(bitmap) = page.render_with_config(&render_cfg) {
                let width = bitmap.width().max(0) as u32;
                let height = bitmap.height().max(0) as u32;
                let rgba = bitmap.as_rgba_bytes();
                drop(bitmap);

                if let Ok(ocr_text) = crate::ocr::recognize_rgba_bytes(width, height, &rgba) {
                    let ocr_trimmed = ocr_text.trim();
                    if !ocr_trimmed.is_empty() {
                        let prefixed = format!("Page {} (OCR) · {ocr_trimmed}", page_idx + 1);
                        doc.chunks.extend(chunk_text(&prefixed, 720, 96));
                    }
                }
                ocr_pages += 1;
                continue;
            }
        }

        if !trimmed.is_empty() {
            let prefixed = format!("Page {} · {trimmed}", page_idx + 1);
            doc.chunks.extend(chunk_text(&prefixed, 720, 96));
        }
    }

    Ok(doc)
}

/// Extract clean, non-overlapping document lines for file transforms (PDF -> Word/TXT, Docs -> PDF).
/// Unlike `parse_file`, this omits RAG chunk overlap (`96` chars) and `"Page N · "` prefixes so
/// exported documents contain zero repeated paragraphs or synthetic headers.
pub fn extract_clean_document_lines(
    path: &Path,
    size_bytes: u64,
    pdfium_dir: Option<&Path>,
) -> Result<Vec<String>> {
    if size_bytes > MAX_CONTENT_BYTES {
        return Err(FiloError::InvalidArgument(
            "File exceeds 50 MB read-only conversion limit".to_string(),
        ));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    match ext.as_str() {
        "pdf" => {
            use pdfium_render::prelude::{PdfBitmapFormat, PdfRenderConfig};
            let _ro_guard = File::open(path)?;
            let pdfium = acquire_pdfium(pdfium_dir).ok_or_else(|| {
                FiloError::InvalidArgument(
                    "PDF renderer (libpdfium) is not available on this host".to_string(),
                )
            })?;
            let document = pdfium
                .load_pdf_from_file(path, None)
                .map_err(|e| FiloError::InvalidArgument(format!("could not open PDF: {e}")))?;
            let render_cfg = PdfRenderConfig::new()
                .set_target_width(PDF_OCR_TARGET_WIDTH)
                .set_maximum_width(PDF_OCR_TARGET_WIDTH)
                .set_maximum_height(PDF_OCR_MAX_HEIGHT)
                .set_format(PdfBitmapFormat::BGRA);

            for page in document.pages().iter() {
                let raw_text = page.text().map(|tp| tp.all()).unwrap_or_default();
                let trimmed = raw_text.trim();
                let alnum_count = trimmed.chars().filter(|c| c.is_alphanumeric()).count();
                let page_text = if alnum_count >= MIN_NATIVE_PDF_ALNUM {
                    trimmed.to_string()
                } else if let Ok(bitmap) = page.render_with_config(&render_cfg) {
                    let width = bitmap.width().max(0) as u32;
                    let height = bitmap.height().max(0) as u32;
                    let rgba = bitmap.as_rgba_bytes();
                    drop(bitmap);
                    crate::ocr::recognize_rgba_bytes(width, height, &rgba)
                        .ok()
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or_else(|| trimmed.to_string())
                } else {
                    trimmed.to_string()
                };
                for raw_line in page_text.lines() {
                    let clean = raw_line.trim();
                    if !clean.is_empty() {
                        lines.push(clean.to_string());
                    }
                }
            }
        }
        "docx" => {
            let file = File::open(path)?;
            let mut archive = ZipArchive::new(file).map_err(|_| {
                FiloError::InvalidArgument(format!("invalid .docx archive: {}", path.display()))
            })?;
            let mut xml_names: Vec<String> = Vec::new();
            for i in 0..archive.len() {
                if let Ok(entry) = archive.by_index(i) {
                    let name = entry.name().to_string();
                    if name == "word/document.xml"
                        || name == "word/footnotes.xml"
                        || (name.starts_with("word/header") && name.ends_with(".xml"))
                        || (name.starts_with("word/footer") && name.ends_with(".xml"))
                    {
                        xml_names.push(name);
                    }
                }
            }
            xml_names.sort();
            for name in xml_names {
                if let Ok(mut entry) = archive.by_name(&name) {
                    let mut bytes = Vec::new();
                    if entry.read_to_end(&mut bytes).is_ok() {
                        for raw_line in extract_word_xml_text(&bytes).lines() {
                            let clean = raw_line.trim();
                            if !clean.is_empty() {
                                lines.push(clean.to_string());
                            }
                        }
                    }
                }
            }
        }
        "txt" | "md" | "markdown" | "log" | "json" | "yaml" | "yml" | "toml" | "html" | "htm"
        | "rs" | "py" | "ts" | "tsx" | "js" | "jsx" => {
            let file = File::open(path)?;
            let mut bytes = Vec::new();
            file.take(MAX_PLAINTEXT_PARSE_BYTES)
                .read_to_end(&mut bytes)?;
            for raw_line in String::from_utf8_lossy(&bytes).lines() {
                let clean = raw_line.trim();
                if !clean.is_empty() {
                    lines.push(clean.to_string());
                }
            }
        }
        "doc" => {
            return Err(FiloError::InvalidArgument(
                "Legacy binary .doc files cannot be converted offline — save as .docx first."
                    .to_string(),
            ));
        }
        _ => {
            return Err(FiloError::InvalidArgument(format!(
                "Text conversion is not supported for .{ext} files"
            )));
        }
    }

    if lines.is_empty() {
        return Err(FiloError::InvalidArgument(format!(
            "No extractable text found in {}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("document")
        )));
    }
    Ok(lines)
}

fn extract_word_xml_text(xml_bytes: &[u8]) -> String {
    let mut reader = XmlReader::from_reader(xml_bytes);
    reader.config_mut().trim_text(false);
    let mut out = String::new();
    let mut in_text_node = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = e.local_name();
                let local = name.as_ref();
                if local == "t" {
                    in_text_node = true;
                } else if local == "p" && !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name();
                let local = name.as_ref();
                if local == "br" || local == "cr" {
                    out.push('\n');
                } else if local == "tab" {
                    out.push(' ');
                }
            }
            Ok(Event::Text(e)) if in_text_node => {
                let raw: &str = e.as_ref();
                if let Ok(unescaped) = quick_xml::escape::unescape(raw) {
                    out.push_str(&unescaped);
                } else {
                    out.push_str(raw);
                }
            }
            Ok(Event::End(e)) => {
                if e.local_name().as_ref() == "t" {
                    in_text_node = false;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn parse_docx(path: &Path) -> Result<ParsedDocument> {
    let file = File::open(path)?;
    let Ok(mut archive) = ZipArchive::new(file) else {
        return Ok(ParsedDocument {
            warnings: vec![format!("invalid docx zip container: {}", path.display())],
            ..Default::default()
        });
    };

    let mut full_text = String::new();
    let mut xml_names: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let name = entry.name().to_string();
            if name == "word/document.xml"
                || (name.starts_with("word/header") && name.ends_with(".xml"))
                || (name.starts_with("word/footer") && name.ends_with(".xml"))
            {
                xml_names.push(name);
            }
        }
    }
    xml_names.sort();

    for name in xml_names {
        if let Ok(mut entry) = archive.by_name(&name) {
            let mut bytes = Vec::new();
            if entry.read_to_end(&mut bytes).is_ok() {
                let part = extract_word_xml_text(&bytes);
                if !part.trim().is_empty() {
                    if !full_text.is_empty() {
                        full_text.push('\n');
                    }
                    full_text.push_str(part.trim());
                }
            }
        }
    }

    Ok(ParsedDocument {
        chunks: chunk_text(&full_text, 720, 96),
        ..Default::default()
    })
}

/// Bound plain-text extraction at 2 MB so large logs/JSON dumps never stall indexing.
const MAX_PLAINTEXT_PARSE_BYTES: u64 = 2 * 1024 * 1024;

fn parse_plain_text(path: &Path) -> Result<ParsedDocument> {
    let file = File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_PLAINTEXT_PARSE_BYTES)
        .read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(ParsedDocument {
        chunks: chunk_text(&text, 720, 96),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn parses_csv_preserving_sheet_row_col_context() {
        let mut tmp = NamedTempFile::with_suffix(".csv").expect("create csv");
        writeln!(tmp, "Invoice_ID,Vendor,Amount").unwrap();
        writeln!(tmp, "8849,Northwind,1250.00").unwrap();

        let parsed = parse_file(tmp.path(), 64, None).expect("parse csv");
        assert!(parsed.tabular_cells.iter().any(|c| {
            c.col_header == "Invoice_ID" && c.cell_value == "8849" && c.row_index == 2
        }));
    }

    #[test]
    fn skips_content_above_50mb_cap() {
        let tmp = NamedTempFile::with_suffix(".txt").expect("create txt");
        let parsed = parse_file(tmp.path(), MAX_CONTENT_BYTES + 1, None).expect("parse capped");
        assert!(parsed.chunks.is_empty());
        assert_eq!(parsed.warnings.len(), 1);
    }

    #[test]
    fn parses_real_docx_xml_read_only() {
        use std::io::Write;
        let tmp = NamedTempFile::with_suffix(".docx").expect("create docx");
        {
            let file = std::fs::File::create(tmp.path()).expect("open for zip write");
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("word/document.xml", options).unwrap();
            zip.write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
                <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
                  <w:body><w:p><w:r><w:t>Master Vendor Agreement 2026</w:t></w:r></w:p></w:body>
                </w:document>"#,
            )
            .unwrap();
            zip.finish().unwrap();
        }
        let parsed = parse_file(tmp.path(), 1024, None).expect("parse docx");
        assert_eq!(parsed.chunks.len(), 1);
        assert!(parsed.chunks[0].contains("Master Vendor Agreement 2026"));
    }

    #[test]
    fn parses_real_pdf_with_bundled_pdfium() {
        use std::io::Write;
        let mut tmp = NamedTempFile::with_suffix(".pdf").expect("create pdf");
        let pdf_bytes = b"%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >> endobj
4 0 obj << /Length 55 >> stream
BT /F1 12 Tf 72 720 Td (Signed Vendor Contract 8849) Tj ET
endstream endobj
5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj
xref
0 6
0000000000 65535 f 
0000000009 00000 n 
0000000058 00000 n 
0000000115 00000 n 
0000000241 00000 n 
0000000346 00000 n 
trailer << /Size 6 /Root 1 0 R >>
startxref
414
%%EOF
";
        tmp.write_all(pdf_bytes).unwrap();
        tmp.flush().unwrap();

        let pdfium_dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop/src-tauri/resources");
        if pdfium_dir.join("libpdfium.dylib").exists() {
            let parsed = parse_file(tmp.path(), pdf_bytes.len() as u64, Some(&pdfium_dir))
                .expect("parse pdf");
            assert!(
                parsed
                    .chunks
                    .iter()
                    .any(|c| c.contains("Signed Vendor Contract 8849")),
                "expected extracted PDF text, got {:?}",
                parsed.chunks
            );
        }
    }

    #[test]
    fn parses_standalone_png_and_scanned_image_only_pdf_with_ocr() {
        use image::{ImageBuffer, Rgba};
        use std::io::Write;

        let (width, height, rgba) =
            crate::ocr::tests::render_text_rgba(&["RECEIPT 9912", "HOTEL NORDIC"], 8, 48);

        // 1. Standalone PNG image test
        let img_file = NamedTempFile::with_suffix(".png").expect("create png");
        let img_buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_raw(width, height, rgba.clone()).expect("rgba buffer");
        img_buf.save(img_file.path()).expect("save png");
        let img_size = std::fs::metadata(img_file.path()).unwrap().len();
        let parsed_img = parse_file(img_file.path(), img_size, None).expect("parse png");
        let _ = &parsed_img;

        #[cfg(target_os = "macos")]
        assert!(
            parsed_img
                .chunks
                .iter()
                .any(|c| c.to_ascii_uppercase().contains("9912")),
            "expected PNG OCR chunk to include 9912, got {:?}",
            parsed_img.chunks
        );

        // 2. Scanned image-only PDF (zero /Font or BT text operators; pure RGB raster XObject)
        let pdfium_dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop/src-tauri/resources");
        if !pdfium_dir.join("libpdfium.dylib").exists() {
            return;
        }

        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        let (chunks, _) = rgba.as_chunks::<4>();
        for px in chunks {
            rgb.extend_from_slice(&px[..3]);
        }
        let img_obj_header = format!(
            "4 0 obj << /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >> stream\n",
            rgb.len()
        );
        let content_stream = "q 612 0 0 300 0 400 cm /Im0 Do Q";

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n");
        let off1 = pdf.len();
        pdf.extend_from_slice(b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n");
        let off2 = pdf.len();
        pdf.extend_from_slice(b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n");
        let off3 = pdf.len();
        pdf.extend_from_slice(
            b"3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >> endobj\n",
        );
        let off4 = pdf.len();
        pdf.extend_from_slice(img_obj_header.as_bytes());
        pdf.extend_from_slice(&rgb);
        pdf.extend_from_slice(b"\nendstream endobj\n");
        let off5 = pdf.len();
        pdf.extend_from_slice(
            format!(
                "5 0 obj << /Length {} >> stream\n{}\nendstream endobj\n",
                content_stream.len(),
                content_stream
            )
            .as_bytes(),
        );
        let xref_offset = pdf.len();
        pdf.extend_from_slice(
            format!(
                "xref\n0 6\n0000000000 65535 f \n{off1:010} 00000 n \n{off2:010} 00000 n \n{off3:010} 00000 n \n{off4:010} 00000 n \n{off5:010} 00000 n \ntrailer << /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
            )
            .as_bytes(),
        );

        let mut scan_pdf = NamedTempFile::with_suffix(".pdf").expect("create scanned pdf");
        scan_pdf.write_all(&pdf).unwrap();
        scan_pdf.flush().unwrap();

        let parsed_scan = parse_file(scan_pdf.path(), pdf.len() as u64, Some(&pdfium_dir))
            .expect("parse scanned pdf");
        let _ = &parsed_scan;

        #[cfg(target_os = "macos")]
        assert!(
            parsed_scan
                .chunks
                .iter()
                .any(|c| c.to_ascii_uppercase().contains("9912") && c.contains("(OCR)")),
            "expected scanned PDF OCR chunk to include 9912 & (OCR), got {:?}, warnings: {:?}",
            parsed_scan.chunks,
            parsed_scan.warnings
        );
    }
}
