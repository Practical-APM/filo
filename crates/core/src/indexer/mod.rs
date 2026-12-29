//! Background file watcher (`notify` / `FSEvents`), Two-Pass Stage 1 indexing,
//! and throttled Stage 2 background embeddings.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, UNIX_EPOCH};

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use walkdir::{DirEntry, WalkDir};

use crate::db::{Database, FileMetadata};
use crate::embeddings::EmbeddingEngine;
use crate::parsers::{classify_extension, parse_file_with_options, SupportedFormat};
use crate::search::SourceType;

/// Skip content extraction above 50 MB while still indexing filenames/metadata.
pub const MAX_CONTENT_BYTES: u64 = 50 * 1024 * 1024;

/// Cap spreadsheet cell indexing at 50,000 rows per file while keeping metadata searchable.
pub const MAX_SPREADSHEET_ROWS: usize = 50_000;

/// Directory names excluded from recursive indexing.
pub const IGNORED_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "build",
    "dist",
    "out",
    "coverage",
    "vendor",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".DS_Store",
    "__pycache__",
    "venv",
    ".venv",
    "DerivedData",
    "Pods",
];

/// Bundle/library package extensions treated as opaque containers rather than user folders.
pub const IGNORED_PACKAGE_SUFFIXES: &[&str] = &[
    ".app",
    ".framework",
    ".bundle",
    ".plugin",
    ".kext",
    ".photoslibrary",
    ".musiclibrary",
    ".tvlibrary",
    ".xcodeproj",
    ".xcworkspace",
    ".playground",
];

/// Non-blocking snapshot of background indexer progress (`IndexStatus` contract).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub total_files: u64,
    pub indexed_files: u64,
    pub is_indexing: bool,
    pub last_updated: i64,
}

/// Callback invoked when indexer status transitions meaningfully.
pub type StatusCallback = Arc<dyn Fn(IndexStatus) + Send + Sync>;

/// Lightweight notification emitted when a newly created/updated file lands inside watched folders.
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileLandedEvent {
    pub filename: String,
    pub uri: String,
    pub extension: String,
}

/// Callback invoked when live filesystem events land new files (`Desktop` / `Downloads`).
pub type LandedCallback = Arc<dyn Fn(Vec<FileLandedEvent>) + Send + Sync>;

/// Compute deterministic BLAKE3 hex digest for incremental re-indexing checks.
pub fn content_hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Compute streaming BLAKE3 digest for a file without loading large binaries into RAM.
pub fn file_content_hash(path: &Path, size_bytes: u64) -> Option<String> {
    if size_bytes > MAX_CONTENT_BYTES {
        return Some(format!("size:{size_bytes}"));
    }
    let mut file = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().to_hex().to_string())
}

/// Build caches, OS junk, web fonts/bundles, lockfiles, and incomplete downloads excluded from indexing.
pub const IGNORED_FILE_SUFFIXES: &[&str] = &[
    ".tsbuildinfo",
    ".pyc",
    ".pyo",
    ".tmp",
    ".part",
    ".crdownload",
    ".download",
    ".woff",
    ".woff2",
    ".ttf",
    ".otf",
    ".eot",
    ".dmg",
    ".pkg",
    ".iso",
    ".min.js",
    ".min.css",
    ".map",
    "cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    ".o",
    ".a",
];

/// Returns `true` if a path component should be ignored during indexing.
pub fn is_ignored_component(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    name.starts_with('.')
        || lower == "thumbs.db"
        || lower == "desktop.ini"
        || IGNORED_DIRS.contains(&name)
        || IGNORED_PACKAGE_SUFFIXES
            .iter()
            .any(|suffix| lower.ends_with(suffix))
        || IGNORED_FILE_SUFFIXES
            .iter()
            .any(|suffix| lower.ends_with(suffix))
}

/// Returns `true` for OS internals and TCC media containers (`~/Library`, `~/Applications`,
/// `~/Music`, `~/Movies`, `~/Pictures`) so scanning Home never triggers unwanted Apple Music
/// or Photos Library privacy prompts.
pub fn is_ignored_path(path: &Path, home_dir: Option<&Path>) -> bool {
    if let Some(home) = home_dir {
        for protected in ["Library", "Applications", "Music", "Movies", "Pictures"] {
            let root = home.join(protected);
            if path == root || path.starts_with(&root) {
                return true;
            }
        }
    }
    false
}

fn should_descend(entry: &DirEntry, home_dir: Option<&Path>) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if is_ignored_path(entry.path(), home_dir) {
        return false;
    }
    entry
        .file_name()
        .to_str()
        .is_some_and(|name| !is_ignored_component(name))
}

/// Entire Home directory (`~/`) for whole-Mac indexing when Full Disk Access is enabled.
pub fn home_watch_root() -> Option<PathBuf> {
    dirs::home_dir().filter(|p| p.exists() && p.is_dir())
}

/// Fallback local roots (`Desktop`, `Documents`, `Downloads`) when Full Disk Access is off.
pub fn default_watch_roots() -> Vec<PathBuf> {
    [
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::download_dir(),
    ]
    .into_iter()
    .flatten()
    .filter(|p| p.exists())
    .collect()
}

