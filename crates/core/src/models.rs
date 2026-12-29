//! One-time onboarding model downloader and offline readiness verification.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use bzip2::read::BzDecoder;
use ring::digest::{Context, SHA256};
use tar::Archive;

use crate::{FiloError, Result};

/// Subdirectory names inside `<app_support_dir>/models/`.
pub const BGE_MODEL_DIR: &str = "bge-small-en-v1.5";
pub const PARAKEET_MODEL_DIR: &str = "parakeet-tdt-ctc-110m";
pub const U2NETP_MODEL_DIR: &str = "u2netp";

const PARAKEET_110M_ARCHIVE_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8.tar.bz2";
const U2NETP_ONNX_URL: &str = "https://huggingface.co/nfa04/u2netp-onnx/resolve/main/u2netp.onnx";

const BGE_MODEL_BYTES: u64 = 34_014_426;
const BGE_MODEL_SHA256: &str = "6c9c6101a956d62dfb5e7190c538226c0c5bb9cb27b651234b6df063ee7dbfe4";
const BGE_TOKENIZER_BYTES: u64 = 711_396;
const BGE_TOKENIZER_SHA256: &str =
    "d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66";

const PARAKEET_MODEL_BYTES: u64 = 131_652_171;
const PARAKEET_MODEL_SHA256: &str =
    "9177a9146cf32ee0cc8152276ef95116f312018d316be37ccf57f7efea81fc1a";
const PARAKEET_TOKENS_BYTES: u64 = 9_953;
const PARAKEET_TOKENS_SHA256: &str =
    "450e56bd2f036fe5b6aa821865838cc5aa9d8b0106134ce9a9ba0664abe6cd10";

const U2NETP_MODEL_BYTES: u64 = 4_574_861;
const U2NETP_MODEL_SHA256: &str =
    "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8";

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn verify_file_size(path: &Path, expected_bytes: u64) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.len() == expected_bytes)
        .unwrap_or(false)
}

fn verified_stamp_path(path: &Path) -> PathBuf {
    PathBuf::from(format!("{}.verified", path.display()))
}

fn write_verified_stamp(path: &Path, expected_sha256: &str, expected_bytes: u64) {
    let stamp = format!("{expected_bytes}:{expected_sha256}");
    let _ = fs::write(verified_stamp_path(path), stamp);
}

fn is_artifact_verified_on_disk(path: &Path, expected_sha256: &str, expected_bytes: u64) -> bool {
    if !verify_file_size(path, expected_bytes) {
        return false;
    }
    let stamp_path = verified_stamp_path(path);
    let expected_stamp = format!("{expected_bytes}:{expected_sha256}");
    if let Ok(saved) = fs::read_to_string(&stamp_path) {
        if saved.trim() == expected_stamp {
            return true;
        }
    }
    if verify_file_sha256(path, expected_sha256, expected_bytes).is_ok() {
        write_verified_stamp(path, expected_sha256, expected_bytes);
        return true;
    }
    false
}

fn verify_file_sha256(path: &Path, expected_sha256: &str, expected_bytes: u64) -> Result<()> {
    if !verify_file_size(path, expected_bytes) {
        let actual_len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        return Err(FiloError::Model(format!(
            "checksum size mismatch on {}: expected {} bytes, got {} bytes",
            path.display(),
            expected_bytes,
            actual_len
        )));
    }
    let mut file = File::open(path)?;
    let mut ctx = Context::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    let digest = hex_lower(ctx.finish().as_ref());
    if digest != expected_sha256 {
        return Err(FiloError::Model(format!(
            "SHA-256 verification failed on {}: expected {expected_sha256}, got {digest}",
            path.display()
        )));
    }
    Ok(())
}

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
    #[serde(default)]
    pub matting_ready: bool,
    pub models_dir: String,
}

struct ModelArtifact {
    model_id: &'static str,
    rel_path: &'static str,
    url: &'static str,
    expected_bytes: u64,
    expected_sha256: &'static str,
}

