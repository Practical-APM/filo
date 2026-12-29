//! Local, zero-download OCR engine for images and scanned PDF pages.
//!
//! On macOS, delegates text recognition directly to Apple's hardware-accelerated
//! `Vision.framework` (`VNRecognizeTextRequest`), adding **0 MB** to app download
//! size and keeping persistent heap usage flat by draining an `autoreleasepool`
//! after every image or page. Non-macOS targets compile cleanly with a no-op stub
//! until platform parity is implemented.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ColorType, ImageEncoder};

use crate::{FiloError, Result};

/// Safety cap for standalone image OCR reads so huge RAW/TIFF dumps never spike RAM.
pub const MAX_OCR_IMAGE_BYTES: u64 = 25 * 1024 * 1024;
const MIN_OCR_IMAGE_BYTES: usize = 32;

/// Image extensions decoded natively by macOS Vision (`ImageIO`) in read-only mode.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "heic", "heif", "tiff", "tif", "bmp", "gif",
];

/// Returns `true` when `ext` (case-insensitive, without leading dot) is a supported OCR image format.
pub fn is_image_extension(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    IMAGE_EXTENSIONS.contains(&lower.as_str())
}

/// Strictly read-only OCR over an image file on disk (`File::open`, capped at [`MAX_OCR_IMAGE_BYTES`]).
pub fn recognize_image_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let meta_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if meta_len > MAX_OCR_IMAGE_BYTES || (meta_len > 0 && (meta_len as usize) < MIN_OCR_IMAGE_BYTES)
    {
        return Ok(String::new());
    }

    let mut bytes = Vec::with_capacity((meta_len as usize).min(4 * 1024 * 1024));
    let mut limited = (&mut file).take(MAX_OCR_IMAGE_BYTES + 1);
    limited.read_to_end(&mut bytes)?;
    if bytes.len() < MIN_OCR_IMAGE_BYTES || (bytes.len() as u64) > MAX_OCR_IMAGE_BYTES {
        return Ok(String::new());
    }

    recognize_image_bytes(&bytes)
}

/// Encodes an in-memory RGBA8 buffer (such as a rendered PDF page) using fast zero-filter PNG
/// in RAM (zero temp files) and extracts text with local OCR.
pub fn recognize_rgba_bytes(width: u32, height: u32, rgba: &[u8]) -> Result<String> {
    if width == 0 || height == 0 {
        return Ok(String::new());
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4));
    if expected != Some(rgba.len()) {
        return Err(FiloError::InvalidArgument(format!(
            "rgba buffer length {} does not match {}x{}x4",
            rgba.len(),
            width,
            height
        )));
    }

    let mut png_bytes = Vec::with_capacity(rgba.len() / 8 + 1024);
    let encoder =
        PngEncoder::new_with_quality(&mut png_bytes, CompressionType::Fast, FilterType::NoFilter);
    encoder
        .write_image(rgba, width, height, ColorType::Rgba8.into())
        .map_err(|e| FiloError::InvalidArgument(format!("png encode failed: {e}")))?;

    recognize_image_bytes(&png_bytes)
}

/// Runs 100% local on-device OCR on encoded image bytes (`PNG`, `JPEG`, `WEBP`, `HEIC`, `TIFF`, etc.).
#[cfg(target_os = "macos")]
pub fn recognize_image_bytes(bytes: &[u8]) -> Result<String> {
    use objc2::rc::autoreleasepool;
    use objc2::runtime::AnyObject;
    use objc2::AnyThread;
    use objc2_foundation::{NSArray, NSData, NSDictionary};
    use objc2_vision::{
        VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest, VNRequest,
        VNRequestTextRecognitionLevel,
    };

    if bytes.len() < MIN_OCR_IMAGE_BYTES {
        return Ok(String::new());
    }

    autoreleasepool(|_| {
        let ns_data = NSData::with_bytes(bytes);
        let empty_options: objc2::rc::Retained<NSDictionary<VNImageOption, AnyObject>> =
            NSDictionary::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &ns_data,
            &empty_options,
        );

        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(true);
        request.setAutomaticallyDetectsLanguage(true);

        // Upcast `VNRecognizeTextRequest` -> `&VNRequest` (NSObject subclass) via `Deref`.
        let base_request: &VNRequest = &request;
        let requests = NSArray::from_slice(&[base_request]);

        if let Err(err) = handler.performRequests_error(&requests) {
            return Err(FiloError::Model(format!(
                "Vision OCR request failed: {}",
                err.localizedDescription()
            )));
        }

        let Some(observations) = request.results() else {
            return Ok(String::new());
        };

        let mut lines: Vec<String> = Vec::with_capacity(observations.count());
        for obs in observations.iter() {
            let candidates = obs.topCandidates(1);
            let Some(best) = candidates.firstObject() else {
                continue;
            };
            if best.confidence() < 0.15 {
                continue;
            }
            let text = best.string().to_string();
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
            }
        }

        Ok(lines.join("\n"))
    })
}