/// Resolve watch roots cleanly: entire Home (`~/`) when `full_home` is enabled, otherwise
/// optional standard folders (`Desktop`/`Documents`/`Downloads`) merged with user-selected folders.
pub fn resolve_watch_roots_scoped(
    full_home: bool,
    include_standard_folders: bool,
    custom: &[String],
) -> Vec<PathBuf> {
    let mut roots = if full_home {
        home_watch_root()
            .map(|h| vec![h])
            .unwrap_or_else(default_watch_roots)
    } else if include_standard_folders {
        default_watch_roots()
    } else {
        Vec::new()
    };

    for raw in custom {
        let path = PathBuf::from(raw);
        if path.exists()
            && path.is_dir()
            && !roots.iter().any(|r| path == *r || path.starts_with(r))
        {
            roots.push(path);
        }
    }
    roots
}

/// Resolve watch roots cleanly: entire Home (`~/`) when `full_home` is enabled, otherwise
/// fallback folders, merged with custom directories while avoiding duplicate nested roots.
pub fn resolve_watch_roots(full_home: bool, custom: &[String]) -> Vec<PathBuf> {
    resolve_watch_roots_scoped(full_home, true, custom)
}

/// Merge default roots with user-selected custom directories, deduplicated cleanly.
pub fn merge_watch_roots(custom: &[String]) -> Vec<PathBuf> {
    resolve_watch_roots(false, custom)
}

/// Commands delivered to the low-priority background indexer worker.
pub enum IndexCommand {
    FullScan,
    UpdateRoots(Vec<PathBuf>),
    ProcessPaths(Vec<PathBuf>),
    Shutdown,
}

/// Configuration toggles for modular local indexing & background embedding.
#[derive(Debug, Clone, Copy)]
pub struct IndexerOptions {
    pub initial_scan: bool,
    pub deep_parse: bool,
    pub semantic_enabled: bool,
    pub ocr_enabled: bool,
}

impl Default for IndexerOptions {
    fn default() -> Self {
        Self {
            initial_scan: true,
            deep_parse: true,
            semantic_enabled: true,
            ocr_enabled: true,
        }
    }
}

/// Background Two-Pass Stage 1 + Stage 2 indexer and `notify` watcher handle.
pub struct IndexerHandle {
    tx: mpsc::Sender<IndexCommand>,
    embed_wake_tx: mpsc::Sender<()>,
    status: Arc<Mutex<IndexStatus>>,
    stop_flag: Arc<AtomicBool>,
    deep_parse: Arc<AtomicBool>,
    semantic_enabled: Arc<AtomicBool>,
    ocr_enabled: Arc<AtomicBool>,
    _worker: Option<JoinHandle<()>>,
    _embed_worker: Option<JoinHandle<()>>,
}

impl IndexerHandle {
    /// Start Two-Pass Stage 1 async FTS5 indexer + `FSEvents` watcher + Stage 2 embedding worker.
    pub fn start(
        db_path: PathBuf,
        roots: Vec<PathBuf>,
        pdfium_dir: Option<PathBuf>,
        embedder: Option<Arc<EmbeddingEngine>>,
        on_status: Option<StatusCallback>,
    ) -> crate::Result<Self> {
        Self::start_with_options(
            db_path,
            roots,
            pdfium_dir,
            embedder,
            on_status,
            IndexerOptions::default(),
        )
    }

    /// Start background indexing with explicit control over deferred initial scan and feature toggles.
    pub fn start_with_options(
        db_path: PathBuf,
        roots: Vec<PathBuf>,
        pdfium_dir: Option<PathBuf>,
        embedder: Option<Arc<EmbeddingEngine>>,
        on_status: Option<StatusCallback>,
        options: IndexerOptions,
    ) -> crate::Result<Self> {
        Self::start_with_events(
            db_path, roots, pdfium_dir, embedder, on_status, None, options,
        )
    }