const EMBEDDING_ARTIFACTS: &[ModelArtifact] = &[
    ModelArtifact {
        model_id: BGE_MODEL_DIR,
        rel_path: "bge-small-en-v1.5/model_quantized.onnx",
        url:
            "https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/onnx/model_quantized.onnx",
        expected_bytes: BGE_MODEL_BYTES,
        expected_sha256: BGE_MODEL_SHA256,
    },
    ModelArtifact {
        model_id: BGE_MODEL_DIR,
        rel_path: "bge-small-en-v1.5/tokenizer.json",
        url: "https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/tokenizer.json",
        expected_bytes: BGE_TOKENIZER_BYTES,
        expected_sha256: BGE_TOKENIZER_SHA256,
    },
];

const MATTING_ARTIFACT: ModelArtifact = ModelArtifact {
    model_id: U2NETP_MODEL_DIR,
    rel_path: "u2netp/u2netp.onnx",
    url: U2NETP_ONNX_URL,
    expected_bytes: U2NETP_MODEL_BYTES,
    expected_sha256: U2NETP_MODEL_SHA256,
};

/// Check whether compact Parakeet 110M INT8 CTC ONNX weights and tokens exist cleanly on disk (~132 MB).
pub fn parakeet_ready(models_dir: &Path) -> bool {
    let dir = models_dir.join(PARAKEET_MODEL_DIR);
    is_artifact_verified_on_disk(
        &dir.join("model.int8.onnx"),
        PARAKEET_MODEL_SHA256,
        PARAKEET_MODEL_BYTES,
    ) && is_artifact_verified_on_disk(
        &dir.join("tokens.txt"),
        PARAKEET_TOKENS_SHA256,
        PARAKEET_TOKENS_BYTES,
    )
}

/// Check whether U2NetP background-removal ONNX weights (~4.6 MB) exist cleanly on disk.
pub fn matting_ready(models_dir: &Path) -> bool {
    is_artifact_verified_on_disk(
        &models_dir.join(MATTING_ARTIFACT.rel_path),
        MATTING_ARTIFACT.expected_sha256,
        MATTING_ARTIFACT.expected_bytes,
    )
}

/// Check whether local ONNX models exist with valid byte lengths and verified SHA-256 stamps (no network access).
pub fn models_status(models_dir: &Path) -> ModelsStatus {
    let embeddings_ready = EMBEDDING_ARTIFACTS.iter().all(|art| {
        is_artifact_verified_on_disk(
            &models_dir.join(art.rel_path),
            art.expected_sha256,
            art.expected_bytes,
        )
    });
    let asr_ready = parakeet_ready(models_dir);
    let matting_ready = matting_ready(models_dir);

    ModelsStatus {
        embeddings_ready,
        asr_ready,
        matting_ready,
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
    let existing_len = fs::metadata(&tmp_dest).map(|m| m.len()).unwrap_or(0);

    let mut req = client.get(url);
    if existing_len > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={existing_len}-"));
    }
    let mut resp = req
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| FiloError::Model(format!("download failed ({url}): {e}")))?;

    let is_resumed = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT && existing_len > 0;
    let total_bytes = resp
        .content_length()
        .map(|len| if is_resumed { len + existing_len } else { len });
    let mut out = if is_resumed {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&tmp_dest)?
    } else {
        File::create(&tmp_dest)?
    };
    let mut downloaded_bytes = if is_resumed { existing_len } else { 0u64 };
    let mut buf = [0u8; 64 * 1024];
    let mut last_reported = downloaded_bytes;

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

