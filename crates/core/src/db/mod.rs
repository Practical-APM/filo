//! SQLite storage layer (`filo.db`) with WAL mode, FTS5, and v2 cloud-ready schema.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Once;

use rusqlite::{ffi::sqlite3_auto_extension, params, Connection, OptionalExtension};
use sqlite_vec::sqlite3_vec_init;
use uuid::Uuid;
use zerocopy::IntoBytes;

use crate::parsers::{ParsedDocument, TabularCell};
use crate::search::{short_parent_hint, SourceType};
use crate::Result;

static SQLITE_VEC_INIT: Once = Once::new();

#[allow(clippy::missing_transmute_annotations)]
fn ensure_sqlite_vec_registered() {
    SQLITE_VEC_INIT.call_once(|| unsafe {
        sqlite3_auto_extension(Some(std::mem::transmute(sqlite3_vec_init as *const ())));
    });
}

/// Generate a time-ordered UUIDv7 primary key for the `files` table (`docs/CONTRACTS.md`).
pub fn new_file_id() -> String {
    Uuid::now_v7().to_string()
}

/// Core relational + FTS5 schema matching `docs/CONTRACTS.md`.
pub const CORE_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS files (
    id TEXT PRIMARY KEY,
    source_type TEXT NOT NULL DEFAULT 'local',
    external_id TEXT,
    uri TEXT NOT NULL UNIQUE,
    filename TEXT NOT NULL,
    extension TEXT NOT NULL DEFAULT '',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    modified_at INTEGER NOT NULL,
    content_hash TEXT,
    local_cache_path TEXT
);

CREATE INDEX IF NOT EXISTS idx_files_source ON files(source_type);
CREATE INDEX IF NOT EXISTS idx_files_modified ON files(modified_at DESC);
CREATE INDEX IF NOT EXISTS idx_files_extension ON files(extension, modified_at DESC);

CREATE TABLE IF NOT EXISTS chunks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    chunk_index INTEGER NOT NULL,
    content TEXT NOT NULL,
    semantic_skip INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS tabular_cells (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    sheet_name TEXT NOT NULL,
    row_index INTEGER NOT NULL,
    col_header TEXT NOT NULL,
    cell_value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS file_aliases (
    id TEXT PRIMARY KEY,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    alias TEXT NOT NULL,
    alias_norm TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_file_aliases_unique ON file_aliases(file_id, alias_norm);
CREATE INDEX IF NOT EXISTS idx_file_aliases_norm ON file_aliases(alias_norm);

CREATE TABLE IF NOT EXISTS file_usage (
    file_id TEXT PRIMARY KEY REFERENCES files(id) ON DELETE CASCADE,
    select_count INTEGER NOT NULL DEFAULT 0,
    last_selected_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS learned_query_aliases (
    query_norm TEXT NOT NULL,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    confirm_count INTEGER NOT NULL DEFAULT 1,
    skip_count INTEGER NOT NULL DEFAULT 0,
    last_confirmed_at INTEGER NOT NULL,
    PRIMARY KEY(query_norm, file_id)
);

CREATE INDEX IF NOT EXISTS idx_learned_query_aliases_norm ON learned_query_aliases(query_norm);

CREATE TABLE IF NOT EXISTS voice_corrections (
    heard_norm TEXT NOT NULL,
    target_term TEXT NOT NULL,
    confirm_count INTEGER NOT NULL DEFAULT 1,
    last_used_at INTEGER NOT NULL,
    PRIMARY KEY(heard_norm, target_term)
);

CREATE INDEX IF NOT EXISTS idx_voice_corrections_heard ON voice_corrections(heard_norm);

CREATE VIRTUAL TABLE IF NOT EXISTS fts_index USING fts5(
    file_id UNINDEXED,
    entity_type UNINDEXED,
    context_meta,
    searchable_text,
    tokenize = 'unicode61 remove_diacritics 2',
    prefix = '2 3'
);

CREATE TABLE IF NOT EXISTS fts_refs (
    fts_rowid INTEGER PRIMARY KEY,
    file_id TEXT NOT NULL,
    entity_type TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_fts_refs_fid ON fts_refs(file_id, entity_type);
"#;

/// Vector virtual table DDL (`sqlite-vec`, 384 dims for `bge-small-en-v1.5`), initialized in Phase 3.
pub const VEC_SCHEMA_SQL: &str = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS vec_chunks USING vec0(
    chunk_id INTEGER PRIMARY KEY,
    file_id TEXT,
    embedding float[384]
);
"#;

/// Metadata for an indexed file entry.
#[derive(Debug, Clone)]
pub struct FileMetadata {
    pub source_type: SourceType,
    pub external_id: Option<String>,
    pub uri: String,
    pub filename: String,
    pub extension: String,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub content_hash: Option<String>,
    pub local_cache_path: Option<String>,
}

/// Stored row returned for drag-out, clipboard copy, or MCP `get_file_handle`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub id: String,
    pub source_type: SourceType,
    pub external_id: Option<String>,
    pub uri: String,
    pub filename: String,
    pub extension: String,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub content_hash: Option<String>,
    pub local_cache_path: Option<String>,
}

/// Summary of one sheet tab inside a spreadsheet file.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OutlineSheetSummary {
    pub name: String,
    pub row_count: usize,
}

/// Stored personal voice/text alias pinned to a local file.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileAliasRecord {
    pub id: String,
    pub file_id: String,
    pub alias: String,
    pub filename: String,
    pub extension: String,
    pub uri: String,
    pub created_at: i64,
}

/// Silently auto-learned association between a repeated search phrase and a user-picked file.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LearnedQueryAliasRecord {
    pub query_norm: String,
    pub file_id: String,
    pub filename: String,
    pub extension: String,
    pub uri: String,
    pub confirm_count: i64,
    #[serde(default)]
    pub skip_count: i64,
    pub last_confirmed_at: i64,
}

/// Portable team alias entry exported without raw files or full machine paths.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TeamAliasEntry {
    pub alias: String,
    pub filename_hint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_hint: Option<String>,
}

/// Shareable team file-alias pack (`*.filo-aliases.json`), 100% metadata-only.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TeamAliasPack {
    pub version: u32,
    pub pack_name: String,
    pub created_at: i64,
    pub entries: Vec<TeamAliasEntry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TeamAliasImportReport {
    pub imported: usize,
    pub unmatched: Vec<String>,
    pub skipped_sensitive: usize,
}

/// First-line preview of an indexed text/OCR chunk.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OutlineChunkPreview {
    pub index: usize,
    pub preview: String,
}

/// Structural overview of a local document or workbook returned by `get_document_outline`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentOutline {
    pub record: FileRecord,
    pub total_chunks: usize,
    pub total_spreadsheet_rows: usize,
    pub sheets: Vec<OutlineSheetSummary>,
    pub chunk_previews: Vec<OutlineChunkPreview>,
}

fn source_type_str(st: SourceType) -> &'static str {
    match st {
        SourceType::Local => "local",
        SourceType::Gdrive => "gdrive",
        SourceType::Onedrive => "onedrive",
    }
}

pub(crate) fn parse_source_type(raw: &str) -> SourceType {
    match raw {
        "gdrive" => SourceType::Gdrive,
        "onedrive" => SourceType::Onedrive,
        _ => SourceType::Local,
    }
}

