//! 100% Local Action Pipelines (`Transform -> Stage`).
//!
//! Strictly Read-Only on originals (`File::open`): every transformation writes a clean
//! ready-to-drop output inside `/tmp/filo-cache/transforms/` (or caller-provided cache dir).
//! Never edits, moves, or deletes user files, and makes zero external/cloud calls.

pub mod intent;

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub use intent::{
    parse_command_intent, resolve_transform_for_file, CommandActionHint, ParsedCommandIntent,
};

use calamine::{open_workbook_auto, Data, Reader};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::Writer;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::models::{ensure_matting_model_ready, matting_ready};
use crate::parsers::{acquire_pdfium, extract_clean_document_lines_with_warnings};
use crate::voice::ONNX_IDLE_TTL_SECS;
use crate::{default_cache_dir, shared_ort_env, FiloError, Result};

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
    ImageStripBackground,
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
                label: "Extract text to Word (.docx)".to_string(),
                hint: "Pull readable text paragraphs into an editable Word file (plain layout)"
                    .to_string(),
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
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif" => vec![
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
                label: "-> WebP (Lossless)".to_string(),
                hint: "Lossless WebP copy with EXIF/GPS metadata stripped".to_string(),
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
                label: "Remove Background".to_string(),
                hint: "Local AI subject cutout (u2netp.onnx) -> transparent PNG".to_string(),
                target_extension: "png".to_string(),
                action: TransformAction::ImageStripBackground,
            },
        ],
        "xlsx" | "xls" | "ods" | "csv" | "tsv" => {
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
    execute_transform_to_cache_with_models(source_path, action, pdfium_dir, None)
}

/// Transform a source file strictly read-only into Fi/o's local staging cache with explicit models directory.
pub fn execute_transform_to_cache_with_models(
    source_path: &Path,
    action: &TransformAction,
    pdfium_dir: Option<&Path>,
    models_dir: Option<&Path>,
) -> Result<TransformOutput> {
    let dir = default_cache_dir().join("transforms");
    execute_transform_in_dir_with_models(source_path, action, &dir, pdfium_dir, models_dir)
}

/// Parameterized staging directory version used by tests and benchmarks.
pub fn execute_transform_in_dir(
    source_path: &Path,
    action: &TransformAction,
    output_dir: &Path,
    pdfium_dir: Option<&Path>,
) -> Result<TransformOutput> {
    execute_transform_in_dir_with_models(source_path, action, output_dir, pdfium_dir, None)
}

