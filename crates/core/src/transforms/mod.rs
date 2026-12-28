//! 100% Local Action Pipelines (`Transform -> Stage`).
//!
//! Strictly Read-Only on originals (`File::open`): every transformation writes a clean
//! ready-to-drop output inside `/tmp/filo-cache/transforms/` (or caller-provided cache dir).
//! Never edits, moves, or deletes user files, and makes zero external/cloud calls.

pub mod intent;

use std::collections::{HashSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use intent::{
    parse_command_intent, resolve_transform_for_file, CommandActionHint, ParsedCommandIntent,
};

use calamine::{open_workbook_auto, Reader};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::Writer;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::parsers::{acquire_pdfium, extract_clean_document_lines};
use crate::{default_cache_dir, FiloError, Result};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImageOutputFormat {
    Png,
    Jpg,
    Webp,
}

impl ImageOutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TransformAction {
    PdfToDocx,
    PdfToTxt,
    PdfToPng {
        #[serde(default)]
        page_index: usize,
    },
    PdfPagesToPngZip,
    PdfCompress,
    PdfSplit {
        page_range: String,
    },
    DocToPdf,
    DocToText,
    TextToDocx,
    ImageToPdf,
    ImageResize {
        max_dimension: u32,
    },
    ImageConvert {
        format: ImageOutputFormat,
        #[serde(default = "default_jpg_quality")]
        quality: u8,
    },
    ImageStripBackground {
        #[serde(default = "default_bg_tolerance")]
        tolerance: u8,
    },
    SpreadsheetSlice {
        #[serde(default)]
        filter_query: String,
        #[serde(default = "default_slice_rows")]
        max_rows: usize,
    },
    SpreadsheetToPdf {
        #[serde(default)]
        filter_query: String,
        #[serde(default = "default_slice_rows")]
        max_rows: usize,
    },
    StageRenamedCopy {
        new_filename: String,
    },
}

fn default_bg_tolerance() -> u8 {
    38
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BatchTransformAction {
    ZipBundle {
        #[serde(default)]
        archive_name: Option<String>,
    },
    MergePdfs {
        #[serde(default)]
        output_name: Option<String>,
    },
    ImagesToPdf {
        #[serde(default)]
        output_name: Option<String>,
    },
    StageRenamedBatch {
        prefix: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchTransformOutput {
    pub staged_path: String,
    pub all_staged_paths: Vec<String>,
    pub filename: String,
    pub extension: String,
    pub size_bytes: u64,
    pub action_label: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileMediaMeta {
    pub page_count: Option<usize>,
    pub dimensions: Option<(u32, u32)>,
    pub sheet_names: Vec<String>,
}

fn default_jpg_quality() -> u8 {
    78
}

fn default_slice_rows() -> usize {
    250
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TransformActionSpec {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub target_extension: String,
    pub action: TransformAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TransformOutput {
    pub source_path: String,
    pub staged_path: String,
    pub filename: String,
    pub extension: String,
    pub size_bytes: u64,
    pub action_label: String,
    pub summary: String,
}

/// Return clean local action presets available for a given file extension.
pub fn supported_actions_for_extension(
    extension: &str,
    active_query: Option<&str>,
) -> Vec<TransformActionSpec> {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => vec![
            TransformActionSpec {
                id: "pdf_to_docx".to_string(),
                label: "-> Word (.docx)".to_string(),
                hint: "Extract text into a clean editable Word file".to_string(),
                target_extension: "docx".to_string(),
                action: TransformAction::PdfToDocx,
            },
            TransformActionSpec {
                id: "pdf_to_txt".to_string(),
                label: "-> Text (.txt)".to_string(),
                hint: "Extract clean plain text file for notes or uploads".to_string(),
                target_extension: "txt".to_string(),
                action: TransformAction::PdfToTxt,
            },
            TransformActionSpec {
                id: "pdf_to_png".to_string(),
                label: "Page 1 (.png)".to_string(),
                hint: "Render page 1 as a crisp screenshot".to_string(),
                target_extension: "png".to_string(),
                action: TransformAction::PdfToPng { page_index: 0 },
            },
            TransformActionSpec {
                id: "pdf_pages_png_zip".to_string(),
                label: "All Pages (.zip)".to_string(),
                hint: "Render up to 12 PDF pages as PNGs inside a ZIP archive".to_string(),
                target_extension: "zip".to_string(),
                action: TransformAction::PdfPagesToPngZip,
            },
            TransformActionSpec {
                id: "pdf_compress".to_string(),
                label: "Compress PDF".to_string(),
                hint: "Stage a compact lighter PDF copy".to_string(),
                target_extension: "pdf".to_string(),
                action: TransformAction::PdfCompress,
            },
            TransformActionSpec {
                id: "pdf_split_p1".to_string(),
                label: "Split Page 1 (.pdf)".to_string(),
                hint: "Extract lossless vector page 1 (or choose custom page range)".to_string(),
                target_extension: "pdf".to_string(),
                action: TransformAction::PdfSplit {
                    page_range: "1".to_string(),
                },
            },
        ],
        "docx" => vec![
            TransformActionSpec {
                id: "doc_to_pdf".to_string(),
                label: "-> PDF (.pdf)".to_string(),
                hint: "Export clean PDF copy into staging".to_string(),
                target_extension: "pdf".to_string(),
                action: TransformAction::DocToPdf,
            },
            TransformActionSpec {
                id: "doc_to_txt".to_string(),
                label: "-> Text (.txt)".to_string(),
                hint: "Extract clean plain text without formatting bloat".to_string(),
                target_extension: "txt".to_string(),
                action: TransformAction::DocToText,
            },
        ],
        "md" | "markdown" | "txt" | "log" | "json" | "ts" | "tsx" | "js" | "jsx" | "rs" | "py"
        | "html" | "htm" => vec![
            TransformActionSpec {
                id: "doc_to_pdf".to_string(),
                label: "-> PDF (.pdf)".to_string(),
                hint: "Export clean PDF copy into staging".to_string(),
                target_extension: "pdf".to_string(),
                action: TransformAction::DocToPdf,
            },
            TransformActionSpec {
                id: "text_to_docx".to_string(),
                label: "-> Word (.docx)".to_string(),
                hint: "Package text or notes cleanly into an editable .docx".to_string(),
                target_extension: "docx".to_string(),
                action: TransformAction::TextToDocx,
            },
            TransformActionSpec {
                id: "doc_to_txt".to_string(),
                label: "Clean (.txt)".to_string(),
                hint: "Export stripped readable plain text".to_string(),
                target_extension: "txt".to_string(),
                action: TransformAction::DocToText,
            },
        ],
        "png" | "jpg" | "jpeg" | "webp" => vec![
            TransformActionSpec {
                id: "img_to_pdf".to_string(),
                label: "-> PDF (.pdf)".to_string(),
                hint: "Wrap image cleanly into a standalone PDF document".to_string(),
                target_extension: "pdf".to_string(),
                action: TransformAction::ImageToPdf,
            },
            TransformActionSpec {
                id: "img_resize_1280".to_string(),
                label: "Resize 1280px".to_string(),
                hint: "Shrink wide screenshot & strip EXIF".to_string(),
                target_extension: if ext == "png" { "png" } else { "jpg" }.to_string(),
                action: TransformAction::ImageResize {
                    max_dimension: 1280,
                },
            },
            TransformActionSpec {
                id: "img_resize_800".to_string(),
                label: "Resize 800px".to_string(),
                hint: "Email/chat-sized 800px max width & strip EXIF".to_string(),
                target_extension: if ext == "png" { "png" } else { "jpg" }.to_string(),
                action: TransformAction::ImageResize { max_dimension: 800 },
            },
            TransformActionSpec {
                id: "img_to_jpg".to_string(),
                label: "Compact JPG".to_string(),
                hint: "Compress JPEG (78%) & strip metadata".to_string(),
                target_extension: "jpg".to_string(),
                action: TransformAction::ImageConvert {
                    format: ImageOutputFormat::Jpg,
                    quality: 78,
                },
            },
            TransformActionSpec {
                id: "img_to_webp".to_string(),
                label: "-> WebP".to_string(),
                hint: "Lightweight WebP ready for web upload".to_string(),
                target_extension: "webp".to_string(),
                action: TransformAction::ImageConvert {
                    format: ImageOutputFormat::Webp,
                    quality: 82,
                },
            },
            TransformActionSpec {
                id: "img_to_png".to_string(),
                label: "Clean PNG".to_string(),
                hint: "Lossless PNG copy with GPS/EXIF metadata stripped".to_string(),
                target_extension: "png".to_string(),
                action: TransformAction::ImageConvert {
                    format: ImageOutputFormat::Png,
                    quality: 90,
                },
            },
            TransformActionSpec {
                id: "img_strip_bg".to_string(),
                label: "Strip Background".to_string(),
                hint: "Remove solid border background -> transparent PNG".to_string(),
                target_extension: "png".to_string(),
                action: TransformAction::ImageStripBackground { tolerance: 38 },
            },
        ],
        "xlsx" | "xls" | "csv" => {
            let clean_filter = active_query.unwrap_or("").trim().to_string();
            let slice_hint = if clean_filter.is_empty() {
                "Stage top rows as a clean standalone CSV".to_string()
            } else {
                format!("Extract only rows matching \"{}\"", clean_filter)
            };
            let mut specs = vec![
                TransformActionSpec {
                    id: "sheet_slice".to_string(),
                    label: "Slice Rows (.csv)".to_string(),
                    hint: slice_hint,
                    target_extension: "csv".to_string(),
                    action: TransformAction::SpreadsheetSlice {
                        filter_query: clean_filter.clone(),
                        max_rows: 250,
                    },
                },
                TransformActionSpec {
                    id: "sheet_to_pdf".to_string(),
                    label: "-> PDF Table (.pdf)".to_string(),
                    hint: "Render formatted spreadsheet rows as a clean shareable PDF".to_string(),
                    target_extension: "pdf".to_string(),
                    action: TransformAction::SpreadsheetToPdf {
                        filter_query: clean_filter.clone(),
                        max_rows: 160,
                    },
                },
            ];
            if !clean_filter.is_empty() {
                specs.push(TransformActionSpec {
                    id: "sheet_full_csv".to_string(),
                    label: "Full Export (.csv)".to_string(),
                    hint: "Export sheet as a clean CSV without filtering rows".to_string(),
                    target_extension: "csv".to_string(),
                    action: TransformAction::SpreadsheetSlice {
                        filter_query: String::new(),
                        max_rows: 500,
                    },
                });
            }
            specs
        }
        _ => Vec::new(),
    }
}

/// Transform a source file strictly read-only into Fi/o's local staging cache.
pub fn execute_transform_to_cache(
    source_path: &Path,
    action: &TransformAction,
    pdfium_dir: Option<&Path>,
) -> Result<TransformOutput> {
    let dir = default_cache_dir().join("transforms");
    execute_transform_in_dir(source_path, action, &dir, pdfium_dir)
}

/// Parameterized staging directory version used by tests and benchmarks.
pub fn execute_transform_in_dir(
    source_path: &Path,
    action: &TransformAction,
    output_dir: &Path,
    pdfium_dir: Option<&Path>,
) -> Result<TransformOutput> {
    let ro_file = File::open(source_path)?;
    let source_size = ro_file.metadata()?.len();
    drop(ro_file);

    fs::create_dir_all(output_dir)?;
    prune_old_staged_transforms(output_dir);

    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(sanitize_filename_stem)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "filo_staged".to_string());
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    match action {
        TransformAction::PdfToDocx => {
            let out_name = format!("{stem}_{ts_ms}.docx");
            let out_path = output_dir.join(&out_name);
            let lines = extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            let para_count = write_docx_from_paragraphs(&lines, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "docx".to_string(),
                size_bytes,
                action_label: "PDF -> Word (.docx)".to_string(),
                summary: format!("Converted {para_count} extracted paragraphs to Word"),
            })
        }
        TransformAction::PdfToTxt => {
            let out_name = format!("{stem}_text_{ts_ms}.txt");
            let out_path = output_dir.join(&out_name);
            let lines = extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            fs::write(&out_path, lines.join("\n"))?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "txt".to_string(),
                size_bytes,
                action_label: "PDF -> Text (.txt)".to_string(),
                summary: format!("Extracted {} lines cleanly into plain text", lines.len()),
            })
        }
        TransformAction::PdfToPng { page_index } => {
            let out_name = format!("{stem}_p{}_{ts_ms}.png", page_index + 1);
            let out_path = output_dir.join(&out_name);
            let (w, h) = render_pdf_page_to_png(source_path, *page_index, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "png".to_string(),
                size_bytes,
                action_label: "PDF -> PNG".to_string(),
                summary: format!("Rendered page {} ({w}×{h}px PNG)", page_index + 1),
            })
        }
        TransformAction::PdfPagesToPngZip => {
            let out_name = format!("{stem}_pages_png_{ts_ms}.zip");
            let out_path = output_dir.join(&out_name);
            let page_cnt = render_pdf_all_pages_png_zip(source_path, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "zip".to_string(),
                size_bytes,
                action_label: "All PDF Pages -> PNG (.zip)".to_string(),
                summary: format!(
                    "Rendered {page_cnt} page PNG(s) into archive ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::PdfCompress => {
            let out_name = format!("{stem}_compact_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            let (pages, kept_original) = build_compact_pdf(source_path, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Compact PDF".to_string(),
                summary: if kept_original {
                    format!(
                        "Already compact ({pages} page(s)) — kept lossless original ({})",
                        human_bytes(size_bytes)
                    )
                } else {
                    format!(
                        "Compressed {pages} page(s) ({} -> {})",
                        human_bytes(source_size),
                        human_bytes(size_bytes)
                    )
                },
            })
        }
        TransformAction::ImageResize { max_dimension } => {
            let img = load_image_read_only(source_path)?;
            let resized = resize_if_needed(img, (*max_dimension).max(128));
            let source_ext = source_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            let fmt = if source_ext == "png" {
                ImageOutputFormat::Png
            } else {
                ImageOutputFormat::Jpg
            };
            let out_name = format!("{stem}_{}px_{ts_ms}.{}", max_dimension, fmt.extension());
            let out_path = output_dir.join(&out_name);
            let (w, h) = (resized.width(), resized.height());
            write_clean_image(&resized, fmt, 82, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: fmt.extension().to_string(),
                size_bytes,
                action_label: format!("Resized {}px", max_dimension),
                summary: format!(
                    "Resized to {w}×{h}px & stripped EXIF ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::ImageConvert { format, quality } => {
            let img = load_image_read_only(source_path)?;
            let out_name = format!("{stem}_clean_{ts_ms}.{}", format.extension());
            let out_path = output_dir.join(&out_name);
            write_clean_image(&img, *format, *quality, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: format.extension().to_string(),
                size_bytes,
                action_label: format!("-> {}", format.extension().to_ascii_uppercase()),
                summary: format!(
                    "Converted cleanly & stripped metadata ({} -> {})",
                    human_bytes(source_size),
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::SpreadsheetSlice {
            filter_query,
            max_rows,
        } => {
            let out_name = format!("{stem}_slice_{ts_ms}.csv");
            let out_path = output_dir.join(&out_name);
            let matched = slice_tabular_to_csv(
                source_path,
                filter_query.as_str(),
                (*max_rows).clamp(1, 2000),
                &out_path,
            )?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "csv".to_string(),
                size_bytes,
                action_label: "Sliced CSV".to_string(),
                summary: if filter_query.trim().is_empty() {
                    format!("Exported {matched} row(s) cleanly")
                } else {
                    format!(
                        "Extracted {matched} row(s) matching \"{}\"",
                        filter_query.trim()
                    )
                },
            })
        }
        TransformAction::PdfSplit { page_range } => {
            let clean_range = sanitize_page_range(page_range);
            let out_name = format!("{stem}_pages_{clean_range}_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            let extracted = split_pdf_pages(source_path, &clean_range, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: format!("Split PDF ({clean_range})"),
                summary: format!("Extracted {extracted} lossless vector page(s)"),
            })
        }
        TransformAction::DocToPdf => {
            let out_name = format!("{stem}_export_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            let page_cnt =
                build_text_pdf_from_doc(source_path, source_size, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Export -> PDF".to_string(),
                summary: format!(
                    "Generated {page_cnt}-page clean PDF ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::DocToText => {
            let out_name = format!("{stem}_clean_{ts_ms}.txt");
            let out_path = output_dir.join(&out_name);
            let lines = extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            fs::write(&out_path, lines.join("\n"))?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "txt".to_string(),
                size_bytes,
                action_label: "Export -> Text (.txt)".to_string(),
                summary: format!("Extracted {} clean lines into text", lines.len()),
            })
        }
        TransformAction::TextToDocx => {
            let out_name = format!("{stem}_{ts_ms}.docx");
            let out_path = output_dir.join(&out_name);
            let lines = extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            let para_count = write_docx_from_paragraphs(&lines, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "docx".to_string(),
                size_bytes,
                action_label: "Text -> Word (.docx)".to_string(),
                summary: format!("Packaged {para_count} paragraph(s) into Word"),
            })
        }
        TransformAction::ImageToPdf => {
            let img = load_image_read_only(source_path)?;
            let page = encode_image_to_page_jpeg(&img, 1800, 88)?;
            let (w, h) = (page.w, page.h);
            let out_name = format!("{stem}_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            write_jpeg_pages_to_pdf(&[page], &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Image -> PDF".to_string(),
                summary: format!(
                    "Wrapped {w}×{h}px image cleanly into PDF ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::SpreadsheetToPdf {
            filter_query,
            max_rows,
        } => {
            let out_name = format!("{stem}_table_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            let (matched, pages) = render_spreadsheet_to_pdf(
                source_path,
                filter_query.as_str(),
                (*max_rows).clamp(1, 500),
                &out_path,
            )?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Sheet -> PDF Table".to_string(),
                summary: format!(
                    "Rendered {matched} row(s) across {pages} PDF page(s) ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::ImageStripBackground { tolerance } => {
            let img = load_image_read_only(source_path)?;
            let (out_img, removed_pct) = strip_solid_border_background(&img, *tolerance);
            let out_name = format!("{stem}_nobg_{ts_ms}.png");
            let out_path = output_dir.join(&out_name);
            out_img
                .save_with_format(&out_path, ImageFormat::Png)
                .map_err(|e| FiloError::InvalidArgument(format!("png save failed: {e}")))?;
            let size_bytes = fs::metadata(&out_path)?.len();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "png".to_string(),
                size_bytes,
                action_label: "Strip Background (.png)".to_string(),
                summary: format!("Cleared {removed_pct:.0}% outer matte -> transparent PNG"),
            })
        }
        TransformAction::StageRenamedCopy { new_filename } => {
            let orig_ext = source_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let clean_name = sanitize_target_filename(new_filename, &orig_ext);
            let out_path = output_dir.join(&clean_name);
            let mut ro = File::open(source_path)?;
            let mut out = File::create(&out_path)?;
            std::io::copy(&mut ro, &mut out)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let final_ext = Path::new(&clean_name)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or(&orig_ext)
                .to_ascii_lowercase();
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: clean_name,
                extension: final_ext,
                size_bytes,
                action_label: "Staged Clean Copy".to_string(),
                summary: format!(
                    "Staged renamed read-only copy ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
    }
}

/// Execute multi-file batch pipelines (`ZipBundle`, `MergePdfs`, `StageRenamedBatch`) into Fi/o's staging cache.
pub fn execute_batch_transform_to_cache(
    source_paths: &[PathBuf],
    action: &BatchTransformAction,
    pdfium_dir: Option<&Path>,
) -> Result<BatchTransformOutput> {
    let dir = default_cache_dir().join("transforms");
    execute_batch_transform_in_dir(source_paths, action, &dir, pdfium_dir)
}

pub fn execute_batch_transform_in_dir(
    source_paths: &[PathBuf],
    action: &BatchTransformAction,
    output_dir: &Path,
    pdfium_dir: Option<&Path>,
) -> Result<BatchTransformOutput> {
    if source_paths.is_empty() {
        return Err(FiloError::InvalidArgument(
            "no files provided for batch action".to_string(),
        ));
    }
    fs::create_dir_all(output_dir)?;
    prune_old_staged_transforms(output_dir);

    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    match action {
        BatchTransformAction::ZipBundle { archive_name } => {
            let base = archive_name
                .as_deref()
                .map(sanitize_filename_stem)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "filo_bundle".to_string());
            let out_name = format!("{base}_{ts_ms}.zip");
            let out_path = output_dir.join(&out_name);
            let file = File::create(&out_path)?;
            let mut zip = ZipWriter::new(file);
            let opts =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            let mut used_names = HashSet::new();
            let mut packed = 0usize;

            for src in source_paths {
                let mut ro = File::open(src)?;
                let orig_name = src
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string();
                let mut entry_name = orig_name.clone();
                let mut suffix = 2usize;
                while !used_names.insert(entry_name.clone()) {
                    entry_name = format!("{suffix}_{orig_name}");
                    suffix += 1;
                }
                zip.start_file(&entry_name, opts).map_err(zip_err)?;
                std::io::copy(&mut ro, &mut zip)?;
                packed += 1;
            }
            zip.finish().map_err(zip_err)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let sp = out_path.to_string_lossy().to_string();
            Ok(BatchTransformOutput {
                staged_path: sp.clone(),
                all_staged_paths: vec![sp],
                filename: out_name,
                extension: "zip".to_string(),
                size_bytes,
                action_label: "ZIP Archive".to_string(),
                summary: format!("Bundled {packed} file(s) ({})", human_bytes(size_bytes)),
            })
        }
        BatchTransformAction::MergePdfs { output_name } => {
            let pdfs: Vec<&PathBuf> = source_paths
                .iter()
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
                })
                .collect();
            if pdfs.len() < 2 {
                return Err(FiloError::InvalidArgument(
                    "select at least 2 PDF files to merge".to_string(),
                ));
            }
            let base = output_name
                .as_deref()
                .map(sanitize_filename_stem)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "merged_documents".to_string());
            let out_name = format!("{base}_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            let total_pages = merge_pdf_files(&pdfs, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let sp = out_path.to_string_lossy().to_string();
            Ok(BatchTransformOutput {
                staged_path: sp.clone(),
                all_staged_paths: vec![sp],
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Merged PDF".to_string(),
                summary: format!(
                    "Merged {} PDFs ({total_pages} pages, {})",
                    pdfs.len(),
                    human_bytes(size_bytes)
                ),
            })
        }
        BatchTransformAction::ImagesToPdf { output_name } => {
            let imgs: Vec<&PathBuf> = source_paths
                .iter()
                .filter(|p| {
                    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                        matches!(
                            e.to_ascii_lowercase().as_str(),
                            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif"
                        )
                    })
                })
                .collect();
            if imgs.is_empty() {
                return Err(FiloError::InvalidArgument(
                    "select at least 1 image file to pack into PDF".to_string(),
                ));
            }
            let base = output_name
                .as_deref()
                .map(sanitize_filename_stem)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "combined_images".to_string());
            let out_name = format!("{base}_{ts_ms}.pdf");
            let out_path = output_dir.join(&out_name);
            let mut pages = Vec::with_capacity(imgs.len());
            for path in imgs.iter().take(30) {
                let decoded = load_image_read_only(path)?;
                pages.push(encode_image_to_page_jpeg(&decoded, 1800, 86)?);
            }
            let total_pages = write_jpeg_pages_to_pdf(&pages, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let sp = out_path.to_string_lossy().to_string();
            Ok(BatchTransformOutput {
                staged_path: sp.clone(),
                all_staged_paths: vec![sp],
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Images -> Multi-Page PDF".to_string(),
                summary: format!(
                    "Combined {total_pages} image(s) into 1 PDF ({})",
                    human_bytes(size_bytes)
                ),
            })
        }
        BatchTransformAction::StageRenamedBatch { prefix } => {
            let clean_prefix = sanitize_filename_stem(prefix);
            let clean_prefix = if clean_prefix.is_empty() {
                "staged".to_string()
            } else {
                clean_prefix
            };
            let mut staged_paths = Vec::with_capacity(source_paths.len());
            let mut total_bytes = 0u64;
            for (idx, src) in source_paths.iter().enumerate() {
                let mut ro = File::open(src)?;
                let orig = src.file_name().and_then(|n| n.to_str()).unwrap_or("file");
                let out_name = format!("{clean_prefix}_{:02}_{orig}", idx + 1);
                let out_path = output_dir.join(&out_name);
                let mut out = File::create(&out_path)?;
                total_bytes += std::io::copy(&mut ro, &mut out)?;
                staged_paths.push(out_path.to_string_lossy().to_string());
            }
            let first = staged_paths[0].clone();
            let first_name = Path::new(&first)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("staged")
                .to_string();
            Ok(BatchTransformOutput {
                staged_path: first,
                all_staged_paths: staged_paths,
                filename: first_name,
                extension: "batch".to_string(),
                size_bytes: total_bytes,
                action_label: "Batch Renamed Copies".to_string(),
                summary: format!(
                    "Staged {} renamed read-only file(s) with prefix \"{clean_prefix}\"",
                    source_paths.len()
                ),
            })
        }
    }
}

/// Fast read-only inspection of PDF page count, image dimensions, or spreadsheet sheet tabs.
pub fn inspect_file_media_meta(
    path: &Path,
    extension: &str,
    pdfium_dir: Option<&Path>,
) -> FileMediaMeta {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    let mut meta = FileMediaMeta::default();
    if ext == "pdf" {
        if let Some(pdfium) = acquire_pdfium(pdfium_dir) {
            if let Ok(doc) = pdfium.load_pdf_from_file(path, None) {
                meta.page_count = Some(doc.pages().len() as usize);
            }
        }
    } else if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        if let Ok((w, h)) = image::image_dimensions(path) {
            meta.dimensions = Some((w, h));
        }
    } else if matches!(ext.as_str(), "xlsx" | "xls") {
        if let Ok(wb) = open_workbook_auto(path) {
            meta.sheet_names = wb.sheet_names().into_iter().take(6).collect();
        }
    } else if ext == "csv" {
        meta.sheet_names = vec!["Sheet1 (CSV)".to_string()];
    }
    meta
}

fn sanitize_filename_stem(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

fn prune_old_staged_transforms(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(u128, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        files.push((mtime, path));
    }
    if files.len() <= 24 {
        return;
    }
    files.sort_by_key(|(ts, _)| *ts);
    for (_, old_path) in files.into_iter().take(12) {
        let _ = fs::remove_file(old_path);
    }
}

fn read_jpeg_exif_orientation(bytes: &[u8]) -> u16 {
    if bytes.len() < 12 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return 1;
    }
    let mut i = 2usize;
    while i + 4 < bytes.len() {
        if bytes[i] != 0xFF {
            break;
        }
        let marker = bytes[i + 1];
        i += 2;
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD8).contains(&marker) || marker == 0x01 {
            continue;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        if marker == 0xE1 && seg_len >= 16 && &bytes[i + 2..i + 8] == b"Exif\0\0" {
            let tiff = &bytes[i + 8..i + seg_len];
            if tiff.len() < 8 {
                return 1;
            }
            let le = match &tiff[0..2] {
                b"II" => true,
                b"MM" => false,
                _ => return 1,
            };
            let u16_at = |off: usize| -> u16 {
                if le {
                    u16::from_le_bytes([tiff[off], tiff[off + 1]])
                } else {
                    u16::from_be_bytes([tiff[off], tiff[off + 1]])
                }
            };
            let u32_at = |off: usize| -> usize {
                if le {
                    u32::from_le_bytes([tiff[off], tiff[off + 1], tiff[off + 2], tiff[off + 3]])
                        as usize
                } else {
                    u32::from_be_bytes([tiff[off], tiff[off + 1], tiff[off + 2], tiff[off + 3]])
                        as usize
                }
            };
            let ifd0 = u32_at(4);
            if ifd0 + 2 <= tiff.len() {
                let entries = u16_at(ifd0) as usize;
                for e in 0..entries {
                    let off = ifd0 + 2 + e * 12;
                    if off + 12 > tiff.len() {
                        break;
                    }
                    if u16_at(off) == 0x0112 && u16_at(off + 2) == 3 {
                        return u16_at(off + 8);
                    }
                }
            }
        }
        i += seg_len;
    }
    1
}

fn apply_exif_orientation(img: DynamicImage, orientation: u16) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

fn load_image_read_only(path: &Path) -> Result<DynamicImage> {
    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let orientation = read_jpeg_exif_orientation(&bytes);
    let img = image::load_from_memory(&bytes)
        .map_err(|e| FiloError::InvalidArgument(format!("could not decode image: {e}")))?;
    Ok(apply_exif_orientation(img, orientation))
}

fn resize_if_needed(img: DynamicImage, max_dim: u32) -> DynamicImage {
    let w = img.width();
    let h = img.height();
    if w <= max_dim && h <= max_dim {
        return img;
    }
    img.resize(max_dim, max_dim, FilterType::Lanczos3)
}

fn write_clean_image(
    img: &DynamicImage,
    format: ImageOutputFormat,
    quality: u8,
    out_path: &Path,
) -> Result<()> {
    match format {
        ImageOutputFormat::Png => {
            img.save_with_format(out_path, ImageFormat::Png)
                .map_err(|e| FiloError::InvalidArgument(format!("png encode failed: {e}")))?;
        }
        ImageOutputFormat::Jpg => {
            let rgb = img.to_rgb8();
            let file = File::create(out_path)?;
            let writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(writer, quality.clamp(35, 95));
            encoder
                .encode_image(&rgb)
                .map_err(|e| FiloError::InvalidArgument(format!("jpg encode failed: {e}")))?;
        }
        ImageOutputFormat::Webp => {
            img.save_with_format(out_path, ImageFormat::WebP)
                .map_err(|e| FiloError::InvalidArgument(format!("webp encode failed: {e}")))?;
        }
    }
    Ok(())
}

fn extract_text_lines_from_doc(
    path: &Path,
    size_bytes: u64,
    pdfium_dir: Option<&Path>,
) -> Result<Vec<String>> {
    extract_clean_document_lines(path, size_bytes, pdfium_dir)
}

fn write_docx_from_paragraphs(paragraphs: &[String], out_path: &Path) -> Result<usize> {
    let safe_paras = if paragraphs.is_empty() {
        vec!["Empty document".to_string()]
    } else {
        paragraphs.to_vec()
    };
    let document_xml = render_word_document_xml(&safe_paras)?;
    let file = File::create(out_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    zip.start_file("[Content_Types].xml", opts)
        .map_err(zip_err)?;
    zip.write_all(DOCX_CONTENT_TYPES_XML.as_bytes())?;

    zip.start_file("_rels/.rels", opts).map_err(zip_err)?;
    zip.write_all(DOCX_RELS_XML.as_bytes())?;

    zip.start_file("word/_rels/document.xml.rels", opts)
        .map_err(zip_err)?;
    zip.write_all(DOCX_DOCUMENT_RELS_XML.as_bytes())?;

    zip.start_file("word/document.xml", opts).map_err(zip_err)?;
    zip.write_all(document_xml.as_bytes())?;

    zip.finish().map_err(zip_err)?;
    Ok(safe_paras.len())
}

fn render_word_document_xml(paragraphs: &[String]) -> Result<String> {
    let mut writer = Writer::new(Vec::new());
    let mut root = BytesStart::new("w:document");
    root.push_attribute((
        "xmlns:w",
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    ));
    writer.write_event(Event::Start(root)).map_err(xml_err)?;
    writer
        .write_event(Event::Start(BytesStart::new("w:body")))
        .map_err(xml_err)?;

    for para in paragraphs {
        writer
            .write_event(Event::Start(BytesStart::new("w:p")))
            .map_err(xml_err)?;
        writer
            .write_event(Event::Start(BytesStart::new("w:r")))
            .map_err(xml_err)?;
        let mut t = BytesStart::new("w:t");
        t.push_attribute(("xml:space", "preserve"));
        writer.write_event(Event::Start(t)).map_err(xml_err)?;
        writer
            .write_event(Event::Text(BytesText::new(para)))
            .map_err(xml_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:t")))
            .map_err(xml_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:r")))
            .map_err(xml_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("w:p")))
            .map_err(xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("w:body")))
        .map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:document")))
        .map_err(xml_err)?;

    let bytes = writer.into_inner();
    let body = String::from_utf8(bytes)
        .map_err(|e| FiloError::InvalidArgument(format!("utf8 docx xml error: {e}")))?;
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{body}"
    ))
}

fn render_pdf_page_to_png(
    pdf_path: &Path,
    page_index: usize,
    pdfium_dir: Option<&Path>,
    out_path: &Path,
) -> Result<(u32, u32)> {
    use pdfium_render::prelude::{PdfBitmapFormat, PdfRenderConfig};

    let pdfium = acquire_pdfium(pdfium_dir).ok_or_else(|| {
        FiloError::InvalidArgument(
            "PDF renderer (libpdfium) is not available on this host".to_string(),
        )
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf_path, None)
        .map_err(|e| FiloError::InvalidArgument(format!("could not open PDF: {e}")))?;
    let page = document
        .pages()
        .get((page_index as u16).into())
        .map_err(|_| {
            FiloError::InvalidArgument(format!("PDF page {} does not exist", page_index + 1))
        })?;

    let cfg = PdfRenderConfig::new()
        .set_target_width(1600)
        .set_maximum_width(1600)
        .set_maximum_height(2400)
        .set_format(PdfBitmapFormat::BGRA);
    let bitmap = page
        .render_with_config(&cfg)
        .map_err(|e| FiloError::InvalidArgument(format!("PDF render failed: {e}")))?;
    let width = bitmap.width().max(1) as u32;
    let height = bitmap.height().max(1) as u32;
    let rgba = bitmap.as_rgba_bytes();
    drop(bitmap);

    let img = image::RgbaImage::from_raw(width, height, rgba).ok_or_else(|| {
        FiloError::InvalidArgument("rendered PDF bitmap size mismatch".to_string())
    })?;
    DynamicImage::ImageRgba8(img)
        .save_with_format(out_path, ImageFormat::Png)
        .map_err(|e| FiloError::InvalidArgument(format!("png save failed: {e}")))?;
    Ok((width, height))
}

fn render_pdf_all_pages_png_zip(
    pdf_path: &Path,
    pdfium_dir: Option<&Path>,
    out_path: &Path,
) -> Result<usize> {
    use pdfium_render::prelude::{PdfBitmapFormat, PdfRenderConfig};

    let pdfium = acquire_pdfium(pdfium_dir).ok_or_else(|| {
        FiloError::InvalidArgument(
            "PDF renderer (libpdfium) is not available on this host".to_string(),
        )
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf_path, None)
        .map_err(|e| FiloError::InvalidArgument(format!("could not open PDF: {e}")))?;

    let cfg = PdfRenderConfig::new()
        .set_target_width(1400)
        .set_maximum_width(1400)
        .set_maximum_height(2100)
        .set_format(PdfBitmapFormat::BGRA);

    let file = File::create(out_path)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0usize;

    for (idx, page) in document.pages().iter().take(12).enumerate() {
        let bitmap = page
            .render_with_config(&cfg)
            .map_err(|e| FiloError::InvalidArgument(format!("PDF render failed: {e}")))?;
        let width = bitmap.width().max(1) as u32;
        let height = bitmap.height().max(1) as u32;
        let rgba = bitmap.as_rgba_bytes();
        drop(bitmap);

        let img = image::RgbaImage::from_raw(width, height, rgba).ok_or_else(|| {
            FiloError::InvalidArgument("rendered PDF bitmap size mismatch".to_string())
        })?;
        let mut png_buf = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut png_buf, ImageFormat::Png)
            .map_err(|e| FiloError::InvalidArgument(format!("png encode failed: {e}")))?;

        zip.start_file(format!("page_{:02}.png", idx + 1), opts)
            .map_err(zip_err)?;
        zip.write_all(png_buf.get_ref())?;
        count += 1;
    }

    if count == 0 {
        return Err(FiloError::InvalidArgument(
            "PDF contains zero pages".to_string(),
        ));
    }

    zip.finish().map_err(zip_err)?;
    Ok(count)
}

struct PageJpeg {
    w: u32,
    h: u32,
    jpeg_bytes: Vec<u8>,
}

fn composite_on_white_rgb(img: &DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    image::RgbImage::from_fn(w, h, |x, y| {
        let p = rgba.get_pixel(x, y).0;
        let a = p[3] as u32;
        if a >= 255 {
            image::Rgb([p[0], p[1], p[2]])
        } else {
            let inv = 255 - a;
            let r = ((p[0] as u32 * a + 255 * inv) / 255) as u8;
            let g = ((p[1] as u32 * a + 255 * inv) / 255) as u8;
            let b = ((p[2] as u32 * a + 255 * inv) / 255) as u8;
            image::Rgb([r, g, b])
        }
    })
}

fn encode_image_to_page_jpeg(img: &DynamicImage, max_dim: u32, quality: u8) -> Result<PageJpeg> {
    let scaled = resize_if_needed(img.clone(), max_dim.max(256));
    let w = scaled.width().max(1);
    let h = scaled.height().max(1);
    let rgb = composite_on_white_rgb(&scaled);
    let mut jpeg_bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg_bytes, quality.clamp(40, 95))
        .encode_image(&rgb)
        .map_err(|e| FiloError::InvalidArgument(format!("jpeg pack failed: {e}")))?;
    Ok(PageJpeg { w, h, jpeg_bytes })
}

fn encode_jpeg_pages_to_pdf_bytes(rendered_pages: &[PageJpeg]) -> Result<(Vec<u8>, usize)> {
    if rendered_pages.is_empty() {
        return Err(FiloError::InvalidArgument(
            "PDF contains zero pages".to_string(),
        ));
    }

    // Emit a clean valid %PDF-1.4 file with one compressed DCTDecode XObject per page.
    let mut pdf = Vec::<u8>::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets: Vec<usize> = vec![0]; // index 0 unused

    let page_count = rendered_pages.len();
    // Object 1: Catalog, Object 2: Pages. Each page uses 3 objects: Page, Contents, Image.
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    let kids_refs: String = (0..page_count)
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect::<Vec<_>>()
        .join(" ");
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!("2 0 obj\n<< /Type /Pages /Kids [ {kids_refs} ] /Count {page_count} >>\nendobj\n")
            .as_bytes(),
    );

    for (idx, p) in rendered_pages.iter().enumerate() {
        let page_id = 3 + idx * 3;
        let content_id = page_id + 1;
        let image_id = page_id + 2;
        let pt_w = (p.w as f64) * 0.72;
        let pt_h = (p.h as f64) * 0.72;

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pt_w:.2} {pt_h:.2}] /Resources << /XObject << /Im0 {image_id} 0 R >> >> /Contents {content_id} 0 R >>\nendobj\n"
            )
            .as_bytes(),
        );

        let stream_cmd = format!("q\n{pt_w:.2} 0 0 {pt_h:.2} 0 0 cm\n/Im0 Do\nQ\n");
        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{content_id} 0 obj\n<< /Length {} >>\nstream\n{stream_cmd}endstream\nendobj\n",
                stream_cmd.len()
            )
            .as_bytes(),
        );

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{image_id} 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                p.w,
                p.h,
                p.jpeg_bytes.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(&p.jpeg_bytes);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
    }

    let xref_offset = pdf.len();
    let total_objs = offsets.len();
    pdf.extend_from_slice(format!("xref\n0 {total_objs}\n0000000000 65535 f \n").as_bytes());
    for off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n")
            .as_bytes(),
    );
    Ok((pdf, page_count))
}

