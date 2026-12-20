//! One-time onboarding model downloader and offline readiness verification.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use bzip2::read::BzDecoder;
use tar::Archive;

use crate::{FiloError, Result};

/// Subdirectory names inside `<app_support_dir>/models/`.
pub const BGE_MODEL_DIR: &str = "bge-small-en-v1.5";
pub const PARAKEET_MODEL_DIR: &str = "parakeet-tdt-ctc-110m";
pub const MOONSHINE_MODEL_DIR: &str = "moonshine-small-streaming-en";

const PARAKEET_110M_ARCHIVE_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8.tar.bz2";

/// Progress callback payload emitted during first-launch model download.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownloadProgress {
    pub model_id: String,
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub file_index: usize,
    pub total_files: usize,
}

/// Offline availability state of local ONNX models.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsStatus {
    pub embeddings_ready: bool,
    pub asr_ready: bool,
    pub models_dir: String,
}

struct ModelArtifact {
    model_id: &'static str,
    rel_path: &'static str,
    url: &'static str,
}

const EMBEDDING_ARTIFACTS: &[ModelArtifact] = &[
    ModelArtifact {
        model_id: BGE_MODEL_DIR,
        rel_path: "bge-small-en-v1.5/model_quantized.onnx",
        url:
            "https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/onnx/model_quantized.onnx",
    },
    ModelArtifact {
        model_id: BGE_MODEL_DIR,
        rel_path: "bge-small-en-v1.5/tokenizer.json",
        url: "https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/tokenizer.json",
    },
];

/// Check whether compact Parakeet 110M INT8 CTC ONNX weights are cached locally (~126 MB).
pub fn parakeet_ready(models_dir: &Path) -> bool {
    let dir = models_dir.join(PARAKEET_MODEL_DIR);
    dir.join("model.int8.onnx").exists() && dir.join("tokens.txt").exists()
}

/// Check whether legacy Moonshine weights are cached locally.
pub fn moonshine_ready(models_dir: &Path) -> bool {
    models_dir
        .join("moonshine-small-streaming-en/encoder_model_quantized.onnx")
        .exists()
        && models_dir
            .join("moonshine-small-streaming-en/decoder_model_merged_quantized.onnx")
            .exists()
        && models_dir
            .join("moonshine-small-streaming-en/tokenizer.json")
            .exists()
}

/// Check whether local ONNX models exist on disk (no network access).
pub fn models_status(models_dir: &Path) -> ModelsStatus {
    let embeddings_ready = models_dir
        .join("bge-small-en-v1.5/model_quantized.onnx")
        .exists()
        && models_dir.join("bge-small-en-v1.5/tokenizer.json").exists();
    let asr_ready = parakeet_ready(models_dir);

    ModelsStatus {
        embeddings_ready,
        asr_ready,
        models_dir: models_dir.to_string_lossy().to_string(),
    }
}

struct DownloadMeta<'a> {
    model_id: &'a str,
    label: &'a str,
    file_index: usize,
    total_files: usize,
}

fn stream_download_to_file<F>(
    client: &reqwest::blocking::Client,
    url: &str,
    dest: &Path,
    meta: DownloadMeta<'_>,
    on_progress: &mut F,
) -> Result<()>
where
    F: FnMut(ModelDownloadProgress),
{
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_dest = PathBuf::from(format!("{}.part", dest.display()));

    let mut resp = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| FiloError::Model(format!("download failed ({url}): {e}")))?;

    let total_bytes = resp.content_length();
    let mut out = File::create(&tmp_dest)?;
    let mut downloaded_bytes = 0u64;
    let mut buf = [0u8; 64 * 1024];
    let mut last_reported = 0u64;

    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| FiloError::Model(format!("stream read error: {e}")))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        downloaded_bytes += n as u64;

        if downloaded_bytes - last_reported >= 256 * 1024 || Some(downloaded_bytes) == total_bytes {
            last_reported = downloaded_bytes;
            on_progress(ModelDownloadProgress {
                model_id: meta.model_id.to_string(),
                filename: meta.label.to_string(),
                downloaded_bytes,
                total_bytes,
                file_index: meta.file_index,
                total_files: meta.total_files,
            });
        }
    }
    out.flush()?;
    drop(out);
    fs::rename(&tmp_dest, dest)?;
    Ok(())
}

/// Download any missing compact ONNX model artifacts once during onboarding (~125 MB total).
pub fn download_missing_models<F>(models_dir: &Path, mut on_progress: F) -> Result<ModelsStatus>
where
    F: FnMut(ModelDownloadProgress),
{
    fs::create_dir_all(models_dir)?;

    let pending_emb: Vec<&ModelArtifact> = EMBEDDING_ARTIFACTS
        .iter()
        .filter(|art| !models_dir.join(art.rel_path).exists())
        .collect();
    let need_asr = !parakeet_ready(models_dir);

    if pending_emb.is_empty() && !need_asr {
        return Ok(models_status(models_dir));
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| FiloError::Model(format!("http client init failed: {e}")))?;

    let total_files = pending_emb.len() + usize::from(need_asr);
    let mut file_index = 0usize;

    for artifact in pending_emb {
        file_index += 1;
        let dest = models_dir.join(artifact.rel_path);
        stream_download_to_file(
            &client,
            artifact.url,
            &dest,
            DownloadMeta {
                model_id: artifact.model_id,
                label: artifact.rel_path,
                file_index,
                total_files,
            },
            &mut on_progress,
        )?;
    }

    if need_asr {
        file_index += 1;
        let archive_path = models_dir.join("parakeet-110m.tar.bz2");
        stream_download_to_file(
            &client,
            PARAKEET_110M_ARCHIVE_URL,
            &archive_path,
            DownloadMeta {
                model_id: PARAKEET_MODEL_DIR,
                label: "parakeet-tdt-ctc-110m-int8.tar.bz2",
                file_index,
                total_files,
            },
            &mut on_progress,
        )?;

        let target_dir = models_dir.join(PARAKEET_MODEL_DIR);
        fs::create_dir_all(&target_dir)?;
        let tar_file = File::open(&archive_path)?;
        let mut archive = Archive::new(BzDecoder::new(tar_file));
        for entry in archive
            .entries()
            .map_err(|e| FiloError::Model(format!("archive read failed: {e}")))?
        {
            let mut entry =
                entry.map_err(|e| FiloError::Model(format!("archive entry failed: {e}")))?;
            let path = entry
                .path()
                .map_err(|e| FiloError::Model(format!("archive path failed: {e}")))?;
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name == "model.int8.onnx" || name == "tokens.txt" {
                let out_path = target_dir.join(name);
                let tmp_out = target_dir.join(format!("{name}.part"));
                let mut f = File::create(&tmp_out)?;
                std::io::copy(&mut entry, &mut f)?;
                f.flush()?;
                drop(f);
                fs::rename(&tmp_out, &out_path)?;
            }
        }
        let _ = fs::remove_file(&archive_path);
    }

    Ok(models_status(models_dir))
}