/// Parameterized staging directory version with explicit local models directory for neural transforms.
pub fn execute_transform_in_dir_with_models(
    source_path: &Path,
    action: &TransformAction,
    output_dir: &Path,
    pdfium_dir: Option<&Path>,
    models_dir: Option<&Path>,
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
            let (lines, warnings) =
                extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            let para_count = write_docx_from_paragraphs(&lines, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let note = if warnings.is_empty() {
                String::new()
            } else {
                format!(" ({})", warnings.join("; "))
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "docx".to_string(),
                size_bytes,
                action_label: "Extract text to Word (.docx)".to_string(),
                summary: format!(
                    "Extracted {para_count} readable text paragraph(s) into Word (.docx){note}"
                ),
            })
        }
        TransformAction::PdfToTxt => {
            let out_name = format!("{stem}_text_{ts_ms}.txt");
            let out_path = output_dir.join(&out_name);
            let (lines, warnings) =
                extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            fs::write(&out_path, lines.join("\n"))?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let note = if warnings.is_empty() {
                String::new()
            } else {
                format!(" ({})", warnings.join("; "))
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "txt".to_string(),
                size_bytes,
                action_label: "PDF -> Text (.txt)".to_string(),
                summary: format!(
                    "Extracted {} lines cleanly into plain text{note}",
                    lines.len()
                ),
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
            let (action_label, summary) = match format {
                ImageOutputFormat::Webp => (
                    "-> WebP (Lossless)".to_string(),
                    format!(
                        "Lossless WebP copy (EXIF stripped; {} -> {})",
                        human_bytes(source_size),
                        human_bytes(size_bytes)
                    ),
                ),
                _ => (
                    format!("-> {}", format.extension().to_ascii_uppercase()),
                    format!(
                        "Converted cleanly & stripped metadata ({} -> {})",
                        human_bytes(source_size),
                        human_bytes(size_bytes)
                    ),
                ),
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: format.extension().to_string(),
                size_bytes,
                action_label,
                summary,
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
            let (page_cnt, omitted_lines, warnings) =
                build_text_pdf_from_doc(source_path, source_size, pdfium_dir, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let mut notes = Vec::new();
            if omitted_lines > 0 {
                notes.push(format!(
                    "capped at 200 pages ({omitted_lines} trailing lines omitted)"
                ));
            }
            notes.extend(warnings);
            let trunc_note = if notes.is_empty() {
                String::new()
            } else {
                format!(" — {}", notes.join("; "))
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Export -> PDF".to_string(),
                summary: format!(
                    "Generated {page_cnt}-page clean PDF ({}){trunc_note}",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::DocToText => {
            let out_name = format!("{stem}_clean_{ts_ms}.txt");
            let out_path = output_dir.join(&out_name);
            let (lines, warnings) =
                extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            fs::write(&out_path, lines.join("\n"))?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let note = if warnings.is_empty() {
                String::new()
            } else {
                format!(" ({})", warnings.join("; "))
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "txt".to_string(),
                size_bytes,
                action_label: "Export -> Text (.txt)".to_string(),
                summary: format!("Extracted {} clean lines into text{note}", lines.len()),
            })
        }
        TransformAction::TextToDocx => {
            let out_name = format!("{stem}_{ts_ms}.docx");
            let out_path = output_dir.join(&out_name);
            let (lines, warnings) =
                extract_text_lines_from_doc(source_path, source_size, pdfium_dir)?;
            let para_count = write_docx_from_paragraphs(&lines, &out_path)?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let note = if warnings.is_empty() {
                String::new()
            } else {
                format!(" ({})", warnings.join("; "))
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "docx".to_string(),
                size_bytes,
                action_label: "Text -> Word (.docx)".to_string(),
                summary: format!("Packaged {para_count} paragraph(s) into Word{note}"),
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
            let (matched, pages, omitted_lines) = render_spreadsheet_to_pdf(
                source_path,
                filter_query.as_str(),
                (*max_rows).clamp(1, 500),
                &out_path,
            )?;
            let size_bytes = fs::metadata(&out_path)?.len();
            let trunc_note = if omitted_lines > 0 {
                format!(" — capped at 200 pages ({omitted_lines} trailing lines omitted)")
            } else {
                String::new()
            };
            Ok(TransformOutput {
                source_path: source_path.to_string_lossy().to_string(),
                staged_path: out_path.to_string_lossy().to_string(),
                filename: out_name,
                extension: "pdf".to_string(),
                size_bytes,
                action_label: "Sheet -> PDF Table".to_string(),
                summary: format!(
                    "Rendered {matched} row(s) across {pages} PDF page(s) ({}){trunc_note}",
                    human_bytes(size_bytes)
                ),
            })
        }
        TransformAction::ImageStripBackground => {
            let img = load_image_read_only(source_path)?;
            let (out_img, removed_pct) = strip_background_with_matting(&img, models_dir)?;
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
                action_label: "Remove Background (.png)".to_string(),
                summary: format!(
                    "Cut out subject locally ({removed_pct:.0}% background cleared -> transparent PNG)"
                ),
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
    } else if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif"
    ) {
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
) -> Result<(Vec<String>, Vec<String>)> {
    extract_clean_document_lines_with_warnings(path, size_bytes, pdfium_dir)
}

fn sanitize_xml_text(raw: &str) -> String {
    raw.chars()
        .filter(|&ch| {
            let code = ch as u32;
            ch == '\t'
                || ch == '\n'
                || ch == '\r'
                || ((0x20..=0xD7FF).contains(&code)
                    || (0xE000..=0xFFFD).contains(&code)
                    || (0x10000..=0x10FFFF).contains(&code))
        })
        .collect()
}

fn write_docx_from_paragraphs(paragraphs: &[String], out_path: &Path) -> Result<usize> {
    let safe_paras: Vec<String> = if paragraphs.is_empty() {
        vec!["Empty document".to_string()]
    } else {
        paragraphs.iter().map(|p| sanitize_xml_text(p)).collect()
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

    zip.start_file("word/styles.xml", opts).map_err(zip_err)?;
    zip.write_all(DOCX_STYLES_XML.as_bytes())?;

    zip.start_file("word/settings.xml", opts).map_err(zip_err)?;
    zip.write_all(DOCX_SETTINGS_XML.as_bytes())?;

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
        let trimmed = para.trim();
        let (style_id, body_text): (Option<&str>, &str) =
            if let Some(rest) = trimmed.strip_prefix("## ") {
                let clean = rest.trim();
                if clean.is_empty() {
                    (None, para.as_str())
                } else {
                    (Some("Heading2"), clean)
                }
            } else if let Some(rest) = trimmed.strip_prefix("# ") {
                let clean = rest.trim();
                if clean.is_empty() {
                    (None, para.as_str())
                } else {
                    (Some("Heading1"), clean)
                }
            } else {
                (None, para.as_str())
            };

        writer
            .write_event(Event::Start(BytesStart::new("w:p")))
            .map_err(xml_err)?;
        if let Some(style) = style_id {
            writer
                .write_event(Event::Start(BytesStart::new("w:pPr")))
                .map_err(xml_err)?;
            let mut p_style = BytesStart::new("w:pStyle");
            p_style.push_attribute(("w:val", style));
            writer.write_event(Event::Empty(p_style)).map_err(xml_err)?;
            writer
                .write_event(Event::End(BytesEnd::new("w:pPr")))
                .map_err(xml_err)?;
        }
        writer
            .write_event(Event::Start(BytesStart::new("w:r")))
            .map_err(xml_err)?;
        let mut t = BytesStart::new("w:t");
        t.push_attribute(("xml:space", "preserve"));
        writer.write_event(Event::Start(t)).map_err(xml_err)?;
        writer
            .write_event(Event::Text(BytesText::new(body_text)))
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
        .write_event(Event::Start(BytesStart::new("w:sectPr")))
        .map_err(xml_err)?;
    let mut pg_sz = BytesStart::new("w:pgSz");
    pg_sz.push_attribute(("w:w", "12240"));
    pg_sz.push_attribute(("w:h", "15840"));
    writer.write_event(Event::Empty(pg_sz)).map_err(xml_err)?;
    let mut pg_mar = BytesStart::new("w:pgMar");
    pg_mar.push_attribute(("w:top", "1440"));
    pg_mar.push_attribute(("w:right", "1440"));
    pg_mar.push_attribute(("w:bottom", "1440"));
    pg_mar.push_attribute(("w:left", "1440"));
    writer.write_event(Event::Empty(pg_mar)).map_err(xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("w:sectPr")))
        .map_err(xml_err)?;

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

    // Never rasterize selectable-text/vector PDFs into blurry JPEGs: keep the crisp lossless original.
    let mut total_native_alnum = 0usize;
    for page in document.pages().iter() {
        let raw_text = page.text().map(|tp| tp.all()).unwrap_or_default();
        total_native_alnum += raw_text.chars().filter(|c| c.is_alphanumeric()).count();
        if total_native_alnum >= 40 {
            let mut src_file = File::open(pdf_path)?;
            let mut out_file = File::create(out_path)?;
            std::io::copy(&mut src_file, &mut out_file)?;
            return Ok((total_pages, true));
        }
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

    // Scanned / image-only PDF: compress all pages (never drop pages silently).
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
    // Size-regression guard: never bloat an already-compact PDF.
    if (compact_pdf.len() as u64) >= source_bytes {
        let mut src_file = File::open(pdf_path)?;
        let mut out_file = File::create(out_path)?;
        std::io::copy(&mut src_file, &mut out_file)?;
        return Ok((total_pages, true));
    }

    fs::write(out_path, compact_pdf)?;
    Ok((pages_written, false))
}

fn format_excel_cell(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract().abs() < 1e-9 {
                format!("{f:.0}")
            } else {
                let rounded = (f * 1_000_000.0).round() / 1_000_000.0;
                rounded.to_string()
            }
        }
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
        Data::Error(e) => format!("{e:?}"),
    }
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

    if ext == "csv" || ext == "tsv" {
        let ro = File::open(path)?;
        let delim = if ext == "tsv" { b'\t' } else { b',' };
        let mut rdr = csv::ReaderBuilder::new()
            .delimiter(delim)
            .flexible(true)
            .from_reader(ro);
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
        let mut first_sheet_headers: Option<Vec<String>> = None;

        for sheet_name in sheet_names {
            if out_rows.len() >= max_rows {
                break;
            }
            if let Ok(range) = workbook.worksheet_range(&sheet_name) {
                let mut rows_iter = range.rows();
                let mut headers: Vec<String> = Vec::new();
                for candidate in &mut rows_iter {
                    let cols: Vec<String> = candidate.iter().map(format_excel_cell).collect();
                    if cols.iter().any(|c| !c.is_empty()) {
                        headers = cols;
                        break;
                    }
                }
                if headers.is_empty() {
                    continue;
                }

                let mut emitted_section_header = false;
                for raw_row in rows_iter {
                    let row: Vec<String> = raw_row.iter().map(format_excel_cell).collect();
                    if row.iter().all(|c| c.is_empty()) {
                        continue;
                    }
                    if row_matches(&row) {
                        if first_sheet_headers.is_none() {
                            first_sheet_headers = Some(headers.clone());
                            out_headers.push("Sheet".to_string());
                            out_headers.extend(headers.iter().cloned());
                        } else if !emitted_section_header
                            && first_sheet_headers.as_ref() != Some(&headers)
                        {
                            // Preserve distinct per-sheet column headers instead of shifting columns silently.
                            let mut sheet_cols = vec![format!("[Sheet: {sheet_name}]")];
                            sheet_cols.extend(headers.iter().cloned());
                            out_rows.push(sheet_cols);
                            emitted_section_header = true;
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
) -> Result<(usize, usize, usize)> {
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
        lines.extend(wrap_line_for_pdf(&headers.join("  |  "), 512.0, 9.5));
        lines.push("-".repeat(78));
    }
    for row in &rows {
        lines.extend(wrap_line_for_pdf(&row.join("  |  "), 512.0, 9.5));
    }
    if rows.is_empty() {
        lines.push("No matching spreadsheet rows found.".to_string());
    }
    let (pages, omitted) = write_text_lines_to_pdf_with_stats(&lines, 200, 9.5, out_path)?;
    Ok((rows.len(), pages, omitted))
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
            'Ā' | 'ā' | 'Ă' | 'ă' | 'Ą' | 'ą' => {
                out.push(if ch.is_uppercase() { 'A' } else { 'a' })
            }
            'Ć' | 'ć' | 'Č' | 'č' => out.push(if ch.is_uppercase() { 'C' } else { 'c' }),
            'Ł' | 'ł' => out.push(if ch.is_uppercase() { 'L' } else { 'l' }),
            'Ń' | 'ń' | 'Ň' | 'ň' => out.push(if ch.is_uppercase() { 'N' } else { 'n' }),
            'Ś' | 'ś' | 'Š' | 'š' => out.push(if ch.is_uppercase() { 'S' } else { 's' }),
            'Ź' | 'ź' | 'Ż' | 'ż' | 'Ž' | 'ž' => {
                out.push(if ch.is_uppercase() { 'Z' } else { 'z' })
            }
            _ => out.push(' '),
        }
    }
    out
}

fn char_width_pts(ch: char, font_size: f32) -> f32 {
    match ch {
        ' ' => 0.28 * font_size,
        'i' | 'l' | 'I' | '1' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | '/' | 't' | 'f'
        | 'r' | 'j' => 0.34 * font_size,
        'M' | 'W' | 'm' | 'w' | '@' | '%' | '&' | '#' | '€' => 0.86 * font_size,
        c if c.is_ascii_uppercase() => 0.68 * font_size,
        c if c.is_ascii_digit() || matches!(c, '+' | '=' | '$' | '~') => 0.56 * font_size,
        _ => 0.53 * font_size,
    }
}

fn wrap_line_for_pdf(line: &str, max_pt_width: f32, font_size: f32) -> Vec<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return vec![String::new()];
    }
    let budget = max_pt_width.max(120.0);
    let space_w = 0.28 * font_size;
    let mut rows = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0.0_f32;

    for word in trimmed.split_whitespace() {
        let word_w: f32 = word.chars().map(|c| char_width_pts(c, font_size)).sum();
        if word_w > budget {
            if !cur.is_empty() {
                rows.push(cur);
                cur = String::new();
                cur_w = 0.0;
            }
            let mut chunk = String::new();
            let mut chunk_w = 0.0_f32;
            for ch in word.chars() {
                let cw = char_width_pts(ch, font_size);
                if chunk_w + cw > budget && !chunk.is_empty() {
                    rows.push(chunk);
                    chunk = String::new();
                    chunk_w = 0.0;
                }
                chunk.push(ch);
                chunk_w += cw;
            }
            if !chunk.is_empty() {
                cur = chunk;
                cur_w = chunk_w;
            }
            continue;
        }
        let needed = if cur.is_empty() {
            word_w
        } else {
            cur_w + space_w + word_w
        };
        if !cur.is_empty() && needed > budget {
            rows.push(cur);
            cur = word.to_string();
            cur_w = word_w;
        } else {
            if !cur.is_empty() {
                cur.push(' ');
                cur_w += space_w;
            }
            cur.push_str(word);
            cur_w += word_w;
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

#[cfg(test)]
fn wrap_line_ascii(line: &str, width: usize) -> Vec<String> {
    let approx_pt = (width.max(16) as f32) * 0.54 * 10.5;
    wrap_line_for_pdf(line, approx_pt, 10.5)
}

fn build_text_pdf_from_doc(
    path: &Path,
    size_bytes: u64,
    pdfium_dir: Option<&Path>,
    out_path: &Path,
) -> Result<(usize, usize, Vec<String>)> {
    let (raw_lines, warnings) = extract_text_lines_from_doc(path, size_bytes, pdfium_dir)?;
    let mut wrapped: Vec<String> = Vec::new();
    for raw_line in raw_lines {
        wrapped.extend(wrap_line_for_pdf(&raw_line, 512.0, 10.5));
    }
    let (pages, omitted) = write_text_lines_to_pdf_with_stats(&wrapped, 200, 10.5, out_path)?;
    Ok((pages, omitted, warnings))
}

#[cfg_attr(not(test), allow(dead_code))]
fn write_text_lines_to_pdf(
    lines: &[String],
    max_pages: usize,
    font_size: f32,
    out_path: &Path,
) -> Result<usize> {
    Ok(write_text_lines_to_pdf_with_stats(lines, max_pages, font_size, out_path)?.0)
}

fn write_text_lines_to_pdf_with_stats(
    lines: &[String],
    max_pages: usize,
    font_size: f32,
    out_path: &Path,
) -> Result<(usize, usize)> {
    let safe_lines = if lines.is_empty() {
        vec!["Empty document".to_string()]
    } else {
        lines.to_vec()
    };

    let leading = (font_size * 1.34).round().clamp(11.0, 24.0) as usize;
    let lines_per_page = (672 / leading).clamp(24, 62);
    let max_kept_lines = max_pages.max(1).saturating_mul(lines_per_page);
    let omitted_lines = safe_lines.len().saturating_sub(max_kept_lines);
    let pages: Vec<&[String]> = safe_lines
        .chunks(lines_per_page)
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

        let mut stream = format!("BT\n/F1 {font_size:.1} Tf\n48 744 Td\n{leading} TL\n");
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
    Ok((pages.len(), omitted_lines))
}

struct LoadedMattingSession {
    model_path: PathBuf,
    session: Session,
    last_used: Instant,
}

static MATTING_SESSION: Mutex<Option<LoadedMattingSession>> = Mutex::new(None);

/// Unload the cached `u2netp.onnx` matting session if idle past `ONNX_IDLE_TTL_SECS`.
pub fn maybe_unload_idle_matting() -> bool {
    let Ok(mut guard) = MATTING_SESSION.lock() else {
        return false;
    };
    if let Some(ref loaded) = *guard {
        if loaded.last_used.elapsed() >= Duration::from_secs(ONNX_IDLE_TTL_SECS) {
            *guard = None;
            return true;
        }
    }
    false
}

fn resolve_matting_model_path(models_dir: Option<&Path>) -> Result<PathBuf> {
    if let Some(dir) = models_dir {
        return ensure_matting_model_ready(dir);
    }
    if let Some(default_dir) = dirs::data_dir()
        .map(|d| d.join("com.filo.app/models"))
        .filter(|d| matting_ready(d))
    {
        return Ok(default_dir.join("u2netp/u2netp.onnx"));
    }
    Err(FiloError::Model(
        "Background removal requires the offline u2netp.onnx model (4.6 MB). Download models in Fi/o Setup or Settings first."
            .to_string(),
    ))
}

fn strip_background_with_matting(
    img: &DynamicImage,
    models_dir: Option<&Path>,
) -> Result<(DynamicImage, f64)> {
    let model_path = resolve_matting_model_path(models_dir)?;
    remove_background_with_model_file(img, &model_path)
}

fn remove_background_with_model_file(
    img: &DynamicImage,
    model_path: &Path,
) -> Result<(DynamicImage, f64)> {
    if !model_path.exists() {
        return Err(FiloError::Model(format!(
            "Background removal model not found at {}",
            model_path.display()
        )));
    }
    let (orig_w, orig_h) = (img.width(), img.height());
    if orig_w == 0 || orig_h == 0 {
        return Err(FiloError::InvalidArgument(
            "image has zero dimensions".to_string(),
        ));
    }

    const NET_SIZE: usize = 320;
    const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
    const STD: [f32; 3] = [0.229, 0.224, 0.225];

    // Preserve aspect ratio by letterboxing onto a square 320x320 canvas padded with border color,
    // then cropping back out before upscaling to (orig_w, orig_h).
    let fit = img
        .resize(NET_SIZE as u32, NET_SIZE as u32, FilterType::Triangle)
        .to_rgb8();
    let fit_w = fit.width().max(1);
    let fit_h = fit.height().max(1);
    let pad_x = (NET_SIZE as u32 - fit_w) / 2;
    let pad_y = (NET_SIZE as u32 - fit_h) / 2;
    let c0 = fit.get_pixel(0, 0).0;
    let c1 = fit.get_pixel(fit_w - 1, 0).0;
    let c2 = fit.get_pixel(0, fit_h - 1).0;
    let c3 = fit.get_pixel(fit_w - 1, fit_h - 1).0;
    let pad_color = image::Rgb([
        ((u16::from(c0[0]) + u16::from(c1[0]) + u16::from(c2[0]) + u16::from(c3[0])) / 4) as u8,
        ((u16::from(c0[1]) + u16::from(c1[1]) + u16::from(c2[1]) + u16::from(c3[1])) / 4) as u8,
        ((u16::from(c0[2]) + u16::from(c1[2]) + u16::from(c2[2]) + u16::from(c3[2])) / 4) as u8,
    ]);
    let mut padded = image::RgbImage::from_pixel(NET_SIZE as u32, NET_SIZE as u32, pad_color);
    image::imageops::replace(&mut padded, &fit, i64::from(pad_x), i64::from(pad_y));

    let mut nchw = vec![0.0_f32; 3 * NET_SIZE * NET_SIZE];
    let plane = NET_SIZE * NET_SIZE;
    for y in 0..NET_SIZE {
        for x in 0..NET_SIZE {
            let p = padded.get_pixel(x as u32, y as u32).0;
            let idx = y * NET_SIZE + x;
            nchw[idx] = ((p[0] as f32 / 255.0) - MEAN[0]) / STD[0];
            nchw[plane + idx] = ((p[1] as f32 / 255.0) - MEAN[1]) / STD[1];
            nchw[2 * plane + idx] = ((p[2] as f32 / 255.0) - MEAN[2]) / STD[2];
        }
    }

    let mut guard = MATTING_SESSION
        .lock()
        .map_err(|_| FiloError::Model("matting session mutex poisoned".to_string()))?;
    let need_reload = guard.as_ref().is_none_or(|s| s.model_path != model_path);
    if need_reload {
        let env = shared_ort_env()?;
        let session = Session::builder(env)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_memory_pattern(true)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_intra_threads(2)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .commit_from_file(model_path)
            .map_err(|e| FiloError::Model(format!("failed loading u2netp.onnx: {e}")))?;
        *guard = Some(LoadedMattingSession {
            model_path: model_path.to_path_buf(),
            session,
            last_used: Instant::now(),
        });
    }

    let loaded = guard.as_mut().expect("matting session loaded");
    loaded.last_used = Instant::now();
    let input_name = loaded
        .session
        .inputs()
        .first()
        .map(|i| i.name().to_string())
        .ok_or_else(|| FiloError::Model("u2netp.onnx missing input tensor".to_string()))?;
    let output_name = loaded
        .session
        .outputs()
        .first()
        .map(|o| o.name().to_string())
        .ok_or_else(|| FiloError::Model("u2netp.onnx missing output tensor".to_string()))?;

    let input_tensor = Tensor::from_array(([1, 3, NET_SIZE, NET_SIZE], nchw.into_boxed_slice()))
        .map_err(|e| FiloError::Model(e.to_string()))?;
    let outputs = loaded
        .session
        .run(ort::inputs![input_name.as_str() => input_tensor])
        .map_err(|e| FiloError::Model(format!("u2netp inference failed: {e}")))?;
    let (_shape, raw_matte) = outputs[output_name.as_str()]
        .try_extract_tensor::<f32>()
        .map_err(|e| FiloError::Model(format!("u2netp matte extract failed: {e}")))?;

    if raw_matte.len() < plane {
        return Err(FiloError::Model(format!(
            "unexpected u2netp matte length: {} < {plane}",
            raw_matte.len()
        )));
    }
    let slice = &raw_matte[..plane];
    let has_logits = slice.iter().any(|&v| !(-0.05..=1.05).contains(&v));
    let mut probs = Vec::with_capacity(plane);
    let mut min_p = f32::INFINITY;
    let mut max_p = 0.0_f32;
    for &v in slice {
        let p = if has_logits {
            1.0 / (1.0 + (-v).exp())
        } else {
            v
        };
        let clean = if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            0.0
        };
        min_p = min_p.min(clean);
        max_p = max_p.max(clean);
        probs.push(clean);
    }

    let span = max_p - min_p;
    let use_norm = max_p >= 0.22 && span >= 0.15;
    let mut mask_320 = GrayImage::new(NET_SIZE as u32, NET_SIZE as u32);
    for (idx, p) in probs.into_iter().enumerate() {
        let norm = if use_norm { (p - min_p) / span } else { p };
        // Gentle S-ramp cleans soft background haze while preserving anti-aliased subject edges.
        let shaped = ((norm - 0.08) / 0.84).clamp(0.0, 1.0);
        let x = (idx % NET_SIZE) as u32;
        let y = (idx / NET_SIZE) as u32;
        mask_320.put_pixel(x, y, Luma([(shaped * 255.0).round() as u8]));
    }

    let cropped_mask = image::imageops::crop_imm(&mask_320, pad_x, pad_y, fit_w, fit_h).to_image();
    let upscaled = image::imageops::resize(&cropped_mask, orig_w, orig_h, FilterType::Triangle);
    let mut rgba = img.to_rgba8();
    let total_pixels = (orig_w as usize) * (orig_h as usize);
    let mut cleared = 0usize;
    for y in 0..orig_h {
        for x in 0..orig_w {
            let matte_a = upscaled.get_pixel(x, y).0[0] as u32;
            let px = rgba.get_pixel_mut(x, y);
            let combined_a = ((px[3] as u32) * matte_a) / 255;
            px[3] = combined_a as u8;
            if combined_a < 24 {
                cleared += 1;
            }
        }
    }

    let pct = (cleared as f64 / total_pixels.max(1) as f64) * 100.0;
    Ok((DynamicImage::ImageRgba8(rgba), pct))
}

const DOCX_CONTENT_TYPES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
  <Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>
</Types>"#;

const DOCX_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

const DOCX_DOCUMENT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>
</Relationships>"#;

const DOCX_STYLES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:docDefaults>
    <w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="22"/></w:rPr></w:rPrDefault>
    <w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>
  </w:docDefaults>
  <w:style w:type="paragraph" w:default="1" w:styleId="Normal">
    <w:name w:val="Normal"/>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:spacing w:before="240" w:after="100"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="32"/></w:rPr>
  </w:style>
  <w:style w:type="paragraph" w:styleId="Heading2">
    <w:name w:val="heading 2"/>
    <w:basedOn w:val="Normal"/>
    <w:pPr><w:spacing w:before="200" w:after="80"/></w:pPr>
    <w:rPr><w:b/><w:sz w:val="26"/></w:rPr>
  </w:style>
</w:styles>"#;

const DOCX_SETTINGS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:zoom w:percent="100"/>
</w:settings>"#;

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
    let is_image = matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif"
    );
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

        // 2. Neural subject matting model rejects cleanly if missing offline
        let png = tmp.path().join("badge.png");
        let img = RgbaImage::from_fn(32, 32, |x, y| {
            if (8..24).contains(&x) && (8..24).contains(&y) {
                image::Rgba([20, 40, 200, 255])
            } else {
                image::Rgba([255, 255, 255, 255])
            }
        });
        DynamicImage::ImageRgba8(img).save(&png).unwrap();
        let dyn_img = load_image_read_only(&png).unwrap();
        assert!(
            remove_background_with_model_file(&dyn_img, &tmp.path().join("missing_u2netp.onnx"))
                .is_err(),
            "missing u2netp.onnx must error explicitly instead of corner flood-fill"
        );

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
        let tmp = TempDir::new().expect("tempdir");
        let out_dir = tmp.path().join("staged");
        fs::create_dir_all(&out_dir).unwrap();
        assert!(wrap_line_for_pdf(&"W".repeat(80), 512.0, 10.5).len() >= 2);
        let control_docx = out_dir.join("sanitized.docx");
        write_docx_from_paragraphs(&["Hello\x00World\x0B!".to_string()], &control_docx).unwrap();
        let control_txt =
            execute_transform_in_dir(&control_docx, &TransformAction::DocToText, &out_dir, None)
                .unwrap();
        assert!(fs::read_to_string(&control_txt.staged_path)
            .unwrap()
            .contains("HelloWorld!"));
    }

    #[test]
    #[ignore = "downloads u2netp.onnx (~4.6 MB) and verifies live neural background removal"]
    fn live_u2netp_matting_cuts_subject_cleanly() {
        let models_dir = dirs::data_dir()
            .expect("data dir")
            .join("com.filo.app/models");
        let model_path = ensure_matting_model_ready(&models_dir).expect("u2netp download+verify");
        assert!(model_path.exists());

        let tmp = TempDir::new().expect("tempdir");
        let src = tmp.path().join("subject_card.png");
        // High-contrast dark organic silhouette centered on bright studio backdrop
        let img = RgbaImage::from_fn(320, 320, |x, y| {
            let dx = x as f32 - 160.0;
            let dy = y as f32 - 160.0;
            if dx * dx + dy * dy <= 70.0 * 70.0 {
                image::Rgba([28, 36, 48, 255])
            } else {
                image::Rgba([244, 245, 248, 255])
            }
        });
        DynamicImage::ImageRgba8(img).save(&src).unwrap();

        let t0 = Instant::now();
        let out = execute_transform_in_dir_with_models(
            &src,
            &TransformAction::ImageStripBackground,
            tmp.path(),
            None,
            Some(&models_dir),
        )
        .expect("u2netp strip bg");
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let rgba = image::open(&out.staged_path).unwrap().to_rgba8();
        let corner_a = rgba.get_pixel(4, 4).0[3];
        let center_a = rgba.get_pixel(160, 160).0[3];
        eprintln!(
            "u2netp live cutout in {elapsed_ms:.1}ms -> corner_alpha={corner_a} center_alpha={center_a} summary={}",
            out.summary
        );
        assert!(corner_a < 40, "expected corner transparent, got {corner_a}");
        assert!(center_a > 200, "expected subject opaque, got {center_a}");
    }

    #[test]
    fn phase_a_prevents_overlap_duplication_fake_doc_success_and_preserves_winansi_text() {
        let tmp = TempDir::new().expect("tempdir");
        let out_dir = tmp.path().join("staged");

        // 1. Long plain-text -> Word (.docx) must NOT duplicate 96-char overlaps across chunk boundaries
        let long_txt = tmp.path().join("long_contract.md");
        let body: String = (1..=35)
            .map(|i| {
                format!(
                    "Clause {i:02}: Horizon Vendor confidentiality covenant line number {i:02}."
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&long_txt, &body).unwrap();
        let docx_res =
            execute_transform_in_dir(&long_txt, &TransformAction::TextToDocx, &out_dir, None)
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
        let acc_pdf =
            execute_transform_in_dir(&accented, &TransformAction::DocToPdf, &out_dir, None)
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
        assert!(
            execute_transform_in_dir(&legacy_doc, &TransformAction::DocToText, &out_dir, None)
                .is_err()
        );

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
            assert_eq!(
                tiny_compressed.size_bytes,
                fs::metadata(&acc_pdf.staged_path).unwrap().len()
            );
            assert!(tiny_compressed.summary.contains("kept lossless original"));

            // 25-page PDF preserves all 25 pages (never truncated at 20!)
            let lines_25: Vec<String> = (0..(25 * 48))
                .map(|i| format!("Row {i:04} section text for compression verification"))
                .collect();
            let big_text_pdf = out_dir.join("doc_25_pages.pdf");
            let written_pages =
                write_text_lines_to_pdf(&lines_25, 30, 10.5, &big_text_pdf).unwrap();
            assert_eq!(written_pages, 25);
            let comp_25 = execute_transform_in_dir(
                &big_text_pdf,
                &TransformAction::PdfCompress,
                &out_dir,
                Some(&pdfium_dir),
            )
            .expect("25-page pdf compress");
            let pdfium = acquire_pdfium(Some(&pdfium_dir)).unwrap();
            let reopened = pdfium
                .load_pdf_from_file(&comp_25.staged_path, None)
                .unwrap();
            assert_eq!(reopened.pages().len(), 25);
        }
    }
}