    /// Start background indexing plus live newly-landed file callback for ambient pills.
    pub fn start_with_events(
        db_path: PathBuf,
        roots: Vec<PathBuf>,
        pdfium_dir: Option<PathBuf>,
        embedder: Option<Arc<EmbeddingEngine>>,
        on_status: Option<StatusCallback>,
        on_landed: Option<LandedCallback>,
        options: IndexerOptions,
    ) -> crate::Result<Self> {
        let status = Arc::new(Mutex::new(IndexStatus::default()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let deep_parse = Arc::new(AtomicBool::new(options.deep_parse));
        let semantic_enabled = Arc::new(AtomicBool::new(options.semantic_enabled));
        let ocr_enabled = Arc::new(AtomicBool::new(options.ocr_enabled));
        let (tx, rx) = mpsc::channel::<IndexCommand>();
        let (embed_wake_tx, embed_wake_rx) = mpsc::channel::<()>();

        let mut db = Database::open(&db_path)?;
        if let Ok((count, latest)) = db.stats() {
            if let Ok(mut guard) = status.lock() {
                guard.total_files = count;
                guard.indexed_files = count;
                guard.last_updated = latest;
            }
        }
        if options.initial_scan {
            if let Ok(mut guard) = status.lock() {
                guard.is_indexing = true;
            }
        }

        let watch_tx = tx.clone();
        let mut watcher = RecommendedWatcher::new(
            move |res: std::result::Result<Event, notify::Error>| {
                if let Ok(ev) = res {
                    if !ev.paths.is_empty() {
                        let _ = watch_tx.send(IndexCommand::ProcessPaths(ev.paths));
                    }
                }
            },
            Config::default(),
        )
        .ok();

        let worker_status = Arc::clone(&status);
        let worker_stop = Arc::clone(&stop_flag);
        let worker_deep = Arc::clone(&deep_parse);
        let worker_ocr = Arc::clone(&ocr_enabled);
        let worker_embed_tx = embed_wake_tx.clone();
        let initial_roots = if options.initial_scan {
            roots.clone()
        } else {
            Vec::new()
        };

        // Queue initial FullScan before spawning or attaching FS watches so filesystem events
        // can never arrive ahead of or preempt the initial walk.
        if options.initial_scan {
            let _ = tx.send(IndexCommand::FullScan);
            if let Some(ref mut w) = watcher {
                for root in &roots {
                    if root.exists() {
                        let _ = w.watch(root, RecursiveMode::Recursive);
                    }
                }
            }
        }

        let worker = thread::Builder::new()
            .name("filo-indexer".to_string())
            .spawn(move || {
                run_worker_loop(
                    &mut db,
                    initial_roots,
                    watcher,
                    pdfium_dir.as_deref(),
                    rx,
                    &worker_status,
                    &worker_stop,
                    &worker_deep,
                    &worker_ocr,
                    on_status.as_deref(),
                    on_landed.as_deref(),
                    &worker_embed_tx,
                );
            })?;

        let embed_stop = Arc::clone(&stop_flag);
        let embed_enabled = Arc::clone(&semantic_enabled);
        let embed_worker = embedder.map(|engine| {
            thread::Builder::new()
                .name("filo-embedder".to_string())
                .spawn(move || {
                    run_stage2_embedding_loop(
                        &db_path,
                        &engine,
                        embed_wake_rx,
                        &embed_stop,
                        &embed_enabled,
                    );
                })
                .ok()
        });

        Ok(Self {
            tx,
            embed_wake_tx,
            status,
            stop_flag,
            deep_parse,
            semantic_enabled,
            ocr_enabled,
            _worker: Some(worker),
            _embed_worker: embed_worker.flatten(),
        })
    }

    pub fn set_deep_parse(&self, enabled: bool) {
        self.deep_parse.store(enabled, Ordering::Relaxed);
    }

    pub fn set_ocr_enabled(&self, enabled: bool) {
        let prev = self.ocr_enabled.swap(enabled, Ordering::Relaxed);
        if enabled && !prev {
            let _ = self.tx.send(IndexCommand::FullScan);
        }
    }

    pub fn set_semantic_enabled(&self, enabled: bool) {
        self.semantic_enabled.store(enabled, Ordering::Relaxed);
        if enabled {
            let _ = self.embed_wake_tx.send(());
        }
    }

    /// Update watched folders at runtime and re-scan cleanly.
    pub fn update_roots(&self, roots: Vec<PathBuf>) {
        let _ = self.tx.send(IndexCommand::UpdateRoots(roots));
    }

    /// Trigger an incremental full rescan of watched roots.
    pub fn trigger_rescan(&self) {
        let _ = self.tx.send(IndexCommand::FullScan);
    }

    /// Notify Stage 2 worker to process newly downloaded embedding models.
    pub fn wake_embedder(&self) {
        let _ = self.embed_wake_tx.send(());
    }

    /// Non-blocking snapshot of current indexing progress.
    pub fn status(&self) -> IndexStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for IndexerHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        let _ = self.tx.send(IndexCommand::Shutdown);
        let _ = self.embed_wake_tx.send(());
        if let Some(handle) = self._worker.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self._embed_worker.take() {
            let _ = handle.join();
        }
    }
}

fn collect_metadata(
    path: &Path,
    roots: &[PathBuf],
    home_dir: Option<&Path>,
) -> Option<(PathBuf, FileMetadata)> {
    if !path.is_file() {
        return None;
    }
    if is_ignored_path(path, home_dir) {
        return None;
    }
    let filename = path.file_name().and_then(|n| n.to_str())?;
    if is_ignored_component(filename) {
        return None;
    }

    let rel_path = roots
        .iter()
        .find_map(|root| path.strip_prefix(root).ok())
        .unwrap_or(path);
    if rel_path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .any(is_ignored_component)
    {
        return None;
    }

    let metadata = std::fs::metadata(path).ok()?;
    let size_bytes = metadata.len();
    let is_cloud_stub = is_cloud_only_stub(&metadata);
    let modified_at = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);

    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    Some((
        path.to_path_buf(),
        FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: path.to_string_lossy().to_string(),
            filename: filename.to_string(),
            extension,
            size_bytes,
            modified_at,
            content_hash: if is_cloud_stub {
                Some("cloud-stub".to_string())
            } else {
                None
            },
            local_cache_path: None,
        },
    ))
}