fn write_jpeg_pages_to_pdf(rendered_pages: &[PageJpeg], out_path: &Path) -> Result<usize> {
    let (pdf, page_count) = encode_jpeg_pages_to_pdf_bytes(rendered_pages)?;
    fs::write(out_path, pdf)?;
    Ok(page_count)
}

fn build_compact_pdf(
    pdf_path: &Path,
    pdfium_dir: Option<&Path>,
    out_path: &Path,
) -> Result<(usize, bool)> {
    use pdfium_render::prelude::{PdfBitmapFormat, PdfRenderConfig};

    let source_bytes = fs::metadata(pdf_path)?.len();
    let pdfium = acquire_pdfium(pdfium_dir).ok_or_else(|| {
        FiloError::InvalidArgument(
            "PDF renderer (libpdfium) is not available on this host".to_string(),
        )
    })?;
    let document = pdfium
        .load_pdf_from_file(pdf_path, None)
        .map_err(|e| FiloError::InvalidArgument(format!("could not open PDF: {e}")))?;
    let total_pages = document.pages().len() as usize;
    if total_pages == 0 {
        return Err(FiloError::InvalidArgument(
            "PDF contains zero pages".to_string(),
        ));
    }

    let (max_w, max_h, quality) = if total_pages > 40 {
        (960, 1400, 66)
    } else {
        (1100, 1600, 72)
    };
    let cfg = PdfRenderConfig::new()
        .set_target_width(max_w)
        .set_maximum_width(max_w)
        .set_maximum_height(max_h)
        .set_format(PdfBitmapFormat::BGRA);

    // Always process ALL pages (never drop pages silently).
    let mut rendered_pages = Vec::with_capacity(total_pages);
    for page in document.pages().iter() {
        let bitmap = page
            .render_with_config(&cfg)
            .map_err(|e| FiloError::InvalidArgument(format!("PDF render failed: {e}")))?;
        let w = bitmap.width().max(1) as u32;
        let h = bitmap.height().max(1) as u32;
        let rgba = bitmap.as_rgba_bytes();
        drop(bitmap);

        let rgba_img = image::RgbaImage::from_raw(w, h, rgba)
            .ok_or_else(|| FiloError::InvalidArgument("PDF bitmap buffer mismatch".to_string()))?;
        let rgb = DynamicImage::ImageRgba8(rgba_img).to_rgb8();
        let mut jpeg_bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg_bytes, quality)
            .encode_image(&rgb)
            .map_err(|e| FiloError::InvalidArgument(format!("jpeg pack failed: {e}")))?;
        rendered_pages.push(PageJpeg { w, h, jpeg_bytes });
    }

    let (compact_pdf, pages_written) = encode_jpeg_pages_to_pdf_bytes(&rendered_pages)?;
    // Size-regression guard: never bloat an already-compact PDF or discard vector text unnecessarily.
    if (compact_pdf.len() as u64) >= source_bytes {
        let mut src_file = File::open(pdf_path)?;
        let mut out_file = File::create(out_path)?;
        std::io::copy(&mut src_file, &mut out_file)?;
        return Ok((total_pages, true));
    }

    fs::write(out_path, compact_pdf)?;
    Ok((pages_written, false))
}