/// Download any missing or checksum-invalid ONNX artifacts cleanly (~171 MB total).
pub fn download_missing_models<F>(models_dir: &Path, mut on_progress: F) -> Result<ModelsStatus>
where
    F: FnMut(ModelDownloadProgress),
{
    fs::create_dir_all(models_dir)?;

    let pending_emb: Vec<&ModelArtifact> = EMBEDDING_ARTIFACTS
        .iter()
        .filter(|art| {
            let p = models_dir.join(art.rel_path);
            verify_file_sha256(&p, art.expected_sha256, art.expected_bytes).is_err()
        })
        .collect();
    let need_asr = verify_file_sha256(
        &models_dir.join(PARAKEET_MODEL_DIR).join("model.int8.onnx"),
        PARAKEET_MODEL_SHA256,
        PARAKEET_MODEL_BYTES,
    )
    .is_err()
        || verify_file_sha256(
            &models_dir.join(PARAKEET_MODEL_DIR).join("tokens.txt"),
            PARAKEET_TOKENS_SHA256,
            PARAKEET_TOKENS_BYTES,
        )
        .is_err();
    let need_matting = verify_file_sha256(
        &models_dir.join(MATTING_ARTIFACT.rel_path),
        MATTING_ARTIFACT.expected_sha256,
        MATTING_ARTIFACT.expected_bytes,
    )
    .is_err();

    if pending_emb.is_empty() && !need_asr && !need_matting {
        return Ok(models_status(models_dir));
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| FiloError::Model(format!("http client init failed: {e}")))?;

    let total_files = pending_emb.len() + usize::from(need_asr) + usize::from(need_matting);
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
        if let Err(err) =
            verify_file_sha256(&dest, artifact.expected_sha256, artifact.expected_bytes)
        {
            let _ = fs::remove_file(&dest);
            let _ = fs::remove_file(verified_stamp_path(&dest));
            return Err(err);
        }
        write_verified_stamp(&dest, artifact.expected_sha256, artifact.expected_bytes);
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
        for (file, sha, bytes) in [
            (
                "model.int8.onnx",
                PARAKEET_MODEL_SHA256,
                PARAKEET_MODEL_BYTES,
            ),
            ("tokens.txt", PARAKEET_TOKENS_SHA256, PARAKEET_TOKENS_BYTES),
        ] {
            let p = target_dir.join(file);
            if let Err(err) = verify_file_sha256(&p, sha, bytes) {
                let _ = fs::remove_file(&p);
                let _ = fs::remove_file(verified_stamp_path(&p));
                return Err(err);
            }
            write_verified_stamp(&p, sha, bytes);
        }
    }

    if need_matting {
        file_index += 1;
        let dest = models_dir.join(MATTING_ARTIFACT.rel_path);
        stream_download_to_file(
            &client,
            MATTING_ARTIFACT.url,
            &dest,
            DownloadMeta {
                model_id: MATTING_ARTIFACT.model_id,
                label: MATTING_ARTIFACT.rel_path,
                file_index,
                total_files,
            },
            &mut on_progress,
        )?;
        if let Err(err) = verify_file_sha256(
            &dest,
            MATTING_ARTIFACT.expected_sha256,
            MATTING_ARTIFACT.expected_bytes,
        ) {
            let _ = fs::remove_file(&dest);
            let _ = fs::remove_file(verified_stamp_path(&dest));
            return Err(err);
        }
        write_verified_stamp(
            &dest,
            MATTING_ARTIFACT.expected_sha256,
            MATTING_ARTIFACT.expected_bytes,
        );
    }

    Ok(models_status(models_dir))
}

/// On-demand verified downloader specifically for the compact ~4.6 MB subject matting model.
pub fn ensure_matting_model_ready(models_dir: &Path) -> Result<PathBuf> {
    let dest = models_dir.join(MATTING_ARTIFACT.rel_path);
    if verify_file_sha256(
        &dest,
        MATTING_ARTIFACT.expected_sha256,
        MATTING_ARTIFACT.expected_bytes,
    )
    .is_ok()
    {
        return Ok(dest);
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| FiloError::Model(format!("http client init failed: {e}")))?;
    let mut sink = |_p: ModelDownloadProgress| {};
    stream_download_to_file(
        &client,
        MATTING_ARTIFACT.url,
        &dest,
        DownloadMeta {
            model_id: MATTING_ARTIFACT.model_id,
            label: MATTING_ARTIFACT.rel_path,
            file_index: 1,
            total_files: 1,
        },
        &mut sink,
    )?;
    if let Err(err) = verify_file_sha256(
        &dest,
        MATTING_ARTIFACT.expected_sha256,
        MATTING_ARTIFACT.expected_bytes,
    ) {
        let _ = fs::remove_file(&dest);
        let _ = fs::remove_file(verified_stamp_path(&dest));
        return Err(err);
    }
    write_verified_stamp(
        &dest,
        MATTING_ARTIFACT.expected_sha256,
        MATTING_ARTIFACT.expected_bytes,
    );
    Ok(dest)
}