/// Windows 10/11 native zero-download WinRT OCR (`Windows.Media.Ocr.OcrEngine`).
#[cfg(target_os = "windows")]
pub fn recognize_image_bytes(bytes: &[u8]) -> Result<String> {
    use windows::Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

    if bytes.len() < MIN_OCR_IMAGE_BYTES {
        return Ok(String::new());
    }

    let run = || -> windows::core::Result<String> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        let ibuf = CryptographicBuffer::CreateFromByteArray(bytes)?;
        writer.WriteBuffer(&ibuf)?;
        writer.StoreAsync()?.join()?;
        writer.FlushAsync()?.join()?;
        stream.Seek(0)?;

        let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let bitmap = decoder
            .GetSoftwareBitmapTransformedAsync(
                BitmapPixelFormat::Bgra8,
                windows::Graphics::Imaging::BitmapAlphaMode::Premultiplied,
                &windows::Graphics::Imaging::BitmapTransform::new()?,
                windows::Graphics::Imaging::ExifOrientationMode::RespectExifOrientation,
                windows::Graphics::Imaging::ColorManagementMode::ColorManageToSRgb,
            )?
            .join()?;

        let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        Ok(result.Text()?.to_string())
    };

    run().map_err(|e| FiloError::Model(format!("Windows WinRT OCR failed: {e}")))
}

/// Linux native zero-extra-download OCR via system `tesseract` when installed (`tesseract-ocr`).
#[cfg(target_os = "linux")]
pub fn recognize_image_bytes(bytes: &[u8]) -> Result<String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    if bytes.len() < MIN_OCR_IMAGE_BYTES {
        return Ok(String::new());
    }

    let mut child = Command::new("tesseract")
        .args(["stdin", "stdout", "--psm", "6"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| FiloError::Model(format!("tesseract OCR unavailable: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(bytes);
    }
    let output = child
        .wait_with_output()
        .map_err(|e| FiloError::Model(format!("tesseract wait failed: {e}")))?;
    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(FiloError::Model(format!("tesseract OCR failed: {err_msg}")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Fallback compile stub on unsupported Unix targets.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn recognize_image_bytes(_bytes: &[u8]) -> Result<String> {
    Err(FiloError::Model(
        "Local OCR is unavailable on this platform".to_string(),
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Renders clean 5x7 block-bitmap uppercase glyphs onto a white RGBA canvas so tests
    /// verify real, unmocked Apple Vision OCR end-to-end without committing binary fixture images.
    pub(crate) fn render_text_rgba(
        lines: &[&str],
        scale: u32,
        padding: u32,
    ) -> (u32, u32, Vec<u8>) {
        fn glyph(ch: char) -> [u8; 7] {
            match ch {
                'A' => [
                    0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
                ],
                'B' => [
                    0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
                ],
                'C' => [
                    0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
                ],
                'D' => [
                    0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
                ],
                'E' => [
                    0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
                ],
                'F' => [
                    0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
                ],
                'G' => [
                    0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
                ],
                'H' => [
                    0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
                ],
                'I' => [
                    0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
                ],
                'L' => [
                    0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
                ],
                'M' => [
                    0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
                ],
                'N' => [
                    0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
                ],
                'O' => [
                    0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
                ],
                'P' => [
                    0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
                ],
                'R' => [
                    0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
                ],
                'S' => [
                    0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
                ],
                'T' => [
                    0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
                ],
                'U' => [
                    0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
                ],
                'V' => [
                    0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
                ],
                '0' => [
                    0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
                ],
                '1' => [
                    0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
                ],
                '2' => [
                    0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
                ],
                '3' => [
                    0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
                ],
                '4' => [
                    0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
                ],
                '5' => [
                    0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
                ],
                '6' => [
                    0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
                ],
                '7' => [
                    0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
                ],
                '8' => [
                    0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
                ],
                '9' => [
                    0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
                ],
                '-' => [
                    0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
                ],
                _ => [0; 7],
            }
        }

        let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as u32;
        let char_adv = 6 * scale;
        let line_adv = 11 * scale;
        let width = padding * 2 + max_chars * char_adv;
        let height = padding * 2 + (lines.len() as u32) * line_adv;
        let mut rgba = vec![255u8; (width * height * 4) as usize];

        for (line_idx, line) in lines.iter().enumerate() {
            let y0 = padding + (line_idx as u32) * line_adv;
            for (ch_idx, ch) in line.chars().enumerate() {
                let x0 = padding + (ch_idx as u32) * char_adv;
                let rows = glyph(ch.to_ascii_uppercase());
                for (ry, bits) in rows.iter().enumerate() {
                    for rx in 0..5u32 {
                        if (bits >> (4 - rx)) & 1 == 1 {
                            for sy in 0..scale {
                                for sx in 0..scale {
                                    let px = x0 + rx * scale + sx;
                                    let py = y0 + (ry as u32) * scale + sy;
                                    let idx = ((py * width + px) * 4) as usize;
                                    rgba[idx] = 20;
                                    rgba[idx + 1] = 20;
                                    rgba[idx + 2] = 20;
                                    rgba[idx + 3] = 255;
                                }
                            }
                        }
                    }
                }
            }
        }

        (width, height, rgba)
    }

    #[test]
    fn recognizes_text_from_synthesized_invoice_image() {
        let (width, height, rgba) =
            render_text_rgba(&["INVOICE 8849", "ACME CORP", "TOTAL 4200"], 8, 48);
        let ocr_res = recognize_rgba_bytes(width, height, &rgba);

        #[cfg(target_os = "macos")]
        {
            let recognized = ocr_res.expect("ocr succeeds");
            let upper = recognized.to_ascii_uppercase();
            assert!(
                upper.contains("INVOICE") && upper.contains("8849"),
                "expected Vision OCR to extract INVOICE 8849, got: {recognized:?}"
            );
            assert!(
                upper.contains("4200"),
                "expected Vision OCR to extract 4200, got: {recognized:?}"
            );
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = ocr_res;
        }
    }
}