fn collect_tabular_rows(
    path: &Path,
    filter_query: &str,
    max_rows: usize,
) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let filter_tokens: Vec<String> = filter_query
        .split_whitespace()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let row_matches = |row: &[String]| -> bool {
        if filter_tokens.is_empty() {
            return true;
        }
        let joined = row.join(" ").to_ascii_lowercase();
        filter_tokens.iter().all(|t| joined.contains(t))
    };

    let mut out_headers: Vec<String> = Vec::new();
    let mut out_rows: Vec<Vec<String>> = Vec::new();

    if ext == "csv" {
        let ro = File::open(path)?;
        let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(ro);
        if let Ok(headers) = rdr.headers() {
            out_headers = headers.iter().map(|s| s.trim().to_string()).collect();
        }
        for rec in rdr.records().flatten() {
            let row: Vec<String> = rec.iter().map(|s| s.trim().to_string()).collect();
            if row.iter().all(|c| c.is_empty()) {
                continue;
            }
            if row_matches(&row) {
                out_rows.push(row);
                if out_rows.len() >= max_rows {
                    break;
                }
            }
        }
    } else {
        let _ro_guard = File::open(path)?;
        let mut workbook = open_workbook_auto(path)
            .map_err(|e| FiloError::InvalidArgument(format!("spreadsheet open failed: {e}")))?;
        let sheet_names = workbook.sheet_names();

        for sheet_name in sheet_names {
            if out_rows.len() >= max_rows {
                break;
            }
            if let Ok(range) = workbook.worksheet_range(&sheet_name) {
                let mut rows_iter = range.rows();
                let headers: Vec<String> = match rows_iter.next() {
                    Some(first) => first
                        .iter()
                        .map(|c| c.to_string().trim().to_string())
                        .collect(),
                    None => continue,
                };

                for raw_row in rows_iter {
                    let row: Vec<String> = raw_row
                        .iter()
                        .map(|c| c.to_string().trim().to_string())
                        .collect();
                    if row.iter().all(|c| c.is_empty()) {
                        continue;
                    }
                    if row_matches(&row) {
                        if out_headers.is_empty() && !headers.is_empty() {
                            out_headers.push("Sheet".to_string());
                            out_headers.extend(headers.iter().cloned());
                        }
                        let mut full_row = vec![sheet_name.clone()];
                        full_row.extend(row);
                        out_rows.push(full_row);
                        if out_rows.len() >= max_rows {
                            break;
                        }
                    }
                }
            }
        }
    }

    Ok((out_headers, out_rows))
}