/// Detect evicted macOS FileProvider / iCloud (`SF_DATALESS`) or Windows OneDrive/Dropbox
/// online-only stubs strictly via filesystem metadata (`stat`) so indexing never triggers
/// background cloud downloads or violates local-only zero-egress guarantees.
fn is_cloud_only_stub(metadata: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        const SF_DATALESS: u32 = 0x4000_0000;
        let flags = metadata.st_flags();
        if (flags & SF_DATALESS) != 0 || (metadata.len() > 0 && metadata.st_blocks() == 0) {
            return true;
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
        const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
        const FILE_ATTRIBUTE_UNPINNED: u32 = 0x0010_0000;
        const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
        let attrs = metadata.file_attributes();
        if (attrs
            & (FILE_ATTRIBUTE_OFFLINE
                | FILE_ATTRIBUTE_RECALL_ON_OPEN
                | FILE_ATTRIBUTE_UNPINNED
                | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS))
            != 0
        {
            return true;
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = metadata;
    }
    false
}

fn index_file_content(
    db: &mut Database,
    path: &Path,
    mut meta: FileMetadata,
    pdfium_dir: Option<&Path>,
    deep_parse: bool,
    ocr_enabled: bool,
) -> (bool, bool) {
    let is_cloud_stub = meta.content_hash.as_deref() == Some("cloud-stub");
    let fmt = classify_extension(path);
    let deep_parse_this =
        deep_parse && !is_cloud_stub && !matches!(fmt, SupportedFormat::MetadataOnly);
    let ocr_pending_for_format = deep_parse_this
        && ocr_enabled
        && matches!(fmt, SupportedFormat::Image | SupportedFormat::Pdf);

    if !db
        .needs_reindex_with_mode(
            &meta.uri,
            meta.modified_at,
            meta.size_bytes,
            deep_parse_this,
            ocr_pending_for_format,
        )
        .unwrap_or(true)
    {
        return (false, false);
    }

    if is_cloud_stub {
        meta.content_hash = Some(format!(
            "cloud-stub:{}:{}",
            meta.size_bytes, meta.modified_at
        ));
        let stored = db
            .upsert_indexed_file_with_ocr(&meta, &crate::parsers::ParsedDocument::default(), false)
            .is_ok();
        return (stored, false);
    }

    if matches!(fmt, SupportedFormat::MetadataOnly) || !deep_parse {
        meta.content_hash = Some(format!("meta:{}:{}", meta.size_bytes, meta.modified_at));
        let stored = db
            .upsert_indexed_file_with_ocr(&meta, &crate::parsers::ParsedDocument::default(), false)
            .is_ok();
        return (stored, false);
    }

    meta.content_hash = file_content_hash(path, meta.size_bytes);
    let parsed =
        parse_file_with_options(path, meta.size_bytes, pdfium_dir, ocr_enabled).unwrap_or_default();
    let had_ocr_or_pdfium_err = parsed
        .warnings
        .iter()
        .any(|w| w.starts_with("ocr_error:") || w.contains("libpdfium unavailable"));
    let mark_ocr_done = ocr_pending_for_format && !had_ocr_or_pdfium_err;
    let stored = db
        .upsert_indexed_file_with_ocr(&meta, &parsed, mark_ocr_done)
        .is_ok();
    (stored, ocr_pending_for_format)
}

fn emit_status(
    status: &Arc<Mutex<IndexStatus>>,
    on_status: Option<&(dyn Fn(IndexStatus) + Send + Sync)>,
) {
    if let Some(cb) = on_status {
        if let Ok(guard) = status.lock() {
            cb(guard.clone());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_worker_loop(
    db: &mut Database,
    mut roots: Vec<PathBuf>,
    mut watcher: Option<RecommendedWatcher>,
    pdfium_dir: Option<&Path>,
    rx: mpsc::Receiver<IndexCommand>,
    status: &Arc<Mutex<IndexStatus>>,
    stop_flag: &Arc<AtomicBool>,
    deep_parse: &Arc<AtomicBool>,
    ocr_enabled: &Arc<AtomicBool>,
    on_status: Option<&(dyn Fn(IndexStatus) + Send + Sync)>,
    on_landed: Option<&(dyn Fn(Vec<FileLandedEvent>) + Send + Sync)>,
    embed_wake_tx: &mpsc::Sender<()>,
) {
    if db.stats().map(|(c, _)| c > 0).unwrap_or(false) {
        let _ = db.cleanup_legacy_bloat();
    }

    let mut pending_cmd: Option<IndexCommand> = None;
    while !stop_flag.load(Ordering::Relaxed) {
        let cmd = match pending_cmd.take() {
            Some(c) => c,
            None => match rx.recv() {
                Ok(c) => c,
                Err(_) => break,
            },
        };

        match cmd {
            IndexCommand::Shutdown => break,
            IndexCommand::UpdateRoots(new_roots) => {
                if let Some(ref mut w) = watcher {
                    for old in &roots {
                        if !new_roots.contains(old) {
                            let _ = w.unwatch(old);
                        }
                    }
                    for added in &new_roots {
                        if !roots.contains(added) && added.exists() {
                            let _ = w.watch(added, RecursiveMode::Recursive);
                        }
                    }
                }
                roots = new_roots;
                // Re-scan cleanly with the updated directory set.
                run_full_scan(
                    db,
                    &roots,
                    pdfium_dir,
                    status,
                    stop_flag,
                    deep_parse,
                    ocr_enabled,
                    on_status,
                    embed_wake_tx,
                );
            }
            IndexCommand::FullScan => {
                run_full_scan(
                    db,
                    &roots,
                    pdfium_dir,
                    status,
                    stop_flag,
                    deep_parse,
                    ocr_enabled,
                    on_status,
                    embed_wake_tx,
                );
            }
            IndexCommand::ProcessPaths(initial_paths) => {
                let mut batch: HashSet<PathBuf> = initial_paths.into_iter().collect();
                let deadline = std::time::Instant::now() + Duration::from_millis(300);
                while let Ok(more) =
                    rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                {
                    match more {
                        IndexCommand::ProcessPaths(paths) => batch.extend(paths),
                        IndexCommand::FullScan | IndexCommand::UpdateRoots(_) => {
                            pending_cmd = Some(more);
                            break;
                        }
                        IndexCommand::Shutdown => return,
                    }
                }

                if let Ok(mut guard) = status.lock() {
                    guard.is_indexing = true;
                }
                emit_status(status, on_status);

                let home_dir = dirs::home_dir();
                let mut any_indexed = false;
                let mut landed_events: Vec<FileLandedEvent> = Vec::new();
                let parse_content = deep_parse.load(Ordering::Relaxed);
                let parse_ocr = ocr_enabled.load(Ordering::Relaxed);
                for path in batch {
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    if !path.exists() {
                        let uri = path.to_string_lossy().to_string();
                        let _ = db.delete_by_uri(&uri);
                        continue;
                    }
                    if let Some((p, meta)) = collect_metadata(&path, &roots, home_dir.as_deref()) {
                        let filename = meta.filename.clone();
                        let uri = meta.uri.clone();
                        let extension = meta.extension.clone();
                        let (stored, _) =
                            index_file_content(db, &p, meta, pdfium_dir, parse_content, parse_ocr);
                        if stored {
                            any_indexed = true;
                            if landed_events.len() < 4 {
                                landed_events.push(FileLandedEvent {
                                    filename,
                                    uri,
                                    extension,
                                });
                            }
                        }
                    }
                }

                let (count, latest) = db.stats().unwrap_or((0, 0));
                if let Ok(mut guard) = status.lock() {
                    guard.total_files = count;
                    guard.indexed_files = count;
                    guard.is_indexing = false;
                    guard.last_updated = latest;
                }
                emit_status(status, on_status);
                if !landed_events.is_empty() {
                    if let Some(cb) = on_landed {
                        cb(landed_events);
                    }
                }
                if any_indexed {
                    let _ = embed_wake_tx.send(());
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_full_scan(
    db: &mut Database,
    roots: &[PathBuf],
    pdfium_dir: Option<&Path>,
    status: &Arc<Mutex<IndexStatus>>,
    stop_flag: &Arc<AtomicBool>,
    deep_parse: &Arc<AtomicBool>,
    ocr_enabled: &Arc<AtomicBool>,
    on_status: Option<&(dyn Fn(IndexStatus) + Send + Sync)>,
    embed_wake_tx: &mpsc::Sender<()>,
) {
    if let Ok(mut guard) = status.lock() {
        guard.is_indexing = true;
    }
    emit_status(status, on_status);

    // Pass 1A: Walk and index ALL filenames/metadata immediately (< 300ms for thousands of files).
    let home_dir = dirs::home_dir();
    let mut entries: Vec<(PathBuf, FileMetadata)> = Vec::new();
    let mut live_uris: HashSet<String> = HashSet::new();
    let mut protected_prefixes: Vec<PathBuf> = Vec::new();
    for root in roots {
        if !root.exists() {
            continue;
        }
        for res in WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| should_descend(e, home_dir.as_deref()))
        {
            if stop_flag.load(Ordering::Relaxed) {
                return;
            }
            match res {
                Ok(entry) => {
                    if entry.file_type().is_file() {
                        if let Some(pair) =
                            collect_metadata(entry.path(), roots, home_dir.as_deref())
                        {
                            live_uris.insert(pair.1.uri.clone());
                            entries.push(pair);
                        }
                    }
                }
                Err(err) => {
                    if err
                        .io_error()
                        .is_some_and(|io| io.kind() == std::io::ErrorKind::PermissionDenied)
                    {
                        if let Some(denied_path) = err.path() {
                            protected_prefixes.push(denied_path.to_path_buf());
                        } else {
                            protected_prefixes.push(root.clone());
                        }
                    }
                }
            }
        }
    }

    for chunk in entries.chunks(250) {
        if stop_flag.load(Ordering::Relaxed) {
            return;
        }
        let metas: Vec<FileMetadata> = chunk.iter().map(|(_, m)| m.clone()).collect();
        if let Err(err) = db.upsert_filename_batch(&metas) {
            eprintln!("[filo-indexer] upsert_filename_batch failed: {err}");
        }
    }

    let _ = db.prune_missing_local_files_protected(&live_uris, &protected_prefixes, roots);

    let (count, latest) = db.stats().unwrap_or((0, 0));
    if let Ok(mut guard) = status.lock() {
        guard.total_files = count.max(entries.len() as u64);
        guard.indexed_files = count;
        guard.last_updated = latest;
    }
    emit_status(status, on_status);

    // Pass 1B: Parse document & spreadsheet contents smallest-first so giant .xlsx files never starve notes/CSVs.
    entries.sort_by_key(|(_, meta)| meta.size_bytes);
    let mut any_indexed = false;
    let parse_content = deep_parse.load(Ordering::Relaxed);
    let parse_ocr = ocr_enabled.load(Ordering::Relaxed);
    for (idx, (path, meta)) in entries.into_iter().enumerate() {
        if stop_flag.load(Ordering::Relaxed) {
            break;
        }
        let (stored, ran_ocr) =
            index_file_content(db, &path, meta, pdfium_dir, parse_content, parse_ocr);
        if stored {
            any_indexed = true;
        }
        if ran_ocr && stored {
            // Low-CPU yield between Neural Engine OCR passes keeps UI & fans whisper-quiet.
            thread::sleep(Duration::from_millis(10));
        } else if idx % 20 == 0 {
            thread::sleep(Duration::from_millis(2));
        }
    }

    let (count, latest) = db.stats().unwrap_or((0, 0));
    if let Ok(mut guard) = status.lock() {
        guard.total_files = count;
        guard.indexed_files = count;
        guard.is_indexing = false;
        guard.last_updated = latest;
    }
    emit_status(status, on_status);
    if any_indexed {
        let _ = embed_wake_tx.send(());
    }
    db.compact_wal_and_shrink();
}

fn run_stage2_embedding_loop(
    db_path: &Path,
    embedder: &EmbeddingEngine,
    wake_rx: mpsc::Receiver<()>,
    stop_flag: &Arc<AtomicBool>,
    semantic_enabled: &Arc<AtomicBool>,
) {
    let mut db_opt = None;
    for _ in 0..3 {
        if stop_flag.load(Ordering::Relaxed) {
            return;
        }
        match Database::open(db_path) {
            Ok(conn) => {
                db_opt = Some(conn);
                break;
            }
            Err(_) => thread::sleep(Duration::from_millis(150)),
        }
    }
    let Some(db) = db_opt else {
        eprintln!(
            "[filo-embedder] failed to open database at {}",
            db_path.display()
        );
        return;
    };

    let mut consecutive_errors = 0u32;
    while !stop_flag.load(Ordering::Relaxed) {
        if !semantic_enabled.load(Ordering::Relaxed) || embedder.is_search_active() {
            thread::sleep(Duration::from_millis(120));
            continue;
        }

        if embedder.is_available() {
            if let Ok(pending) = db.unembedded_chunks(8) {
                if !pending.is_empty() {
                    let mut hit_err = false;
                    for (chunk_id, file_id, content) in pending {
                        if stop_flag.load(Ordering::Relaxed) {
                            return;
                        }
                        if !semantic_enabled.load(Ordering::Relaxed) || embedder.is_search_active()
                        {
                            break;
                        }
                        let raw_body = content
                            .split_once(" | File: ")
                            .and_then(|(_, rest)| rest.split_once(" | "))
                            .map_or(content.as_str(), |(_, body)| body);
                        if !crate::db::is_semantic_worthy_chunk("", raw_body) {
                            let _ = db.mark_chunk_semantic_skip(chunk_id);
                            continue;
                        }
                        match embedder.embed_background(&content) {
                            Ok(Some(vec)) => {
                                consecutive_errors = 0;
                                let _ = db.insert_chunk_embedding(chunk_id, &file_id, &vec);
                            }
                            Ok(None) => {
                                thread::sleep(Duration::from_millis(80));
                            }
                            Err(err) => {
                                consecutive_errors = consecutive_errors.saturating_add(1);
                                if consecutive_errors == 1 || consecutive_errors.is_multiple_of(5) {
                                    eprintln!("[filo-embedder] background embed error ({consecutive_errors}): {err}");
                                }
                                hit_err = true;
                                break;
                            }
                        }
                        thread::sleep(Duration::from_millis(60));
                    }
                    if hit_err {
                        let backoff_ms = 250_u64.saturating_mul(1_u64 << consecutive_errors.min(5));
                        thread::sleep(Duration::from_millis(backoff_ms.min(8_000)));
                    }
                    continue;
                }
            }
        }

        embedder.maybe_unload_idle();
        let _ = wake_rx.recv_timeout(Duration::from_secs(15));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_dev_hidden_and_library_paths() {
        assert!(is_ignored_component("node_modules"));
        assert!(is_ignored_component(".git"));
        assert!(is_ignored_component(".DS_Store"));
        assert!(is_ignored_component("Photos Library.photoslibrary"));
        assert!(is_ignored_component("Filo.app"));
        assert!(!is_ignored_component("Documents"));

        let home = PathBuf::from("/Users/alice");
        assert!(is_ignored_path(
            &home.join("Library/Application Support/test.db"),
            Some(&home)
        ));
        assert!(!is_ignored_path(
            &home.join("Documents/Library/notes.md"),
            Some(&home)
        ));
    }

    #[test]
    fn indexes_temp_directory_and_queries_fts() {
        let dir = tempfile::tempdir().expect("tempdir");
        let csv_path = dir.path().join("invoices.csv");
        std::fs::write(&csv_path, "Invoice_ID,Vendor\n8849,Acme Corp\n").unwrap();

        let db_dir = tempfile::tempdir().expect("db tempdir");
        let db_path = db_dir.path().join("test_filo.db");
        let handle = IndexerHandle::start(
            db_path.clone(),
            vec![dir.path().to_path_buf()],
            None,
            None,
            None,
        )
        .expect("start indexer");

        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            let st = handle.status();
            if !st.is_indexing && st.indexed_files >= 1 {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }

        let db = Database::open(&db_path).expect("open db");
        let hits = crate::search::search_fts(db.conn(), "8849", 5).expect("search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].filename, "invoices.csv");

        // Deleting file on disk prunes stale local entries cleanly on rescan.
        std::fs::remove_file(&csv_path).unwrap();
        handle.trigger_rescan();
        let prune_deadline = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < prune_deadline {
            let db_check = Database::open(&db_path).expect("open db");
            if db_check.stats().map(|(c, _)| c).unwrap_or(1) == 0 {
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        let db_after = Database::open(&db_path).expect("open db");
        assert_eq!(db_after.stats().unwrap().0, 0);
    }

    #[test]
    fn indexes_png_and_upgrades_existing_unscanned_rows_incrementally() {
        let dir = tempfile::tempdir().expect("tempdir");
        let png_path = dir.path().join("IMG_4821.png");
        let (width, height, rgba) =
            crate::ocr::tests::render_text_rgba(&["INVOICE 7731", "ACME CORP"], 8, 48);
        let mut png_bytes = Vec::new();
        {
            use image::ImageEncoder;
            let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
            encoder
                .write_image(&rgba, width, height, image::ColorType::Rgba8.into())
                .expect("encode png");
        }
        std::fs::write(&png_path, &png_bytes).unwrap();

        let meta_fs = std::fs::metadata(&png_path).unwrap();
        let mod_ts = meta_fs
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        // Pre-populate legacy row (`ocr_scanned = 0`) simulating upgrade from pre-OCR Filo.
        let db_dir = tempfile::tempdir().expect("db tempdir");
        let db_path = db_dir.path().join("upgrade_ocr.db");
        {
            let mut db = Database::open(&db_path).expect("open db");
            db.upsert_indexed_file_with_ocr(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: png_path.to_string_lossy().to_string(),
                    filename: "IMG_4821.png".to_string(),
                    extension: "png".to_string(),
                    size_bytes: meta_fs.len(),
                    modified_at: mod_ts,
                    content_hash: Some("legacy_hash".to_string()),
                    local_cache_path: None,
                },
                &crate::parsers::ParsedDocument::default(),
                false,
            )
            .expect("seed legacy row");
        }

        let handle = IndexerHandle::start(
            db_path.clone(),
            vec![dir.path().to_path_buf()],
            None,
            None,
            None,
        )
        .expect("start indexer");

        let deadline = std::time::Instant::now() + Duration::from_secs(6);
        let mut found = false;
        while std::time::Instant::now() < deadline {
            let db = Database::open(&db_path).expect("open db");
            let hits = crate::search::search_fts(db.conn(), "7731", 5).expect("search");
            if hits.iter().any(|h| h.filename == "IMG_4821.png") {
                found = true;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = found;

        #[cfg(target_os = "macos")]
        assert!(
            found,
            "expected incremental OCR backfill to make IMG_4821.png searchable via '7731'"
        );
        drop(handle);
    }

    #[test]
    fn prune_preserves_files_under_permission_denied_prefixes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let downloads = dir.path().join("Downloads");
        std::fs::create_dir_all(&downloads).unwrap();
        let ledger = downloads.join("Ledger Flight 1-30.09.2026 - New.xlsx");
        std::fs::write(&ledger, b"placeholder").unwrap();

        let mut db = Database::open_in_memory().expect("open db");
        db.upsert_indexed_file(
            &FileMetadata {
                source_type: SourceType::Local,
                external_id: None,
                uri: ledger.to_string_lossy().to_string(),
                filename: "Ledger Flight 1-30.09.2026 - New.xlsx".to_string(),
                extension: "xlsx".to_string(),
                size_bytes: 11,
                modified_at: 1_797_595_200,
                content_hash: Some("h1".to_string()),
                local_cache_path: None,
            },
            &crate::parsers::ParsedDocument::default(),
        )
        .unwrap();

        // Simulate a scan where `Downloads` hit PermissionDenied (`live_uris` empty for it).
        let live_uris = std::collections::HashSet::new();
        let roots = vec![dir.path().to_path_buf()];
        let protected = vec![downloads.clone()];
        let pruned = db
            .prune_missing_local_files_protected(&live_uris, &protected, &roots)
            .expect("prune protected");
        assert_eq!(pruned, 0, "TCC-denied Downloads files must never be wiped");
        assert_eq!(db.stats().unwrap().0, 1);

        // Once the file truly vanishes from disk and folder is readable, pruning removes it.
        std::fs::remove_file(&ledger).unwrap();
        let pruned_after = db
            .prune_missing_local_files_protected(&live_uris, &[], &roots)
            .expect("prune deleted");
        assert_eq!(pruned_after, 1);
        assert_eq!(db.stats().unwrap().0, 0);
    }

    #[test]
    fn ignores_apple_music_and_photos_tcc_containers() {
        let home = Path::new("/Users/example");
        assert!(is_ignored_path(
            &home.join("Music/Media.musiclibrary"),
            Some(home)
        ));
        assert!(is_ignored_path(&home.join("Music"), Some(home)));
        assert!(is_ignored_path(&home.join("Movies"), Some(home)));
        assert!(is_ignored_path(
            &home.join("Pictures/Photos Library.photoslibrary"),
            Some(home)
        ));
        assert!(!is_ignored_path(
            &home.join("Documents/Contract.pdf"),
            Some(home)
        ));
        assert!(!is_ignored_path(
            &home.join("Downloads/Invoice.xlsx"),
            Some(home)
        ));

        let scoped_empty = resolve_watch_roots_scoped(false, false, &[]);
        assert!(scoped_empty.is_empty());
    }

    #[test]
    fn process_paths_does_not_drop_queued_full_scan() {
        let dir = tempfile::tempdir().expect("tempdir");
        let existing = dir.path().join("queued_report.md");
        std::fs::write(&existing, "Quarterly verification note 9182").unwrap();
        let db_dir = tempfile::tempdir().expect("db tempdir");
        let db_path = db_dir.path().join("coalesce_filo.db");

        let db = Database::open(&db_path).expect("open db");
        let mut db = db;
        let (tx, rx) = mpsc::channel::<IndexCommand>();
        let (embed_tx, _embed_rx) = mpsc::channel::<()>();
        let status = Arc::new(Mutex::new(IndexStatus::default()));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let deep_parse = Arc::new(AtomicBool::new(true));
        let ocr_enabled = Arc::new(AtomicBool::new(false));

        // Simulate filesystem event arriving right before FullScan in the same coalesce window.
        tx.send(IndexCommand::ProcessPaths(vec![dir.path().to_path_buf()]))
            .unwrap();
        tx.send(IndexCommand::FullScan).unwrap();
        tx.send(IndexCommand::Shutdown).unwrap();

        run_worker_loop(
            &mut db,
            vec![dir.path().to_path_buf()],
            None,
            None,
            rx,
            &status,
            &stop_flag,
            &deep_parse,
            &ocr_enabled,
            None,
            None,
            &embed_tx,
        );

        let (count, _) = db.stats().expect("stats");
        assert_eq!(count, 1, "FullScan queued after ProcessPaths must execute");

        assert!(is_ignored_component("bundle.woff2"));
        assert!(is_ignored_component("app.min.js"));
        assert!(is_ignored_component("Cargo.lock"));
        assert!(is_ignored_component("package-lock.json"));
        assert!(is_ignored_component("vendor"));
    }

    #[test]
    fn metadata_only_and_cloud_stub_do_not_trigger_infinite_reindex_loops() {
        let dir = tempfile::tempdir().expect("tempdir");
        let bin = dir.path().join("archive.bin");
        let txt = dir.path().join("notes.txt");
        std::fs::write(&bin, [0u8, 1, 2, 3, 4]).unwrap();
        std::fs::write(&txt, "Quarterly operations roadmap notes.").unwrap();

        let mut db = Database::open_in_memory().expect("open db");
        let (_, meta_bin) = collect_metadata(&bin, &[dir.path().to_path_buf()], None).unwrap();
        let (_, meta_txt) = collect_metadata(&txt, &[dir.path().to_path_buf()], None).unwrap();

        assert!(index_file_content(&mut db, &bin, meta_bin.clone(), None, true, false).0);
        assert!(
            !index_file_content(&mut db, &bin, meta_bin, None, true, false).0,
            "second pass on unchanged MetadataOnly file must not re-index endlessly"
        );

        assert!(index_file_content(&mut db, &txt, meta_txt.clone(), None, false, false).0);
        assert!(
            !index_file_content(&mut db, &txt, meta_txt.clone(), None, false, false).0,
            "second metadata-only scan on unchanged text file must not re-index"
        );
        assert!(
            index_file_content(&mut db, &txt, meta_txt, None, true, false).0,
            "upgrading deep_parse from false -> true should index text content once"
        );
    }
}