/// Wrapper around the local SQLite database connection.
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open (or create) a file-backed database and apply WAL + core migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        ensure_sqlite_vec_registered();
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    /// Open an in-memory SQLite database for tests and benchmarks.
    pub fn open_in_memory() -> Result<Self> {
        ensure_sqlite_vec_registered();
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_millis(5_000))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            ",
        )?;
        conn.execute_batch(CORE_SCHEMA_SQL)?;
        conn.execute_batch(VEC_SCHEMA_SQL)?;
        let has_skip_col: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('chunks') WHERE name = 'semantic_skip'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if has_skip_col == 0 {
            let _ = conn.execute(
                "ALTER TABLE chunks ADD COLUMN semantic_skip INTEGER NOT NULL DEFAULT 0",
                [],
            );
        }
        let has_ocr_col: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('files') WHERE name = 'ocr_scanned'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if has_ocr_col == 0 {
            let _ = conn.execute(
                "ALTER TABLE files ADD COLUMN ocr_scanned INTEGER NOT NULL DEFAULT 0",
                [],
            );
        }
        let has_learned_skip: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('learned_query_aliases') WHERE name = 'skip_count'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if has_learned_skip == 0 {
            let _ = conn.execute(
                "ALTER TABLE learned_query_aliases ADD COLUMN skip_count INTEGER NOT NULL DEFAULT 0",
                [],
            );
        }
        let _ = conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_files_extension ON files(extension, modified_at DESC)",
            [],
        );
        let _ = conn.execute(
            "UPDATE files SET extension = LOWER(extension) WHERE extension != LOWER(extension)",
            [],
        );
        let has_refs: i64 = conn
            .query_row("SELECT EXISTS(SELECT 1 FROM fts_refs LIMIT 1)", [], |row| {
                row.get(0)
            })
            .unwrap_or(0);
        if has_refs == 0 {
            let _ = conn.execute(
                "INSERT OR IGNORE INTO fts_refs (fts_rowid, file_id, entity_type)
                 SELECT rowid, file_id, entity_type FROM fts_index",
                [],
            );
        }
        Ok(Self { conn })
    }

    /// Configure a long-lived connection for fast non-blocking read/search queries.
    pub fn configure_read_only(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA query_only = ON;
            PRAGMA temp_store = MEMORY;
            PRAGMA cache_size = -16000;
            ",
        )?;
        Ok(())
    }

    /// Access the underlying `rusqlite::Connection`.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Check whether a file needs full content re-indexing (`modified_at`, `size_bytes`, or missing `content_hash`).
    pub fn needs_reindex(&self, uri: &str, modified_at: i64, size_bytes: u64) -> Result<bool> {
        self.needs_reindex_with_ocr(uri, modified_at, size_bytes, false)
    }

    /// Check whether a file needs re-extraction, including one-time OCR backfill or deep-parse upgrade.
    pub fn needs_reindex_with_ocr(
        &self,
        uri: &str,
        modified_at: i64,
        size_bytes: u64,
        ocr_pending_for_format: bool,
    ) -> Result<bool> {
        self.needs_reindex_with_mode(uri, modified_at, size_bytes, true, ocr_pending_for_format)
    }

    /// Check whether a file needs indexing given current `deep_parse` & `ocr_pending` modes.
    pub fn needs_reindex_with_mode(
        &self,
        uri: &str,
        modified_at: i64,
        size_bytes: u64,
        deep_parse_active: bool,
        ocr_pending_for_format: bool,
    ) -> Result<bool> {
        let existing: Option<(i64, i64, Option<String>, i64)> = self
            .conn
            .query_row(
                "SELECT modified_at, size_bytes, content_hash, ocr_scanned FROM files WHERE uri = ?1",
                params![uri],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;

        Ok(match existing {
            Some((prev_mod, prev_size, hash, ocr_scanned)) => {
                let needs_deep_upgrade =
                    deep_parse_active && hash.as_deref().is_some_and(|h| h.starts_with("meta:"));
                hash.is_none()
                    || prev_mod != modified_at
                    || prev_size != size_bytes as i64
                    || needs_deep_upgrade
                    || (ocr_pending_for_format && ocr_scanned == 0)
            }
            None => true,
        })
    }

    /// Pass 1A fast batch upsert of filenames + metadata (leaves `content_hash = NULL` when new/modified).
    pub fn upsert_filename_batch(&mut self, metas: &[FileMetadata]) -> Result<usize> {
        if metas.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let mut inserted_or_updated = 0usize;

        {
            let mut stmt_check =
                tx.prepare("SELECT id, modified_at, size_bytes FROM files WHERE uri = ?1")?;
            let mut stmt_insert = tx.prepare(
                "INSERT INTO files (id, source_type, external_id, uri, filename, extension, size_bytes, modified_at, content_hash, local_cache_path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9)",
            )?;
            let mut stmt_update = tx.prepare(
                "UPDATE files SET filename = ?2, extension = ?3, size_bytes = ?4, modified_at = ?5, content_hash = NULL WHERE id = ?1",
            )?;
            let mut stmt_del_fts = tx.prepare(
                "DELETE FROM fts_index WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1 AND entity_type = 'filename')",
            )?;
            let mut stmt_del_refs =
                tx.prepare("DELETE FROM fts_refs WHERE file_id = ?1 AND entity_type = 'filename'")?;
            let mut stmt_ins_fts = tx.prepare(
                "INSERT INTO fts_index (file_id, entity_type, context_meta, searchable_text) VALUES (?1, 'filename', ?2, ?3)",
            )?;
            let mut stmt_ins_ref = tx.prepare(
                "INSERT OR REPLACE INTO fts_refs (fts_rowid, file_id, entity_type) VALUES (?1, ?2, 'filename')",
            )?;

            for meta in metas {
                let existing: Option<(String, i64, i64)> = stmt_check
                    .query_row(params![meta.uri], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })
                    .optional()?;

                let parent_hint = short_parent_hint(&meta.uri);
                let ext_lower = meta.extension.trim_start_matches('.').to_ascii_lowercase();

                match existing {
                    Some((id, prev_mod, prev_size))
                        if prev_mod == meta.modified_at && prev_size == meta.size_bytes as i64 =>
                    {
                        let _ = id;
                    }
                    Some((id, _, _)) => {
                        stmt_update.execute(params![
                            id,
                            meta.filename,
                            ext_lower,
                            meta.size_bytes as i64,
                            meta.modified_at
                        ])?;
                        stmt_del_fts.execute(params![id])?;
                        stmt_del_refs.execute(params![id])?;
                        stmt_ins_fts.execute(params![id, parent_hint, meta.filename])?;
                        let rid = tx.last_insert_rowid();
                        stmt_ins_ref.execute(params![rid, id])?;
                        inserted_or_updated += 1;
                    }
                    None => {
                        let id = new_file_id();
                        stmt_insert.execute(params![
                            id,
                            source_type_str(meta.source_type),
                            meta.external_id,
                            meta.uri,
                            meta.filename,
                            ext_lower,
                            meta.size_bytes as i64,
                            meta.modified_at,
                            meta.local_cache_path
                        ])?;
                        stmt_ins_fts.execute(params![id, parent_hint, meta.filename])?;
                        let rid = tx.last_insert_rowid();
                        stmt_ins_ref.execute(params![rid, id])?;
                        inserted_or_updated += 1;
                    }
                }
            }
        }

        tx.commit()?;
        Ok(inserted_or_updated)
    }

    /// Insert or replace a file along with its chunks, tabular cells, and row-grouped FTS5 entries.
    pub fn upsert_indexed_file(
        &mut self,
        meta: &FileMetadata,
        doc: &ParsedDocument,
    ) -> Result<String> {
        self.upsert_indexed_file_with_ocr(meta, doc, true)
    }

    /// Insert or replace a file while recording whether local OCR has processed it.
    pub fn upsert_indexed_file_with_ocr(
        &mut self,
        meta: &FileMetadata,
        doc: &ParsedDocument,
        ocr_scanned: bool,
    ) -> Result<String> {
        let ocr_flag = i64::from(ocr_scanned);
        let tx = self.conn.transaction()?;

        let existing_id: Option<String> = tx
            .query_row(
                "SELECT id FROM files WHERE uri = ?1",
                params![meta.uri],
                |row| row.get(0),
            )
            .optional()?;

        let ext_lower = meta.extension.trim_start_matches('.').to_ascii_lowercase();
        let file_id = existing_id.unwrap_or_else(new_file_id);

        if tx
            .query_row(
                "SELECT 1 FROM files WHERE id = ?1",
                params![file_id],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .is_some()
        {
            tx.execute(
                "DELETE FROM vec_chunks WHERE file_id = ?1",
                params![file_id],
            )?;
            tx.execute("DELETE FROM chunks WHERE file_id = ?1", params![file_id])?;
            tx.execute(
                "DELETE FROM tabular_cells WHERE file_id = ?1",
                params![file_id],
            )?;
            tx.execute(
                "DELETE FROM fts_index WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1)",
                params![file_id],
            )?;
            tx.execute("DELETE FROM fts_refs WHERE file_id = ?1", params![file_id])?;
            tx.execute(
                "UPDATE files SET source_type = ?2, external_id = ?3, filename = ?4, extension = ?5, size_bytes = ?6, modified_at = ?7, content_hash = ?8, local_cache_path = ?9, ocr_scanned = ?10 WHERE id = ?1",
                params![
                    file_id,
                    source_type_str(meta.source_type),
                    meta.external_id,
                    meta.filename,
                    ext_lower,
                    meta.size_bytes as i64,
                    meta.modified_at,
                    meta.content_hash,
                    meta.local_cache_path,
                    ocr_flag,
                ],
            )?;
        } else {
            tx.execute(
                "INSERT INTO files (id, source_type, external_id, uri, filename, extension, size_bytes, modified_at, content_hash, local_cache_path, ocr_scanned) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    file_id,
                    source_type_str(meta.source_type),
                    meta.external_id,
                    meta.uri,
                    meta.filename,
                    ext_lower,
                    meta.size_bytes as i64,
                    meta.modified_at,
                    meta.content_hash,
                    meta.local_cache_path,
                    ocr_flag,
                ],
            )?;
        }

        let parent_hint = short_parent_hint(&meta.uri);

        // Filename FTS entry
        tx.execute(
            "INSERT INTO fts_index (file_id, entity_type, context_meta, searchable_text) VALUES (?1, 'filename', ?2, ?3)",
            params![file_id, parent_hint, meta.filename],
        )?;
        let fname_rid = tx.last_insert_rowid();
        tx.execute(
            "INSERT OR REPLACE INTO fts_refs (fts_rowid, file_id, entity_type) VALUES (?1, ?2, 'filename')",
            params![fname_rid, file_id],
        )?;

        // Text chunks (plus clean 1-line title descriptor for non-binary docs/slides/images without extracted prose)
        {
            let mut stmt_chunk = tx.prepare(
                "INSERT INTO chunks (file_id, chunk_index, content, semantic_skip) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut stmt_fts = tx.prepare(
                "INSERT INTO fts_index (file_id, entity_type, context_meta, searchable_text) VALUES (?1, 'chunk', ?2, ?3)",
            )?;
            let mut stmt_fts_ref = tx.prepare(
                "INSERT OR REPLACE INTO fts_refs (fts_rowid, file_id, entity_type) VALUES (?1, ?2, 'chunk')",
            )?;
            if doc.chunks.is_empty() {
                if let Some(title_summary) = semantic_title_summary(&meta.filename, &ext_lower) {
                    stmt_chunk.execute(params![file_id, 0_i64, title_summary, 0_i64])?;
                }
            } else {
                for (idx, chunk) in doc.chunks.iter().enumerate() {
                    let semantic_skip =
                        i64::from(!is_semantic_worthy_chunk_at(idx, &ext_lower, chunk));
                    stmt_chunk.execute(params![file_id, idx as i64, chunk, semantic_skip])?;
                    let preview = chunk
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(110)
                        .collect::<String>();
                    stmt_fts.execute(params![file_id, preview, chunk])?;
                    let rid = tx.last_insert_rowid();
                    stmt_fts_ref.execute(params![rid, file_id])?;
                }
            }
        }

        // Row-grouped FTS5 entries (`entity_type = 'cell'`) preserve full Sheet/Row/Col/Value lookup
        // in `< 2ms` without writing millions of unqueried `tabular_cells` bloat rows.
        if !doc.tabular_cells.is_empty() {
            let mut stmt_fts = tx.prepare(
                "INSERT INTO fts_index (file_id, entity_type, context_meta, searchable_text) VALUES (?1, 'cell', ?2, ?3)",
            )?;
            let mut stmt_fts_ref = tx.prepare(
                "INSERT OR REPLACE INTO fts_refs (fts_rowid, file_id, entity_type) VALUES (?1, ?2, 'cell')",
            )?;

            let mut cur_key: Option<(&str, usize)> = None;
            let mut cur_pairs: Vec<String> = Vec::new();

            let flush_row = |stmt_fts: &mut rusqlite::Statement<'_>,
                             stmt_fts_ref: &mut rusqlite::Statement<'_>,
                             last_row_conn: &Connection,
                             sheet: &str,
                             row_idx: usize,
                             pairs: &mut Vec<String>|
             -> rusqlite::Result<()> {
                if pairs.is_empty() {
                    return Ok(());
                }
                let row_meta = format!("{sheet} · Row {row_idx}");
                let row_text = pairs.join(" | ");
                stmt_fts.execute(params![file_id, row_meta, row_text])?;
                let rid = last_row_conn.last_insert_rowid();
                stmt_fts_ref.execute(params![rid, file_id])?;
                pairs.clear();
                Ok(())
            };

            for cell in &doc.tabular_cells {
                let key = (cell.sheet_name.as_str(), cell.row_index);
                if let Some((prev_sheet, prev_row)) = cur_key {
                    if (prev_sheet, prev_row) != key {
                        flush_row(
                            &mut stmt_fts,
                            &mut stmt_fts_ref,
                            &tx,
                            prev_sheet,
                            prev_row,
                            &mut cur_pairs,
                        )?;
                    }
                }
                cur_key = Some(key);
                cur_pairs.push(format!("{}: {}", cell.col_header, cell.cell_value));
            }
            if let Some((last_sheet, last_row)) = cur_key {
                flush_row(
                    &mut stmt_fts,
                    &mut stmt_fts_ref,
                    &tx,
                    last_sheet,
                    last_row,
                    &mut cur_pairs,
                )?;
            }
        }

        tx.commit()?;
        Ok(file_id)
    }

    /// Prune local file rows that no longer exist on disk or fell outside active watched roots.
    /// Preserves `gdrive`/`onedrive` rows for v2 cloud connectors.
    pub fn prune_missing_local_files(&mut self, live_uris: &HashSet<String>) -> Result<usize> {
        self.prune_missing_local_files_protected(live_uris, &[], &[])
    }

    /// Prune missing local file rows while protecting any paths inside macOS TCC
    /// `PermissionDenied` directories (`protected_prefixes`) or files that still exist on disk.
    pub fn prune_missing_local_files_protected(
        &mut self,
        live_uris: &HashSet<String>,
        protected_prefixes: &[std::path::PathBuf],
        active_roots: &[std::path::PathBuf],
    ) -> Result<usize> {
        let stale_ids: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT id, uri FROM files WHERE source_type = 'local'")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut stale = Vec::new();
            for row in rows {
                let (id, uri) = row?;
                if live_uris.contains(&uri) {
                    continue;
                }
                let uri_path = Path::new(&uri);
                if protected_prefixes
                    .iter()
                    .any(|prefix| uri_path == prefix || uri_path.starts_with(prefix))
                {
                    continue;
                }
                if !active_roots.is_empty() && active_roots.iter().any(|r| uri_path.starts_with(r))
                {
                    // Preserve file unless filesystem explicitly confirms NotFound (never delete on EPERM).
                    if !matches!(
                        std::fs::symlink_metadata(uri_path),
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound
                    ) {
                        continue;
                    }
                }
                stale.push(id);
            }
            stale
        };

        if stale_ids.is_empty() {
            return Ok(0);
        }

        let count = stale_ids.len();
        let tx = self.conn.transaction()?;
        {
            let mut del_vec = tx.prepare("DELETE FROM vec_chunks WHERE file_id = ?1")?;
            let mut del_fts = tx.prepare(
                "DELETE FROM fts_index WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1)",
            )?;
            let mut del_refs = tx.prepare("DELETE FROM fts_refs WHERE file_id = ?1")?;
            let mut del_file = tx.prepare("DELETE FROM files WHERE id = ?1")?;
            for id in &stale_ids {
                del_vec.execute(params![id])?;
                del_fts.execute(params![id])?;
                del_refs.execute(params![id])?;
                del_file.execute(params![id])?;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    /// Remove a deleted/missing file by URI.
    pub fn delete_by_uri(&mut self, uri: &str) -> Result<bool> {
        let tx = self.conn.transaction()?;
        let existing_id: Option<String> = tx
            .query_row("SELECT id FROM files WHERE uri = ?1", params![uri], |row| {
                row.get(0)
            })
            .optional()?;
        let Some(file_id) = existing_id else {
            return Ok(false);
        };
        tx.execute(
            "DELETE FROM vec_chunks WHERE file_id = ?1",
            params![file_id],
        )?;
        tx.execute(
            "DELETE FROM fts_index WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1)",
            params![file_id],
        )?;
        tx.execute("DELETE FROM fts_refs WHERE file_id = ?1", params![file_id])?;
        tx.execute("DELETE FROM files WHERE id = ?1", params![file_id])?;
        tx.commit()?;
        Ok(true)
    }

    /// Fetch full file metadata by ID (used by drag-out, clipboard, and MCP `get_file_handle`).
    pub fn get_file_by_id(&self, file_id: &str) -> Result<Option<FileRecord>> {
        let record = self
            .conn
            .query_row(
                "SELECT id, source_type, external_id, uri, filename, extension, size_bytes, modified_at, content_hash, local_cache_path FROM files WHERE id = ?1",
                params![file_id],
                |row| {
                    let st_raw: String = row.get(1)?;
                    Ok(FileRecord {
                        id: row.get(0)?,
                        source_type: parse_source_type(&st_raw),
                        external_id: row.get(2)?,
                        uri: row.get(3)?,
                        filename: row.get(4)?,
                        extension: row.get(5)?,
                        size_bytes: row.get::<_, i64>(6)?.max(0) as u64,
                        modified_at: row.get(7)?,
                        content_hash: row.get(8)?,
                        local_cache_path: row.get(9)?,
                    })
                },
            )
            .optional()?;
        Ok(record)
    }

    /// Fetch full file metadata by normalized path URI.
    pub fn get_file_by_uri(&self, uri: &str) -> Result<Option<FileRecord>> {
        let record = self
            .conn
            .query_row(
                "SELECT id, source_type, external_id, uri, filename, extension, size_bytes, modified_at, content_hash, local_cache_path FROM files WHERE uri = ?1",
                params![uri],
                |row| {
                    let st_raw: String = row.get(1)?;
                    Ok(FileRecord {
                        id: row.get(0)?,
                        source_type: parse_source_type(&st_raw),
                        external_id: row.get(2)?,
                        uri: row.get(3)?,
                        filename: row.get(4)?,
                        extension: row.get(5)?,
                        size_bytes: row.get::<_, i64>(6)?.max(0) as u64,
                        modified_at: row.get(7)?,
                        content_hash: row.get(8)?,
                        local_cache_path: row.get(9)?,
                    })
                },
            )
            .optional()?;
        Ok(record)
    }

    /// Return paginated indexed text/OCR chunks for a file (used by MCP `read_file_excerpt` & resources).
    pub fn read_file_chunks(
        &self,
        file_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<(usize, Vec<(i64, String)>)> {
        let total: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM chunks WHERE file_id = ?1",
            params![file_id],
            |row| row.get(0),
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT chunk_index, content FROM chunks WHERE file_id = ?1 ORDER BY chunk_index ASC LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(
            params![file_id, limit.clamp(1, 20) as i64, offset as i64],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )?;
        let chunks = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        Ok((total.max(0) as usize, chunks))
    }

    /// List matching tabular spreadsheet rows (`entity_type = 'cell'`) inside an indexed spreadsheet.
    pub fn read_spreadsheet_rows(
        &self,
        file_id: &str,
        filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<(String, String)>> {
        let mut out = Vec::new();
        let needle = filter.map(|s| s.trim().to_ascii_lowercase());
        if let Some(q) = needle.as_deref().filter(|s| !s.is_empty()) {
            let escaped = q
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let pattern = format!("%{escaped}%");
            let mut stmt = self.conn.prepare(
                "SELECT context_meta, searchable_text FROM fts_index
                 WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1 AND entity_type = 'cell')
                   AND LOWER(searchable_text) LIKE ?2 ESCAPE '\\'
                 LIMIT ?3",
            )?;
            let rows = stmt.query_map(
                params![file_id, pattern, limit.clamp(1, 50) as i64],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )?;
            for row in rows {
                out.push(row?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT context_meta, searchable_text FROM fts_index
                 WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1 AND entity_type = 'cell' LIMIT ?2)",
            )?;
            let rows = stmt.query_map(params![file_id, limit.clamp(1, 50) as i64], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for row in rows {
                out.push(row?);
            }
        }
        Ok(out)
    }

    /// List recently modified indexed files with optional extension & folder filters (strictly read-only).
    pub fn list_recent_files(
        &self,
        limit: usize,
        extension: Option<&str>,
        folder_contains: Option<&str>,
    ) -> Result<Vec<FileRecord>> {
        let mut clauses: Vec<String> = Vec::new();
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(ext) = extension.map(str::trim).filter(|s| !s.is_empty()) {
            args.push(rusqlite::types::Value::Text(
                ext.trim_start_matches('.').to_ascii_lowercase(),
            ));
            clauses.push(format!("extension = ?{}", args.len()));
        }
        if let Some(folder) = folder_contains.map(str::trim).filter(|s| !s.is_empty()) {
            let escaped = folder
                .to_ascii_lowercase()
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            args.push(rusqlite::types::Value::Text(format!("%{escaped}%")));
            clauses.push(format!("LOWER(uri) LIKE ?{} ESCAPE '\\'", args.len()));
        }
        args.push(rusqlite::types::Value::Integer(limit.clamp(1, 50) as i64));
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let sql = format!(
            "SELECT id, source_type, external_id, uri, filename, extension, size_bytes, modified_at, content_hash, local_cache_path
             FROM files {where_sql}
             ORDER BY modified_at DESC
             LIMIT ?{}",
            args.len()
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args), |row| {
            let st_raw: String = row.get(1)?;
            Ok(FileRecord {
                id: row.get(0)?,
                source_type: parse_source_type(&st_raw),
                external_id: row.get(2)?,
                uri: row.get(3)?,
                filename: row.get(4)?,
                extension: row.get(5)?,
                size_bytes: row.get::<_, i64>(6)?.max(0) as u64,
                modified_at: row.get(7)?,
                content_hash: row.get(8)?,
                local_cache_path: row.get(9)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// Summarize a file's structure (sheet tabs + row counts or chunk headings/previews)
    /// so AI coworkers inspect document layout before pulling excerpts.
    pub fn get_document_outline(&self, file_id: &str) -> Result<Option<DocumentOutline>> {
        let Some(record) = self.get_file_by_id(file_id)? else {
            return Ok(None);
        };

        let total_chunks: usize = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM chunks WHERE file_id = ?1",
                params![file_id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize;

        let mut chunk_stmt = self.conn.prepare(
            "SELECT chunk_index, content FROM chunks
             WHERE file_id = ?1
             ORDER BY chunk_index ASC
             LIMIT 12",
        )?;
        let chunk_previews = chunk_stmt
            .query_map(params![file_id], |row| {
                let idx = row.get::<_, i64>(0)?.max(0) as usize;
                let text: String = row.get(1)?;
                let first_line = text
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("")
                    .trim();
                let preview: String = first_line.chars().take(140).collect();
                Ok(OutlineChunkPreview {
                    index: idx,
                    preview,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let mut cell_stmt = self.conn.prepare(
            "SELECT context_meta FROM fts_index
             WHERE rowid IN (SELECT fts_rowid FROM fts_refs WHERE file_id = ?1 AND entity_type = 'cell')",
        )?;
        let mut sheet_counts = std::collections::BTreeMap::<String, usize>::new();
        let mut total_spreadsheet_rows = 0usize;
        let meta_rows = cell_stmt.query_map(params![file_id], |row| row.get::<_, String>(0))?;
        for meta in meta_rows.flatten() {
            total_spreadsheet_rows += 1;
            let sheet = meta
                .split(" · ")
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Sheet1")
                .to_string();
            *sheet_counts.entry(sheet).or_insert(0) += 1;
        }
        let sheets = sheet_counts
            .into_iter()
            .map(|(name, row_count)| OutlineSheetSummary { name, row_count })
            .collect();

        Ok(Some(DocumentOutline {
            record,
            total_chunks,
            total_spreadsheet_rows,
            sheets,
            chunk_previews,
        }))
    }

    /// Fetch chunks not yet embedded in `vec_chunks` for Stage 2 background indexing,
    /// unifying file kind, parent folder, humanized filename, and extracted/OCR body text.
    pub fn unembedded_chunks(&self, limit: usize) -> Result<Vec<(i64, String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.file_id, f.uri, f.filename, f.extension, c.content
             FROM chunks c
             JOIN files f ON f.id = c.file_id
             LEFT JOIN vec_chunks v ON v.chunk_id = c.id
             WHERE v.chunk_id IS NULL AND c.semantic_skip = 0
             ORDER BY c.id ASC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let id: i64 = row.get(0)?;
            let file_id: String = row.get(1)?;
            let uri: String = row.get(2)?;
            let filename: String = row.get(3)?;
            let extension: String = row.get(4)?;
            let content: String = row.get(5)?;
            let kind = metadata_kind_label(&extension);
            let grounded = format!(
                "{kind} · Folder: {} | File: {} | {}",
                short_parent_hint(&uri),
                humanize_filename(&filename),
                content
            );
            Ok((id, file_id, grounded))
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// Checkpoint WAL cleanly and release SQLite page memory to keep disk and idle RAM minimal.
    pub fn compact_wal_and_shrink(&self) {
        let _ = self
            .conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA shrink_memory;");
    }

    /// Remove redundant `tabular_cells`, ungrouped legacy per-cell `fts_index` rows,
    /// and polluted non-prose JSON/lock `vec_chunks` from older indexes, vacuuming freed space.
    pub fn cleanup_legacy_bloat(&mut self) -> Result<(usize, usize)> {
        let purged_cells = self.conn.execute("DELETE FROM tabular_cells", [])?;

        // Detect legacy ungrouped single-cell FTS rows (`Sheet · Row N · Col: Val`).
        // Re-flag those spreadsheets (`content_hash = NULL`) so Pass 2 indexes them row-grouped (~25x smaller).
        let legacy_single_cell_rows: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM fts_index WHERE entity_type = 'cell' AND context_meta LIKE '% · Row % · %'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let tx = self.conn.transaction()?;
        let mut purged_fts_cells = 0usize;
        if legacy_single_cell_rows > 0 {
            tx.execute(
                "UPDATE files SET content_hash = NULL
                 WHERE id IN (
                     SELECT DISTINCT file_id FROM fts_index
                     WHERE entity_type = 'cell' AND context_meta LIKE '% · Row % · %'
                 )",
                [],
            )?;
            purged_fts_cells = tx.execute(
                "DELETE FROM fts_index WHERE entity_type = 'cell' AND context_meta LIKE '% · Row % · %'",
                [],
            )?;
        }

        let purged_vecs = tx.execute(
            "DELETE FROM vec_chunks
             WHERE file_id IN (
                 SELECT id FROM files
                 WHERE extension IN ('json', 'yaml', 'yml', 'toml', 'log', 'lock', 'map', 'css', 'svg', 'xml', 'html', 'htm', 'ini', 'cfg', 'conf', 'sql')
             )",
            [],
        )?;
        tx.execute(
            "UPDATE chunks SET semantic_skip = 1
             WHERE semantic_skip = 0
               AND file_id IN (
                 SELECT id FROM files
                 WHERE extension IN ('json', 'yaml', 'yml', 'toml', 'log', 'lock', 'map', 'css', 'svg', 'xml', 'html', 'htm', 'ini', 'cfg', 'conf', 'sql')
               )",
            [],
        )?;
        let _ = tx.execute(
            "DELETE FROM fts_refs WHERE fts_rowid NOT IN (SELECT rowid FROM fts_index)",
            [],
        );
        tx.commit()?;

        let freelist_pages: i64 = self
            .conn
            .query_row("PRAGMA freelist_count", [], |row| row.get(0))
            .unwrap_or(0);

        if purged_fts_cells > 0 {
            let _ = self
                .conn
                .execute("INSERT INTO fts_index(fts_index) VALUES('optimize')", []);
        }
        if purged_fts_cells >= 1_000 || purged_vecs >= 500 || freelist_pages >= 2_048 {
            let _ = self
                .conn
                .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;");
        } else if purged_cells > 0 || purged_vecs > 0 {
            self.compact_wal_and_shrink();
        }
        Ok((purged_cells + purged_fts_cells, purged_vecs))
    }

    /// Mark an already-stored chunk as non-prose so Stage 2 never re-queues it.
    pub fn mark_chunk_semantic_skip(&self, chunk_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE chunks SET semantic_skip = 1 WHERE id = ?1",
            params![chunk_id],
        )?;
        Ok(())
    }

    /// Store a 384-dimensional normalized embedding inside `vec_chunks`.
    pub fn insert_chunk_embedding(
        &self,
        chunk_id: i64,
        file_id: &str,
        embedding: &[f32],
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO vec_chunks (chunk_id, file_id, embedding) VALUES (?1, ?2, ?3)",
            params![chunk_id, file_id, embedding.as_bytes()],
        )?;
        Ok(())
    }

    /// Count indexed files and most recent modified timestamp.
    pub fn stats(&self) -> Result<(u64, i64)> {
        let (count, latest): (i64, Option<i64>) =
            self.conn
                .query_row("SELECT COUNT(*), MAX(modified_at) FROM files", [], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?;
        Ok((count.max(0) as u64, latest.unwrap_or(0)))
    }

    /// Pin a custom voice/search alias (e.g. `"my PAN card"`, `"Q4 deck"`) to an indexed file.
    pub fn set_file_alias(&self, file_id: &str, alias: &str) -> Result<FileAliasRecord> {
        let clean = alias.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.chars().count() < 2 {
            return Err(crate::FiloError::InvalidArgument(
                "alias must be at least 2 characters".to_string(),
            ));
        }
        let Some(rec) = self.get_file_by_id(file_id)? else {
            return Err(crate::FiloError::InvalidArgument(format!(
                "file not indexed yet: {file_id}"
            )));
        };
        let norm = clean.to_ascii_lowercase();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let id = format!("alias_{}_{}", file_id, norm.replace(' ', "_"));
        self.conn.execute(
            "INSERT INTO file_aliases (id, file_id, alias, alias_norm, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(file_id, alias_norm) DO UPDATE SET
                 alias = excluded.alias,
                 created_at = excluded.created_at",
            params![id, rec.id, clean, norm, now],
        )?;
        Ok(FileAliasRecord {
            id,
            file_id: rec.id,
            alias: clean,
            filename: rec.filename,
            extension: rec.extension,
            uri: rec.uri,
            created_at: now,
        })
    }

    /// Rename an existing custom alias atomically, validating length first.
    pub fn rename_file_alias(
        &self,
        file_id: &str,
        old_alias: &str,
        new_alias: &str,
    ) -> Result<FileAliasRecord> {
        let updated = self.set_file_alias(file_id, new_alias)?;
        let old_norm = old_alias
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        let new_norm = updated.alias.to_ascii_lowercase();
        if old_norm != new_norm {
            let _ = self.remove_file_alias(file_id, old_alias);
        }
        Ok(updated)
    }

    /// Remove a custom alias from a file.
    pub fn remove_file_alias(&self, file_id: &str, alias: &str) -> Result<bool> {
        let norm = alias
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase();
        let affected = self.conn.execute(
            "DELETE FROM file_aliases WHERE file_id = ?1 AND alias_norm = ?2",
            params![file_id, norm],
        )?;
        Ok(affected > 0)
    }

    /// Return all aliases assigned to a specific file ID.
    pub fn aliases_for_file(&self, file_id: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT alias FROM file_aliases WHERE file_id = ?1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![file_id], |row| row.get::<_, String>(0))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// List every saved personal file alias alongside its target file metadata.
    pub fn list_file_aliases(&self) -> Result<Vec<FileAliasRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id, a.file_id, a.alias, f.filename, f.extension, f.uri, a.created_at
             FROM file_aliases a
             JOIN files f ON f.id = a.file_id
             ORDER BY a.created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FileAliasRecord {
                id: row.get(0)?,
                file_id: row.get(1)?,
                alias: row.get(2)?,
                filename: row.get(3)?,
                extension: row.get(4)?,
                uri: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// Silently record `(query_norm -> file_id)` when a user picks a result from a search query.
    pub fn record_query_selection(&self, raw_query: &str, file_id: &str) -> Result<bool> {
        self.record_query_selection_with_skips(raw_query, file_id, &[])
    }

    /// Record chosen selection AND mildly demote higher-ranked results skipped for the same query.
    pub fn record_query_selection_with_skips(
        &self,
        raw_query: &str,
        file_id: &str,
        skipped_top_ids: &[String],
    ) -> Result<bool> {
        let cleaned_tokens: Vec<String> = raw_query
            .split_whitespace()
            .filter(|t| !t.starts_with('/'))
            .map(|t| t.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-'))
            .filter(|t| !t.is_empty())
            .map(|t| t.to_ascii_lowercase())
            .collect();
        let query_norm = cleaned_tokens.join(" ");
        if query_norm.chars().count() < 3 || file_id.trim().is_empty() {
            return Ok(false);
        }
        if self.get_file_by_id(file_id)?.is_none() {
            return Ok(false);
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.conn.execute(
            "INSERT INTO learned_query_aliases (query_norm, file_id, confirm_count, skip_count, last_confirmed_at)
             VALUES (?1, ?2, 1, 0, ?3)
             ON CONFLICT(query_norm, file_id) DO UPDATE SET
                 confirm_count = confirm_count + 1,
                 last_confirmed_at = excluded.last_confirmed_at",
            params![query_norm, file_id, now],
        )?;
        for skipped_id in skipped_top_ids {
            if skipped_id != file_id && !skipped_id.trim().is_empty() {
                let _ = self.conn.execute(
                    "UPDATE learned_query_aliases
                     SET skip_count = skip_count + 1
                     WHERE query_norm = ?1 AND file_id = ?2",
                    params![query_norm, skipped_id],
                );
                if let Ok(Some(skipped_rec)) = self.get_file_by_id(skipped_id) {
                    let skipped_lower = skipped_rec.filename.to_ascii_lowercase();
                    for tok in &cleaned_tokens {
                        if let Ok(mut corr_stmt) = self.conn.prepare(
                            "SELECT target_term FROM voice_corrections WHERE heard_norm = ?1",
                        ) {
                            if let Ok(targets) =
                                corr_stmt.query_map(params![tok], |row| row.get::<_, String>(0))
                            {
                                for target in targets.flatten() {
                                    if skipped_lower.contains(&target) {
                                        let _ = self.conn.execute(
                                            "UPDATE voice_corrections
                                             SET confirm_count = confirm_count - 1
                                             WHERE heard_norm = ?1 AND target_term = ?2",
                                            params![tok, target],
                                        );
                                        let _ = self.conn.execute(
                                            "DELETE FROM voice_corrections WHERE confirm_count <= 0",
                                            [],
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(true)
    }

    fn phonetic_correction_similarity(heard: &str, target: &str) -> f64 {
        let base = strsim::jaro_winkler(heard, target);
        if heard.len() >= 3
            && target.len() >= 4
            && heard.bytes().next() == target.bytes().next()
            && heard.len() * 2 >= target.len()
            && heard.len() <= target.len() + 2
        {
            let mut h_chars = heard.chars().peekable();
            for ch in target.chars() {
                if h_chars.peek() == Some(&ch) {
                    h_chars.next();
                }
            }
            if h_chars.peek().is_none() {
                return base.max(0.78);
            }
        }
        base
    }

    /// Capture local `(heard_token -> target_term)` ASR correction pairs when users pick a file after a voice query.
    pub fn record_voice_correction(
        &self,
        spoken_query: &str,
        resolved_target: &str,
    ) -> Result<usize> {
        let is_stopword = |tok: &str| {
            matches!(
                tok,
                "find"
                    | "open"
                    | "show"
                    | "file"
                    | "files"
                    | "last"
                    | "latest"
                    | "that"
                    | "this"
                    | "with"
                    | "from"
                    | "into"
                    | "make"
                    | "pull"
                    | "send"
                    | "copy"
                    | "drop"
                    | "attach"
                    | "edit"
                    | "edited"
                    | "pdf"
                    | "doc"
                    | "docx"
                    | "xlsx"
                    | "csv"
                    | "png"
                    | "jpg"
                    | "txt"
            )
        };
        let heard_tokens: Vec<String> = spoken_query
            .split(|c: char| !c.is_alphanumeric())
            .map(|t| t.to_ascii_lowercase())
            .filter(|t| t.chars().count() >= 3 && !is_stopword(t))
            .collect();
        let target_tokens: Vec<String> = resolved_target
            .split(|c: char| !c.is_alphanumeric())
            .map(|t| t.to_ascii_lowercase())
            .filter(|t| t.chars().count() >= 3 && !is_stopword(t))
            .collect();
        if heard_tokens.is_empty() || target_tokens.is_empty() {
            return Ok(0);
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let mut saved = 0usize;
        for heard in &heard_tokens {
            if target_tokens.iter().any(|t| t == heard) {
                continue;
            }
            if let Some((best_target, _score)) = target_tokens
                .iter()
                .map(|t| (t, Self::phonetic_correction_similarity(heard, t)))
                .filter(|(_, sc)| *sc >= 0.78)
                .max_by(|a, b| a.1.total_cmp(&b.1))
            {
                self.conn.execute(
                    "INSERT INTO voice_corrections (heard_norm, target_term, confirm_count, last_used_at)
                     VALUES (?1, ?2, 1, ?3)
                     ON CONFLICT(heard_norm, target_term) DO UPDATE SET
                         confirm_count = confirm_count + 1,
                         last_used_at = excluded.last_used_at",
                    params![heard, best_target, now],
                )?;
                saved += 1;
            }
        }
        Ok(saved)
    }

    /// List learned ASR phonetic corrections sorted by confirmation count.
    pub fn list_voice_corrections(&self) -> Result<Vec<(String, String, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT heard_norm, target_term, confirm_count
             FROM voice_corrections
             ORDER BY confirm_count DESC, last_used_at DESC
             LIMIT 48",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    /// Remove one learned ASR phonetic correction pair.
    pub fn remove_voice_correction(&self, heard_norm: &str, target_term: &str) -> Result<bool> {
        let changed = self.conn.execute(
            "DELETE FROM voice_corrections WHERE heard_norm = ?1 AND target_term = ?2",
            params![
                heard_norm.trim().to_ascii_lowercase(),
                target_term.trim().to_ascii_lowercase()
            ],
        )?;
        Ok(changed > 0)
    }

    /// Clear all auto-learned ASR phonetic corrections.
    pub fn clear_voice_corrections(&self) -> Result<usize> {
        let deleted = self.conn.execute("DELETE FROM voice_corrections", [])?;
        Ok(deleted)
    }

    /// List silently learned query-to-file mappings for user inspection or promotion.
    pub fn list_learned_aliases(&self) -> Result<Vec<LearnedQueryAliasRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.query_norm, l.file_id, f.filename, f.extension, f.uri, l.confirm_count, l.skip_count, l.last_confirmed_at
             FROM learned_query_aliases l
             JOIN files f ON f.id = l.file_id
             ORDER BY (l.confirm_count - l.skip_count) DESC, l.last_confirmed_at DESC
             LIMIT 100",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(LearnedQueryAliasRecord {
                query_norm: row.get(0)?,
                file_id: row.get(1)?,
                filename: row.get(2)?,
                extension: row.get(3)?,
                uri: row.get(4)?,
                confirm_count: row.get(5)?,
                skip_count: row.get(6)?,
                last_confirmed_at: row.get(7)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// Remove a silently learned query-to-file mapping.
    pub fn remove_learned_alias(&self, query_norm: &str, file_id: &str) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM learned_query_aliases WHERE query_norm = ?1 AND file_id = ?2",
            params![query_norm.trim().to_ascii_lowercase(), file_id],
        )?;
        Ok(affected > 0)
    }

    /// Export pinned aliases + validated high-confidence learned shortcuts into a portable team pack (never exports sensitive vault paths).
    pub fn export_team_alias_pack(
        &self,
        pack_name: &str,
        custom_blocked_terms: &[String],
    ) -> Result<TeamAliasPack> {
        let aliases = self.list_file_aliases()?;
        let mut entries = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for rec in aliases {
            if crate::guardrails::is_sensitive_path(&rec.uri, &rec.filename, custom_blocked_terms) {
                continue;
            }
            let key = format!(
                "{}::{}",
                rec.alias.to_ascii_lowercase(),
                rec.filename.to_ascii_lowercase()
            );
            if !seen.insert(key) {
                continue;
            }
            let folder_hint = Path::new(&rec.uri)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(ToString::to_string);
            entries.push(TeamAliasEntry {
                alias: rec.alias,
                filename_hint: rec.filename,
                folder_hint,
            });
        }
        if let Ok(learned) = self.list_learned_aliases() {
            for rec in learned.into_iter().take(24) {
                if (rec.confirm_count - rec.skip_count) < 2 {
                    continue;
                }
                if crate::guardrails::is_sensitive_path(
                    &rec.uri,
                    &rec.filename,
                    custom_blocked_terms,
                ) {
                    continue;
                }
                let key = format!(
                    "{}::{}",
                    rec.query_norm.to_ascii_lowercase(),
                    rec.filename.to_ascii_lowercase()
                );
                if !seen.insert(key) {
                    continue;
                }
                let folder_hint = Path::new(&rec.uri)
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(ToString::to_string);
                entries.push(TeamAliasEntry {
                    alias: rec.query_norm,
                    filename_hint: rec.filename,
                    folder_hint,
                });
            }
        }
        let created_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Ok(TeamAliasPack {
            version: 1,
            pack_name: if pack_name.trim().is_empty() {
                "Shared Team Alias Pack".to_string()
            } else {
                pack_name.trim().to_string()
            },
            created_at,
            entries,
        })
    }

    /// Import a portable team alias pack by matching indexed local files cleanly (skipping sensitive paths).
    pub fn import_team_alias_pack(
        &self,
        pack: &TeamAliasPack,
        custom_blocked_terms: &[String],
    ) -> Result<TeamAliasImportReport> {
        let mut imported = 0usize;
        let mut unmatched = Vec::new();
        let mut skipped_sensitive = 0usize;

        let mut stmt = self.conn.prepare(
            "SELECT id, uri, filename FROM files WHERE LOWER(filename) = LOWER(?1) ORDER BY modified_at DESC",
        )?;

        for entry in &pack.entries {
            if crate::guardrails::is_sensitive_path(
                entry.folder_hint.as_deref().unwrap_or(""),
                &entry.filename_hint,
                custom_blocked_terms,
            ) {
                skipped_sensitive += 1;
                continue;
            }
            let mapped = stmt.query_map(params![entry.filename_hint], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })?;
            let mut candidates: Vec<(String, String, String)> = Vec::new();
            for (id, uri, fname) in mapped.flatten() {
                if !crate::guardrails::is_sensitive_path(&uri, &fname, custom_blocked_terms) {
                    candidates.push((id, uri, fname));
                }
            }

            let picked_id = if let Some(ref folder) = entry.folder_hint {
                let needle = folder.to_ascii_lowercase();
                candidates
                    .iter()
                    .find(|(_, uri, _)| uri.to_ascii_lowercase().contains(&needle))
                    .or_else(|| candidates.first())
                    .map(|(id, _, _)| id.clone())
            } else {
                candidates.first().map(|(id, _, _)| id.clone())
            };

            if let Some(fid) = picked_id {
                if self.set_file_alias(&fid, &entry.alias).is_ok() {
                    imported += 1;
                }
            } else {
                unmatched.push(format!("{} -> {}", entry.alias, entry.filename_hint));
            }
        }

        Ok(TeamAliasImportReport {
            imported,
            unmatched,
            skipped_sensitive,
        })
    }

    /// Record a user selection/copy/drag event to improve frecency ranking.
    pub fn record_file_selection(&self, file_id: &str) -> Result<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.record_file_selection_at(file_id, now)
    }

    /// Deterministic timestamp-injectable version of [`Database::record_file_selection`].
    pub fn record_file_selection_at(&self, file_id: &str, now_unix: i64) -> Result<()> {
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM files WHERE id = ?1",
                params![file_id],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return Ok(());
        }
        self.conn.execute(
            "INSERT INTO file_usage (file_id, select_count, last_selected_at)
             VALUES (?1, 1, ?2)
             ON CONFLICT(file_id) DO UPDATE SET
                 select_count = file_usage.select_count + 1,
                 last_selected_at = excluded.last_selected_at",
            params![file_id, now_unix],
        )?;
        Ok(())
    }
}

pub fn metadata_kind_label(extension: &str) -> &'static str {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "PDF document",
        "xlsx" | "xls" | "csv" => "Spreadsheet",
        "docx" | "doc" => "Word document",
        "md" | "markdown" | "txt" => "Notes text",
        _ if crate::ocr::is_image_extension(&ext) => "Image screenshot OCR",
        _ => "Document",
    }
}

pub fn humanize_filename(filename: &str) -> String {
    filename
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn semantic_title_summary(filename: &str, extension: &str) -> Option<String> {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "" | "woff2"
            | "woff"
            | "ttf"
            | "otf"
            | "dmg"
            | "pkg"
            | "iso"
            | "zip"
            | "tar"
            | "gz"
            | "dylib"
            | "so"
            | "wasm"
            | "onnx"
            | "sqlite"
            | "db"
            | "lock"
            | "log"
            | "json"
            | "yaml"
            | "yml"
            | "toml"
            | "map"
            | "ico"
            | "icns"
            | "o"
            | "a"
            | "pyc"
            | "class"
    ) || crate::ocr::is_image_extension(&ext)
    {
        return None;
    }
    let clean = humanize_filename(filename);
    if clean.chars().filter(|c| c.is_alphabetic()).count() < 4 {
        return None;
    }
    Some(format!("Document title: {clean}"))
}

/// Returns `true` when a chunk contains meaningful natural-language prose or headers
/// suitable for semantic vector search (filtering out raw JSON, config, lockfiles, and logs
/// while keeping them 100% searchable via FTS5, and capping dense source code to lead chunks).
pub fn is_semantic_worthy_chunk_at(chunk_index: usize, extension: &str, content: &str) -> bool {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "json"
            | "yaml"
            | "yml"
            | "toml"
            | "log"
            | "lock"
            | "map"
            | "css"
            | "scss"
            | "svg"
            | "xml"
            | "html"
            | "htm"
            | "ini"
            | "cfg"
            | "conf"
            | "sql"
    ) {
        return false;
    }
    if chunk_index >= 6
        && matches!(
            ext.as_str(),
            "rs" | "py"
                | "ts"
                | "tsx"
                | "js"
                | "jsx"
                | "go"
                | "java"
                | "swift"
                | "c"
                | "cpp"
                | "cc"
                | "h"
                | "hpp"
                | "sh"
                | "zsh"
                | "bash"
        )
    {
        return false;
    }

    let trimmed = content.trim();
    if trimmed.chars().count() < 16 {
        return false;
    }

    let mut alpha_chars = 0usize;
    let mut struct_punct = 0usize;
    for ch in trimmed.chars() {
        if ch.is_alphabetic() {
            alpha_chars += 1;
        } else if matches!(ch, '{' | '}' | '[' | ']' | ';' | '=' | '"') {
            struct_punct += 1;
        }
    }
    if alpha_chars < 10 {
        return false;
    }
    if (trimmed.starts_with('{') || trimmed.starts_with('[')) && struct_punct * 3 > alpha_chars {
        return false;
    }

    let prose_words = trimmed
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| {
            let alphas = tok.chars().filter(|c| c.is_alphabetic()).count();
            alphas >= 3
        })
        .count();
    prose_words >= 2
}

/// Returns `true` when a chunk contains meaningful natural-language prose or headers
/// suitable for semantic vector search (filtering out raw JSON, config, lockfiles, and logs
/// while keeping them 100% searchable via FTS5).
pub fn is_semantic_worthy_chunk(extension: &str, content: &str) -> bool {
    is_semantic_worthy_chunk_at(0, extension, content)
}

/// Helper used for tests and row formatting.
pub fn format_cell_badge(cell: &TabularCell) -> String {
    format!(
        "{} · Row {} · {}: {}",
        cell.sheet_name, cell.row_index, cell.col_header, cell.cell_value
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::TabularCell;

    #[test]
    fn initializes_core_schema_and_fts5() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let tables: Vec<String> = {
            let mut stmt = db
                .conn()
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
                .expect("prepare table query");
            stmt.query_map([], |row| row.get(0))
                .expect("query tables")
                .collect::<std::result::Result<Vec<_>, _>>()
                .expect("collect tables")
        };

        assert!(tables.contains(&"files".to_string()));
        assert!(tables.contains(&"chunks".to_string()));
        assert!(tables.contains(&"tabular_cells".to_string()));
        assert!(tables.contains(&"fts_index".to_string()));
        assert!(tables.contains(&"vec_chunks".to_string()));
    }

    #[test]
    fn upserts_and_deletes_file_and_cells() {
        let mut db = Database::open_in_memory().expect("open db");
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/tmp/ledger.xlsx".to_string(),
            filename: "ledger.xlsx".to_string(),
            extension: "xlsx".to_string(),
            size_bytes: 1024,
            modified_at: 1_700_000_000,
            content_hash: Some("abc".to_string()),
            local_cache_path: None,
        };
        let doc = ParsedDocument {
            chunks: vec!["Sheet1 columns: Invoice_ID".to_string()],
            tabular_cells: vec![TabularCell {
                sheet_name: "Sheet1".to_string(),
                row_index: 412,
                col_header: "Invoice_ID".to_string(),
                cell_value: "8849".to_string(),
            }],
            warnings: vec![],
        };

        let id = db.upsert_indexed_file(&meta, &doc).expect("upsert");
        assert!(!db
            .needs_reindex(&meta.uri, meta.modified_at, meta.size_bytes)
            .expect("needs reindex"));
        assert!(db.get_file_by_id(&id).expect("get file").is_some());
        assert!(db.delete_by_uri(&meta.uri).expect("delete"));
        assert!(db.get_file_by_id(&id).expect("get deleted").is_none());
    }

    #[test]
    fn stores_and_queries_384d_vectors_in_sqlite_vec() {
        let mut db = Database::open_in_memory().expect("open db");
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/tmp/vendor_agreement.pdf".to_string(),
            filename: "vendor_agreement.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_000,
            content_hash: None,
            local_cache_path: None,
        };
        let doc = ParsedDocument {
            chunks: vec!["Master services agreement with Northwind".to_string()],
            tabular_cells: vec![],
            warnings: vec![],
        };
        db.upsert_indexed_file(&meta, &doc).expect("upsert");

        let pending = db.unembedded_chunks(10).expect("unembedded");
        assert_eq!(pending.len(), 1);
        let (chunk_id, file_id, _) = &pending[0];

        let mut emb = vec![0.0_f32; 384];
        emb[0] = 1.0;
        db.insert_chunk_embedding(*chunk_id, file_id, &emb)
            .expect("insert embedding");

        let matched_file: String = db
            .conn()
            .query_row(
                "SELECT file_id FROM vec_chunks WHERE embedding MATCH ?1 AND k = 1",
                [emb.as_bytes()],
                |row| row.get(0),
            )
            .expect("query vec_chunks");
        assert_eq!(&matched_file, file_id);
        assert!(db.unembedded_chunks(10).expect("none left").is_empty());
    }

    #[test]
    fn cleanup_legacy_bloat_removes_json_vectors_and_tabular_cells() {
        let mut db = Database::open_in_memory().expect("open db");
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/tmp/response.json".to_string(),
            filename: "response.json".to_string(),
            extension: "json".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_000,
            content_hash: None,
            local_cache_path: None,
        };
        let doc = ParsedDocument {
            chunks: vec![r#"{"status":"ok","items":["alpha","beta"]}"#.to_string()],
            tabular_cells: vec![],
            warnings: vec![],
        };
        let fid = db.upsert_indexed_file(&meta, &doc).expect("upsert");
        assert!(db.unembedded_chunks(10).expect("skipped").is_empty());

        // Simulate legacy polluted vec_chunks + tabular_cells rows from prior indexers
        let chunk_id: i64 = db
            .conn()
            .query_row("SELECT id FROM chunks WHERE file_id = ?1", [&fid], |r| {
                r.get(0)
            })
            .unwrap();
        let emb = vec![0.1_f32; 384];
        db.insert_chunk_embedding(chunk_id, &fid, &emb).unwrap();
        db.conn()
            .execute(
                "INSERT INTO tabular_cells (file_id, sheet_name, row_index, col_header, cell_value) VALUES (?1, 'S1', 1, 'C1', 'V1')",
                [&fid],
            )
            .unwrap();
        db.conn()
            .execute(
                "INSERT INTO fts_index (file_id, entity_type, context_meta, searchable_text) VALUES (?1, 'cell', 'S1 · Row 1 · C1: V1', 'V1')",
                [&fid],
            )
            .unwrap();

        let (purged_cells, purged_vecs) = db.cleanup_legacy_bloat().expect("cleanup");
        assert_eq!(purged_cells, 2);
        assert_eq!(purged_vecs, 1);
    }

    #[test]
    fn manages_file_aliases_and_selection_usage() {
        let mut db = Database::open_in_memory().expect("open db");
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/tmp/scan_001.pdf".to_string(),
            filename: "scan_001.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 1024,
            modified_at: 1_797_000_000,
            content_hash: None,
            local_cache_path: None,
        };
        let fid = db
            .upsert_indexed_file(&meta, &ParsedDocument::default())
            .expect("upsert");

        let rec = db.set_file_alias(&fid, "my PAN card").expect("set alias");
        assert_eq!(rec.alias, "my PAN card");
        assert_eq!(db.aliases_for_file(&fid).unwrap(), vec!["my PAN card"]);
        assert_eq!(db.list_file_aliases().unwrap().len(), 1);
        assert_eq!(
            db.get_file_by_uri("/tmp/scan_001.pdf").unwrap().unwrap().id,
            fid
        );

        let renamed = db
            .rename_file_alias(&fid, "my PAN card", "tax identity card")
            .expect("rename alias");
        assert_eq!(renamed.alias, "tax identity card");
        assert_eq!(
            db.aliases_for_file(&fid).unwrap(),
            vec!["tax identity card"]
        );

        db.record_file_selection_at(&fid, 1_797_000_500).unwrap();
        let count: i64 = db
            .conn()
            .query_row(
                "SELECT select_count FROM file_usage WHERE file_id = ?1",
                [&fid],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);

        assert!(db.remove_file_alias(&fid, "TAX IDENTITY CARD").unwrap());
        assert!(db.list_file_aliases().unwrap().is_empty());
    }

    #[test]
    fn learns_voice_corrections_demotes_skipped_hits_and_exports_learned_team_pack() {
        let mut db = Database::open_in_memory().expect("open db");
        let meta_a = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Docs/Wrong_Guess.pdf".to_string(),
            filename: "Wrong_Guess.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 512,
            modified_at: 1_797_000_000,
            content_hash: None,
            local_cache_path: None,
        };
        let meta_b = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Docs/Guardrails_Playbook.md".to_string(),
            filename: "Guardrails_Playbook.md".to_string(),
            extension: "md".to_string(),
            size_bytes: 512,
            modified_at: 1_797_000_100,
            content_hash: None,
            local_cache_path: None,
        };
        let fid_a = db
            .upsert_indexed_file(&meta_a, &ParsedDocument::default())
            .unwrap();
        let fid_b = db
            .upsert_indexed_file(&meta_b, &ParsedDocument::default())
            .unwrap();

        assert!(db
            .record_query_selection("security playbook", &fid_a)
            .unwrap());
        for _ in 0..3 {
            assert!(db
                .record_query_selection_with_skips(
                    "security playbook",
                    &fid_b,
                    std::slice::from_ref(&fid_a)
                )
                .unwrap());
        }
        let learned = db.list_learned_aliases().unwrap();
        let a_row = learned.iter().find(|r| r.file_id == fid_a).unwrap();
        assert!(a_row.skip_count >= 3);

        let pack = db.export_team_alias_pack("Security Team", &[]).unwrap();
        assert!(
            pack.entries
                .iter()
                .any(|e| e.alias == "security playbook"
                    && e.filename_hint == "Guardrails_Playbook.md")
        );

        let saved = db
            .record_voice_correction("guardrale playbook", "Guardrails_Playbook.md")
            .unwrap();
        assert!(saved >= 1);
        assert_eq!(
            db.record_voice_correction("find last pdf", "Guardrails_Playbook.md")
                .unwrap(),
            0
        );
        let corrections = db.list_voice_corrections().unwrap();
        assert!(corrections
            .iter()
            .any(|(h, t, _)| h == "guardrale" && t == "guardrails"));
        assert!(db
            .remove_voice_correction("guardrale", "guardrails")
            .unwrap());
        assert!(db.list_voice_corrections().unwrap().is_empty());
    }
}