fn slice_tabular_to_csv(
    path: &Path,
    filter_query: &str,
    max_rows: usize,
    out_path: &Path,
) -> Result<usize> {
    let (headers, rows) = collect_tabular_rows(path, filter_query, max_rows)?;
    let out_file = File::create(out_path)?;
    let mut writer = csv::Writer::from_writer(BufWriter::new(out_file));
    if !headers.is_empty() {
        writer.write_record(&headers).map_err(csv_err)?;
    }
    for row in &rows {
        writer.write_record(row).map_err(csv_err)?;
    }
    writer.flush()?;
    Ok(rows.len())
}

fn render_spreadsheet_to_pdf(
    path: &Path,
    filter_query: &str,
    max_rows: usize,
    out_path: &Path,
) -> Result<(usize, usize)> {
    let (headers, rows) = collect_tabular_rows(path, filter_query, max_rows)?;
    let mut lines = Vec::new();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Spreadsheet");
    let header_title = if filter_query.trim().is_empty() {
        format!("{name} ({} rows)", rows.len())
    } else {
        format!(
            "{name} - Filtered \"{}\" ({} rows)",
            filter_query.trim(),
            rows.len()
        )
    };
    lines.push(header_title);
    lines.push("-".repeat(78));
    if !headers.is_empty() {
        lines.extend(wrap_line_ascii(&headers.join("  |  "), 88));
        lines.push("-".repeat(78));
    }
    for row in &rows {
        lines.extend(wrap_line_ascii(&row.join("  |  "), 88));
    }
    if rows.is_empty() {
        lines.push("No matching spreadsheet rows found.".to_string());
    }
    let pages = write_text_lines_to_pdf(&lines, 40, 9.5, out_path)?;
    Ok((rows.len(), pages))
}

