//! `filo-core` — standalone, zero-UI Rust engine for Fi/o.
//!
//! All file indexing, SQLite storage, hybrid search, local voice ASR,
//! and MCP protocol handling live here with zero Tauri or UI dependencies.

pub mod db;
pub mod embeddings;
pub mod entitlements;
pub mod guardrails;
pub mod indexer;
pub mod mcp;
pub mod models;
pub mod ocr;
pub mod parsers;
pub mod platform;
pub mod search;
pub mod transforms;
pub mod voice;
pub mod worker;

use std::sync::OnceLock;

use ort::environment::Environment;
use thiserror::Error;

/// Shared ONNX Runtime environment across `EmbeddingEngine` and `MoonshineAsrEngine`.
pub(crate) fn shared_ort_env() -> Result<&'static Environment> {
    static ORT_ENV: OnceLock<Environment> = OnceLock::new();
    if let Some(env) = ORT_ENV.get() {
        return Ok(env);
    }
    let env = ort::init()
        .with_name("filo")
        .build()
        .map_err(|e| FiloError::Model(format!("ort env init failed: {e}")))?;
    let _ = ORT_ENV.set(env);
    Ok(ORT_ENV.get().expect("ort env initialized"))
}

/// Canonical bundle identifier used across OS integrations.
pub const BUNDLE_ID: &str = "com.filo.app";
/// Default SQLite database filename.
pub const DB_FILENAME: &str = "filo.db";
/// Temporary materialization directory for v2 cloud drag-out and local staging.
pub const TEMP_CACHE_DIR: &str = "/tmp/filo-cache";

/// Resolve the OS-appropriate temporary staging root (`/tmp/filo-cache` on Unix,
/// `%TEMP%\filo-cache` on Windows).
pub fn default_cache_dir() -> std::path::PathBuf {
    #[cfg(unix)]
    {
        std::path::PathBuf::from(TEMP_CACHE_DIR)
    }
    #[cfg(not(unix))]
    {
        std::env::temp_dir().join("filo-cache")
    }
}

/// Core error type for `filo-core`.
#[derive(Debug, Error)]
pub enum FiloError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("model runtime error: {0}")]
    Model(String),
    #[error("audio error: {0}")]
    Audio(String),
    #[error("not implemented yet: {0}")]
    NotImplemented(&'static str),
}

pub type Result<T> = std::result::Result<T, FiloError>;