fn human_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn zip_err(e: zip::result::ZipError) -> FiloError {
    FiloError::InvalidArgument(format!("zip write error: {e}"))
}

fn xml_err(e: std::io::Error) -> FiloError {
    FiloError::Io(e)
}

fn csv_err(e: csv::Error) -> FiloError {
    FiloError::InvalidArgument(format!("csv write error: {e}"))
}

fn sanitize_page_range(raw: &str) -> String {
    let filtered: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '-' || *c == ',')
        .collect();
    let trimmed = filtered.trim_matches([',', '-']);
    if trimmed.is_empty() {
        "1".to_string()
    } else {
        trimmed.to_string()
    }
}

fn sanitize_target_filename(raw: &str, default_ext: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    let stripped = cleaned.trim_matches(['_', '.']);
    let base = if stripped.is_empty() {
        "filo_copy"
    } else {
        stripped
    };
    let has_valid_ext = base.rsplit_once('.').is_some_and(|(_, ext)| {
        (2..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphabetic())
    });
    if has_valid_ext || default_ext.is_empty() {
        base.to_string()
    } else {
        format!("{base}.{default_ext}")
    }
}

fn split_pdf_pages(
    pdf_path: &Path,
    page_range: &str,
    pdfium_dir: Option<&Path>,
    out_path: &Path,
) -> Result<usize> {
    let _ro = File::open(pdf_path)?;
    let pdfium = acquire_pdfium(pdfium_dir).ok_or_else(|| {
        FiloError::InvalidArgument(
            "PDF engine (libpdfium) is not available on this host".to_string(),
        )
    })?;
    let source = pdfium
        .load_pdf_from_file(pdf_path, None)
        .map_err(|e| FiloError::InvalidArgument(format!("could not open PDF: {e}")))?;
    let mut dest = pdfium
        .create_new_pdf()
        .map_err(|e| FiloError::InvalidArgument(format!("could not initialize PDF output: {e}")))?;
    dest.pages_mut()
        .copy_pages_from_document(&source, page_range, 0)
        .map_err(|e| {
            FiloError::InvalidArgument(format!("invalid page range \"{page_range}\": {e}"))
        })?;
    let page_count = dest.pages().len() as usize;
    dest.save_to_file(out_path)
        .map_err(|e| FiloError::InvalidArgument(format!("failed saving split PDF: {e}")))?;
    Ok(page_count)
}

fn merge_pdf_files(pdfs: &[&PathBuf], pdfium_dir: Option<&Path>, out_path: &Path) -> Result<usize> {
    let pdfium = acquire_pdfium(pdfium_dir).ok_or_else(|| {
        FiloError::InvalidArgument(
            "PDF engine (libpdfium) is not available on this host".to_string(),
        )
    })?;
    let mut dest = pdfium
        .create_new_pdf()
        .map_err(|e| FiloError::InvalidArgument(format!("could not initialize PDF output: {e}")))?;
    for path in pdfs {
        let _ro = File::open(path)?;
        let src = pdfium.load_pdf_from_file(path, None).map_err(|e| {
            FiloError::InvalidArgument(format!("could not open {}: {e}", path.display()))
        })?;
        let src_len = src.pages().len();
        if src_len == 0 {
            continue;
        }
        let dest_idx = dest.pages().len();
        let range = if src_len == 1 {
            "1".to_string()
        } else {
            format!("1-{src_len}")
        };
        dest.pages_mut()
            .copy_pages_from_document(&src, &range, dest_idx)
            .map_err(|e| FiloError::InvalidArgument(format!("merge page copy failed: {e}")))?;
    }
    let total_pages = dest.pages().len() as usize;
    dest.save_to_file(out_path)
        .map_err(|e| FiloError::InvalidArgument(format!("failed saving merged PDF: {e}")))?;
    Ok(total_pages)
}

fn escape_pdf_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            '·' | '•' => out.push_str("\\225"),
            '–' => out.push_str("\\226"),
            '—' => out.push_str("\\227"),
            '“' | '”' => out.push('"'),
            '‘' | '’' => out.push('\''),
            '…' => out.push_str("\\205"),
            '→' => out.push_str("->"),
            '€' => out.push_str("EUR "),
            '₹' => out.push_str("INR "),
            '™' => out.push_str("\\231"),
            // WinAnsi Latin-1 range (U+00A0..=U+00FF): encode exact WinAnsi octal bytes so
            // accented European text (café, résumé, München, São Paulo) stays selectable.
            c if (0x00A1..=0x00FF).contains(&(c as u32)) => {
                out.push_str(&format!("\\{:03o}", c as u32));
            }
            'Ā' | 'ā' | 'Ă' | 'ă' | 'Ą' | 'ą' => out.push(if ch.is_uppercase() { 'A' } else { 'a' }),
            'Ć' | 'ć' | 'Č' | 'č' => out.push(if ch.is_uppercase() { 'C' } else { 'c' }),
            'Ł' | 'ł' => out.push(if ch.is_uppercase() { 'L' } else { 'l' }),
            'Ń' | 'ń' | 'Ň' | 'ň' => out.push(if ch.is_uppercase() { 'N' } else { 'n' }),
            'Ś' | 'ś' | 'Š' | 'š' => out.push(if ch.is_uppercase() { 'S' } else { 's' }),
            'Ź' | 'ź' | 'Ż' | 'ż' | 'Ž' | 'ž' => out.push(if ch.is_uppercase() { 'Z' } else { 'z' }),
            _ => out.push(' '),
        }
    }
    out
}

fn wrap_line_ascii(line: &str, width: usize) -> Vec<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return vec![String::new()];
    }
    let max_w = width.max(16);
    let mut rows = Vec::new();
    let mut cur = String::new();
    for word in trimmed.split_whitespace() {
        if word.chars().count() > max_w {
            if !cur.is_empty() {
                rows.push(cur);
                cur = String::new();
            }
            let mut chunk = String::new();
            for ch in word.chars() {
                if chunk.chars().count() >= max_w {
                    rows.push(chunk);
                    chunk = String::new();
                }
                chunk.push(ch);
            }
            if !chunk.is_empty() {
                cur = chunk;
            }
            continue;
        }
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max_w {
            rows.push(cur);
            cur = String::new();
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

fn build_text_pdf_from_doc(
    path: &Path,
    size_bytes: u64,
    pdfium_dir: Option<&Path>,
    out_path: &Path,
) -> Result<usize> {
    let raw_lines = extract_text_lines_from_doc(path, size_bytes, pdfium_dir)?;
    let mut wrapped: Vec<String> = Vec::new();
    for raw_line in raw_lines {
        wrapped.extend(wrap_line_ascii(&raw_line, 86));
    }
    write_text_lines_to_pdf(&wrapped, 40, 10.5, out_path)
}

fn write_text_lines_to_pdf(
    lines: &[String],
    max_pages: usize,
    font_size: f32,
    out_path: &Path,
) -> Result<usize> {
    let safe_lines = if lines.is_empty() {
        vec!["Empty document".to_string()]
    } else {
        lines.to_vec()
    };

    const LINES_PER_PAGE: usize = 48;
    let pages: Vec<&[String]> = safe_lines
        .chunks(LINES_PER_PAGE)
        .take(max_pages.max(1))
        .collect();

    let mut pdf = Vec::<u8>::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let mut offsets: Vec<usize> = vec![0];

    // 1: Catalog, 2: Pages, 3: Helvetica Font, then pairs (Page, Contents) per page.
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    let kids: String = (0..pages.len())
        .map(|i| format!("{} 0 R", 4 + i * 2))
        .collect::<Vec<_>>()
        .join(" ");
    offsets.push(pdf.len());
    pdf.extend_from_slice(
        format!(
            "2 0 obj\n<< /Type /Pages /Kids [ {kids} ] /Count {} >>\nendobj\n",
            pages.len()
        )
        .as_bytes(),
    );

    offsets.push(pdf.len());
    pdf.extend_from_slice(
        b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n",
    );

    for (idx, page_lines) in pages.iter().enumerate() {
        let page_id = 4 + idx * 2;
        let content_id = page_id + 1;

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>\nendobj\n"
            )
            .as_bytes(),
        );

        let mut stream = format!("BT\n/F1 {font_size:.1} Tf\n48 744 Td\n14 TL\n");
        for l in *page_lines {
            stream.push_str(&format!("({}) Tj T*\n", escape_pdf_literal(l)));
        }
        stream.push_str("ET\n");

        offsets.push(pdf.len());
        pdf.extend_from_slice(
            format!(
                "{content_id} 0 obj\n<< /Length {} >>\nstream\n{stream}endstream\nendobj\n",
                stream.len()
            )
            .as_bytes(),
        );
    }

    let xref_offset = pdf.len();
    let total = offsets.len();
    pdf.extend_from_slice(format!("xref\n0 {total}\n0000000000 65535 f \n").as_bytes());
    for off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {total} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n")
            .as_bytes(),
    );

    fs::write(out_path, pdf)?;
    Ok(pages.len())
}

fn strip_solid_border_background(img: &DynamicImage, tolerance: u8) -> (DynamicImage, f64) {
    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w < 4 || h < 4 {
        return (DynamicImage::ImageRgba8(rgba), 0.0);
    }

    // Sample corner pixels to estimate outer solid matte color cleanly.
    let corners = [
        rgba.get_pixel(0, 0).0,
        rgba.get_pixel(w - 1, 0).0,
        rgba.get_pixel(0, h - 1).0,
        rgba.get_pixel(w - 1, h - 1).0,
    ];
    let avg_alpha = corners.iter().map(|c| c[3] as u32).sum::<u32>() / 4;
    if avg_alpha < 32 {
        return (DynamicImage::ImageRgba8(rgba), 0.0);
    }
    let bg_r = (corners.iter().map(|c| c[0] as u32).sum::<u32>() / 4) as i32;
    let bg_g = (corners.iter().map(|c| c[1] as u32).sum::<u32>() / 4) as i32;
    let bg_b = (corners.iter().map(|c| c[2] as u32).sum::<u32>() / 4) as i32;

    let hard_dist_sq = (tolerance.clamp(8, 110) as i32).pow(2) * 3;
    let soft_dist_sq = ((tolerance.clamp(8, 110) + 18) as i32).pow(2) * 3;

    let total_pixels = (w as usize) * (h as usize);
    let mut visited = vec![false; total_pixels];
    let mut queue = VecDeque::with_capacity((w + h) as usize * 2);

    let push_if_bg = |x: u32, y: u32, vis: &mut Vec<bool>, q: &mut VecDeque<(u32, u32)>| {
        let idx = (y as usize) * (w as usize) + (x as usize);
        if !vis[idx] {
            vis[idx] = true;
            q.push_back((x, y));
        }
    };

    for x in 0..w {
        push_if_bg(x, 0, &mut visited, &mut queue);
        push_if_bg(x, h - 1, &mut visited, &mut queue);
    }
    for y in 0..h {
        push_if_bg(0, y, &mut visited, &mut queue);
        push_if_bg(w - 1, y, &mut visited, &mut queue);
    }

    let mut cleared = 0usize;
    while let Some((x, y)) = queue.pop_front() {
        let px = rgba.get_pixel_mut(x, y);
        let dr = px[0] as i32 - bg_r;
        let dg = px[1] as i32 - bg_g;
        let db = px[2] as i32 - bg_b;
        let dist_sq = dr * dr + dg * dg + db * db;
        if dist_sq <= hard_dist_sq {
            px[3] = 0;
            cleared += 1;
            if x > 0 {
                push_if_bg(x - 1, y, &mut visited, &mut queue);
            }
            if x + 1 < w {
                push_if_bg(x + 1, y, &mut visited, &mut queue);
            }
            if y > 0 {
                push_if_bg(x, y - 1, &mut visited, &mut queue);
            }
            if y + 1 < h {
                push_if_bg(x, y + 1, &mut visited, &mut queue);
            }
        } else if dist_sq <= soft_dist_sq {
            // Feather anti-aliased foreground edges cleanly.
            let ratio =
                ((dist_sq - hard_dist_sq) as f32) / ((soft_dist_sq - hard_dist_sq).max(1) as f32);
            px[3] = ((px[3] as f32) * ratio).clamp(0.0, 255.0) as u8;
        }
    }

    let pct = (cleared as f64 / total_pixels.max(1) as f64) * 100.0;
    (DynamicImage::ImageRgba8(rgba), pct)
}

const DOCX_CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

const DOCX_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOCX_DOCUMENT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;

/// Strictly read-only 64x64 micro-thumbnail generator (images + optional PDF page 1) cached under `/tmp/filo-cache/thumbs/`.
pub fn generate_micro_thumbnail_with_pdfium(
    path: &Path,
    pdfium_dir: Option<&Path>,
) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use pdfium_render::prelude::{PdfBitmapFormat, PdfRenderConfig};
    use std::io::Cursor;

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())?;
    let is_image = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp");
    let is_pdf = ext == "pdf";
    if !is_image && !is_pdf {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    let max_bytes = if is_pdf {
        15 * 1024 * 1024
    } else {
        25 * 1024 * 1024
    };
    if !meta.is_file() || meta.len() == 0 || meta.len() > max_bytes {
        return None;
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let key = format!("{}|{}|{}", path.to_string_lossy(), meta.len(), mtime);
    let hash = blake3::hash(key.as_bytes()).to_hex();
    let thumb_dir = default_cache_dir().join("thumbs");
    let thumb_path = thumb_dir.join(format!("{}.png", &hash[..24]));
    if let Ok(cached) = fs::read(&thumb_path) {
        if !cached.is_empty() {
            return Some(format!("data:image/png;base64,{}", STANDARD.encode(cached)));
        }
    }

    let thumb: DynamicImage = if is_image {
        image::open(path).ok()?.thumbnail(64, 64)
    } else {
        let dir = pdfium_dir?;
        let pdfium = acquire_pdfium(Some(dir))?;
        let doc = pdfium.load_pdf_from_file(path, None).ok()?;
        let page = doc.pages().get(0).ok()?;
        let cfg = PdfRenderConfig::new()
            .set_target_width(128)
            .set_maximum_width(128)
            .set_maximum_height(160)
            .set_format(PdfBitmapFormat::BGRA);
        let bitmap = page.render_with_config(&cfg).ok()?;
        let w = bitmap.width().max(1) as u32;
        let h = bitmap.height().max(1) as u32;
        let rgba = bitmap.as_rgba_bytes();
        drop(bitmap);
        let img = image::RgbaImage::from_raw(w, h, rgba)?;
        DynamicImage::ImageRgba8(img).thumbnail(64, 64)
    };

    let mut png_bytes = Vec::with_capacity(4096);
    thumb
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .ok()?;
    if png_bytes.is_empty() {
        return None;
    }
    let _ = fs::create_dir_all(&thumb_dir);
    let _ = fs::write(&thumb_path, &png_bytes);
    Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png_bytes)
    ))
}

/// Strictly read-only 64x64 micro-thumbnail generator cached under `/tmp/filo-cache/thumbs/`.
pub fn generate_micro_thumbnail_data_url(path: &Path) -> Option<String> {
    generate_micro_thumbnail_with_pdfium(path, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;
    use tempfile::TempDir;

    #[test]
    fn image_resize_and_convert_leave_original_untouched() {
        let tmp = TempDir::new().expect("tempdir");
        let src = tmp.path().join("wide_screenshot.png");
        let out_dir = tmp.path().join("staged");

        let img = RgbaImage::from_fn(2400, 1200, |x, y| {
            image::Rgba([(x % 255) as u8, (y % 255) as u8, 210, 255])
        });
        DynamicImage::ImageRgba8(img)
            .save(&src)
            .expect("write png fixture");
        let before_bytes = fs::read(&src).expect("read original");

        let resized = execute_transform_in_dir(
            &src,
            &TransformAction::ImageResize { max_dimension: 960 },
            &out_dir,
            None,
        )
        .expect("resize png");
        assert!(Path::new(&resized.staged_path).exists());
        let decoded = image::open(&resized.staged_path).expect("reopen staged png");
        assert_eq!(decoded.width(), 960);
        assert_eq!(decoded.height(), 480);

        let webp = execute_transform_in_dir(
            &src,
            &TransformAction::ImageConvert {
                format: ImageOutputFormat::Webp,
                quality: 80,
            },
            &out_dir,
            None,
        )
        .expect("convert webp");
        assert_eq!(webp.extension, "webp");
        assert!(Path::new(&webp.staged_path).exists());

        // Original strictly untouched
        assert_eq!(fs::read(&src).expect("re-read original"), before_bytes);
    }

    #[test]
    fn csv_slice_extracts_matching_rows_only() {
        let tmp = TempDir::new().expect("tempdir");
        let src = tmp.path().join("ledger.csv");
        let out_dir = tmp.path().join("staged");

        fs::write(
            &src,
            "Invoice,Vendor,Amount\n8848,Alpha,100\n8849,Nordic Cloud,4200\n8850,Beta,300\n",
        )
        .expect("write csv");

        let sliced = execute_transform_in_dir(
            &src,
            &TransformAction::SpreadsheetSlice {
                filter_query: "8849".to_string(),
                max_rows: 50,
            },
            &out_dir,
            None,
        )
        .expect("slice csv");

        let staged_text = fs::read_to_string(&sliced.staged_path).expect("read slice");
        assert!(staged_text.contains("Invoice,Vendor,Amount"));
        assert!(staged_text.contains("8849,Nordic Cloud,4200"));
        assert!(!staged_text.contains("8848"));
        assert!(!staged_text.contains("8850"));
    }

    #[test]
    fn supported_actions_match_extension() {
        let pdf_actions = supported_actions_for_extension("pdf", None);
        assert_eq!(pdf_actions.len(), 6);
        let doc_actions = supported_actions_for_extension("docx", None);
        assert_eq!(doc_actions.len(), 2);
        let md_actions = supported_actions_for_extension("md", None);
        assert_eq!(md_actions.len(), 3);
        let img_actions = supported_actions_for_extension("png", None);
        assert_eq!(img_actions.len(), 7);
        let sheet_actions = supported_actions_for_extension("xlsx", Some("8849"));
        assert_eq!(sheet_actions.len(), 3);
        assert!(sheet_actions[0].hint.contains("8849"));
    }

    #[test]
    fn expanded_transforms_cover_images_to_pdf_sheet_pdf_and_text_to_docx() {
        let tmp = TempDir::new().expect("tempdir");
        let out_dir = tmp.path().join("staged");

        // 1. Single & Batch Images -> PDF (including transparent PNG composited on crisp white)
        let img1 = tmp.path().join("receipt_1.png");
        let img2 = tmp.path().join("receipt_2.jpg");
        DynamicImage::ImageRgba8(RgbaImage::from_fn(240, 320, |_, _| {
            image::Rgba([24, 96, 200, 180])
        }))
        .save(&img1)
        .unwrap();
        DynamicImage::ImageRgba8(RgbaImage::from_fn(320, 240, |_, _| {
            image::Rgba([240, 110, 60, 255])
        }))
        .to_rgb8()
        .save(&img2)
        .unwrap();

        let single_pdf =
            execute_transform_in_dir(&img1, &TransformAction::ImageToPdf, &out_dir, None)
                .expect("image to pdf");
        assert_eq!(single_pdf.extension, "pdf");
        assert!(fs::read(&single_pdf.staged_path)
            .unwrap()
            .starts_with(b"%PDF-1.4"));

        let multi_pdf = execute_batch_transform_in_dir(
            &[img1, img2],
            &BatchTransformAction::ImagesToPdf {
                output_name: Some("travel_receipts".to_string()),
            },
            &out_dir,
            None,
        )
        .expect("images batch to pdf");
        assert_eq!(multi_pdf.extension, "pdf");
        let pdf_bytes = fs::read(&multi_pdf.staged_path).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-1.4"));
        assert!(pdf_bytes.windows(9).any(|w| w == b"/Count 2 "));

        // 2. CSV/Spreadsheet -> PDF table
        let csv_path = tmp.path().join("q4_sales.csv");
        fs::write(
            &csv_path,
            "Deal,Customer,Amount\nD101,Northwind,$12000\nD102,Acme,$4500\n",
        )
        .unwrap();
        let sheet_pdf = execute_transform_in_dir(
            &csv_path,
            &TransformAction::SpreadsheetToPdf {
                filter_query: "Northwind".to_string(),
                max_rows: 50,
            },
            &out_dir,
            None,
        )
        .expect("sheet to pdf");
        let sheet_pdf_text =
            String::from_utf8_lossy(&fs::read(&sheet_pdf.staged_path).unwrap()).to_string();
        assert!(sheet_pdf_text.contains("Northwind"));
        assert!(!sheet_pdf_text.contains("Acme"));

        // 3. Text/Markdown -> Word (.docx) & Clean TXT
        let note_path = tmp.path().join("meeting_notes.md");
        fs::write(&note_path, "# Sprint Sync\n\nShip Phase 4 cleanly.\n").unwrap();
        let docx_out =
            execute_transform_in_dir(&note_path, &TransformAction::TextToDocx, &out_dir, None)
                .expect("text to docx");
        assert_eq!(docx_out.extension, "docx");
        assert!(Path::new(&docx_out.staged_path).exists());

        let txt_out = execute_transform_in_dir(
            &docx_out_path(&docx_out.staged_path),
            &TransformAction::DocToText,
            &out_dir,
            None,
        )
        .expect("docx to txt");
        assert_eq!(txt_out.extension, "txt");
        let extracted = fs::read_to_string(&txt_out.staged_path).unwrap();
        assert!(extracted.contains("Sprint Sync"));
    }

    fn docx_out_path(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn doc_to_pdf_bg_strip_and_batch_zip_and_rename_work_read_only() {
        let tmp = TempDir::new().expect("tempdir");
        let out_dir = tmp.path().join("staged");

        // 1. Markdown -> clean standalone PDF
        let md = tmp.path().join("notes.md");
        fs::write(
            &md,
            "# Q4 Summary\n\nNorthwind contract signed for $4,200.\n",
        )
        .unwrap();
        let pdf_out =
            execute_transform_in_dir(&md, &TransformAction::DocToPdf, &out_dir, None).unwrap();
        assert_eq!(pdf_out.extension, "pdf");
        assert!(fs::read(&pdf_out.staged_path)
            .unwrap()
            .starts_with(b"%PDF-1.4"));

        // 2. Strip white border background -> transparent PNG
        let png = tmp.path().join("badge.png");
        let img = RgbaImage::from_fn(32, 32, |x, y| {
            if (8..24).contains(&x) && (8..24).contains(&y) {
                image::Rgba([20, 40, 200, 255])
            } else {
                image::Rgba([255, 255, 255, 255])
            }
        });
        DynamicImage::ImageRgba8(img).save(&png).unwrap();
        let nobg = execute_transform_in_dir(
            &png,
            &TransformAction::ImageStripBackground { tolerance: 30 },
            &out_dir,
            None,
        )
        .unwrap();
        let stripped = image::open(&nobg.staged_path).unwrap().to_rgba8();
        assert_eq!(stripped.get_pixel(0, 0).0[3], 0);
        assert_eq!(stripped.get_pixel(16, 16).0[3], 255);

        // 3. Staged renamed copy leaves original untouched
        let renamed = execute_transform_in_dir(
            &md,
            &TransformAction::StageRenamedCopy {
                new_filename: "Clean_Q4_Summary".to_string(),
            },
            &out_dir,
            None,
        )
        .unwrap();
        assert_eq!(renamed.filename, "Clean_Q4_Summary.md");
        assert!(Path::new(&renamed.staged_path).exists());

        // 4. Multi-file ZIP archive
        let zipped = execute_batch_transform_in_dir(
            &[md.clone(), png.clone()],
            &BatchTransformAction::ZipBundle {
                archive_name: Some("q4_pack".to_string()),
            },
            &out_dir,
            None,
        )
        .unwrap();
        assert_eq!(zipped.extension, "zip");
        assert!(Path::new(&zipped.staged_path).exists());
    }

    #[test]
    fn filename_sanitization_unicode_pdf_and_transparent_matte_edge_cases() {
        assert_eq!(
            sanitize_target_filename("Report_v2.1", "pdf"),
            "Report_v2.1.pdf"
        );
        assert_eq!(sanitize_target_filename("Clean.docx", "pdf"), "Clean.docx");
        assert_eq!(
            escape_pdf_literal("Total “€450” → ₹1200"),
            "Total \"EUR 450\" -> INR 1200"
        );
        assert!(wrap_line_ascii(&"a".repeat(140), 60).len() >= 3);

        let transparent = DynamicImage::ImageRgba8(RgbaImage::from_fn(16, 16, |x, y| {
            if (6..10).contains(&x) && (6..10).contains(&y) {
                image::Rgba([0, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 0, 0])
            }
        }));
        let (out_img, pct) = strip_solid_border_background(&transparent, 30);
        assert_eq!(pct, 0.0);
        assert!(out_img.to_rgba8().get_pixel(8, 8).0[3] == 255);
    }

    #[test]
    fn phase_a_prevents_overlap_duplication_fake_doc_success_and_preserves_winansi_text() {
        let tmp = TempDir::new().expect("tempdir");
        let out_dir = tmp.path().join("staged");

        // 1. Long plain-text -> Word (.docx) must NOT duplicate 96-char overlaps across chunk boundaries
        let long_txt = tmp.path().join("long_contract.md");
        let body: String = (1..=35)
            .map(|i| format!("Clause {i:02}: Horizon Vendor confidentiality covenant line number {i:02}."))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&long_txt, &body).unwrap();
        let docx_res = execute_transform_in_dir(
            &long_txt,
            &TransformAction::TextToDocx,
            &out_dir,
            None,
        )
        .expect("long text to docx");
        let back_txt = execute_transform_in_dir(
            &PathBuf::from(&docx_res.staged_path),
            &TransformAction::DocToText,
            &out_dir,
            None,
        )
        .expect("docx back to txt");
        let roundtrip = fs::read_to_string(&back_txt.staged_path).unwrap();
        assert_eq!(roundtrip.matches("Clause 14:").count(), 1);
        assert_eq!(roundtrip.matches("Clause 35:").count(), 1);

        // 2. WinAnsi Latin-1 accents in DocToPdf are encoded cleanly (never turned into blank spaces)
        let accented = tmp.path().join("resume_cafe.txt");
        fs::write(&accented, "Café résumé — München").unwrap();
        let acc_pdf = execute_transform_in_dir(&accented, &TransformAction::DocToPdf, &out_dir, None)
            .expect("accented pdf");
        let pdf_bytes = fs::read(&acc_pdf.staged_path).unwrap();
        let pdf_str = String::from_utf8_lossy(&pdf_bytes);
        assert!(pdf_str.contains("/WinAnsiEncoding"));
        assert!(pdf_str.contains("\\351")); // 'é' octal in WinAnsi

        // 3. Unsupported binary .doc returns clear error instead of fake 1-line placeholder, and lists no actions
        assert!(supported_actions_for_extension("doc", None).is_empty());
        assert!(supported_actions_for_extension("heic", None).is_empty());
        let legacy_doc = tmp.path().join("old_memo.doc");
        fs::write(&legacy_doc, b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1fake doc").unwrap();
        assert!(execute_transform_in_dir(&legacy_doc, &TransformAction::DocToText, &out_dir, None).is_err());

        // 4. PdfCompress preserves ALL pages (25 pages > old 20-page truncation) & never bloats small text PDFs
        let pdfium_dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop/src-tauri/resources");
        if pdfium_dir.join("libpdfium.dylib").exists() {
            // Small vector PDF stays smaller than JPEG rasterization -> keeps lossless original
            let tiny_compressed = execute_transform_in_dir(
                &PathBuf::from(&acc_pdf.staged_path),
                &TransformAction::PdfCompress,
                &out_dir,
                Some(&pdfium_dir),
            )
            .expect("tiny pdf compress");
            assert_eq!(tiny_compressed.size_bytes, fs::metadata(&acc_pdf.staged_path).unwrap().len());
            assert!(tiny_compressed.summary.contains("kept lossless original"));

            // 25-page PDF preserves all 25 pages (never truncated at 20!)
            let lines_25: Vec<String> = (0..(25 * 48))
                .map(|i| format!("Row {i:04} section text for compression verification"))
                .collect();
            let big_text_pdf = out_dir.join("doc_25_pages.pdf");
            let written_pages = write_text_lines_to_pdf(&lines_25, 30, 10.5, &big_text_pdf).unwrap();
            assert_eq!(written_pages, 25);
            let comp_25 = execute_transform_in_dir(
                &big_text_pdf,
                &TransformAction::PdfCompress,
                &out_dir,
                Some(&pdfium_dir),
            )
            .expect("25-page pdf compress");
            let pdfium = acquire_pdfium(Some(&pdfium_dir)).unwrap();
            let reopened = pdfium.load_pdf_from_file(&comp_25.staged_path, None).unwrap();
            assert_eq!(reopened.pages().len(), 25);
        }
    }
}
