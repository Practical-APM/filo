# CONTRACTS.md — SQLite DDL, Tauri IPC & Local MCP Schemas

This document is the single source of truth for data structures shared between `filo-core` (Rust), `desktop` (React/TypeScript), and external AI agents (MCP).

---

## 1. SQLite Database Schema (`filo.db`)

Initialize every connection with:
```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
```

### Core Tables
```sql
-- Unified local + future cloud file registry
CREATE TABLE IF NOT EXISTS files (
    id TEXT PRIMARY KEY,                         -- UUIDv7
    source_type TEXT NOT NULL DEFAULT 'local',   -- 'local' | 'gdrive' | 'onedrive'
    external_id TEXT,                            -- NULL for local; Drive/Graph ID for v2
    uri TEXT NOT NULL UNIQUE,                    -- Absolute path or cloud URI
    filename TEXT NOT NULL,
    extension TEXT NOT NULL DEFAULT '',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    modified_at INTEGER NOT NULL,                -- Unix timestamp (seconds)
    content_hash TEXT,                           -- BLAKE3 hash to skip unchanged files
    local_cache_path TEXT                        -- Temp path for v2 cloud drag-out
);

CREATE INDEX IF NOT EXISTS idx_files_source ON files(source_type);
CREATE INDEX IF NOT EXISTS idx_files_modified ON files(modified_at DESC);

-- Unstructured text chunks (PDF, DOCX, TXT, MD)
CREATE TABLE IF NOT EXISTS chunks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    chunk_index INTEGER NOT NULL,
    content TEXT NOT NULL
);

-- Structured spreadsheet cells (XLSX, XLS, CSV)
CREATE TABLE IF NOT EXISTS tabular_cells (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    sheet_name TEXT NOT NULL,
    row_index INTEGER NOT NULL,
    col_header TEXT NOT NULL,
    cell_value TEXT NOT NULL
);

-- Exact & BM25 search virtual table (<2ms)
CREATE VIRTUAL TABLE IF NOT EXISTS fts_index USING fts5(
    file_id UNINDEXED,
    entity_type UNINDEXED,   -- 'filename' | 'chunk' | 'cell'
    context_meta,            -- e.g., 'Sheet1 | Invoice_ID | Row 412'
    searchable_text,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- Semantic vector table (sqlite-vec, 384 dims for bge-small-en-v1.5)
CREATE VIRTUAL TABLE IF NOT EXISTS vec_chunks USING vec0(
    chunk_id INTEGER PRIMARY KEY,
    file_id TEXT,
    embedding float[384]
);
```

### Hybrid RRF Ranking Formula
Combine `fts_index` (top 30) and `vec_chunks` (top 30) in Rust:
- `rrf_score = (1.0 / (60.0 + fts_rank)) + (1.0 / (60.0 + vec_rank))`
- Apply deterministic boost: `+0.05` for exact filename substring match; `+0.08` for exact `tabular_cells` match.

---

## 2. Tauri IPC Commands (Rust ↔ TypeScript)

### Shared TypeScript Types (`desktop/src/types/ipc.ts`)
```ts
export type SearchMode = 'hybrid' | 'exact' | 'semantic';
export type SourceType = 'local' | 'gdrive' | 'onedrive';

export interface SearchResult {
  fileId: string;
  filename: string;
  extension: string;
  uri: string;
  sourceType: SourceType;
  matchType: 'filename' | 'chunk' | 'cell' | 'semantic';
  snippet: string;          // e.g. "Sheet1 · Row 412 · Invoice_ID: 8849"
  modifiedAt: number;
  score: number;
}

export interface IndexStatus {
  totalFiles: number;
  indexedFiles: number;
  isIndexing: boolean;
  lastUpdated: number;
}
```

### IPC Command Signatures
| Command | Input Payload | Return Payload | Notes |
| :--- | :--- | :--- | :--- |
| `search_files` | `{ query: string, mode?: SearchMode, limit?: number }` | `SearchResult[]` | Target `< 25ms` total roundtrip |
| `start_voice_capture` | `{}` | `void` | Streams `voice:partial` and `voice:final` events to UI |
| `stop_voice_capture` | `{}` | `{ transcript: string }` | Stops mic & finalizes local ONNX ASR |
| `start_drag_out` | `{ fileId: string }` | `void` | Resolves real path & triggers `tauri-plugin-drag` |
| `copy_file_to_clipboard` | `{ fileId: string }` | `void` | Copies OS file handle to clipboard & hides window |
| `get_index_status` | `{}` | `IndexStatus` | Non-blocking read of background indexer state |
| `dismiss_overlay` | `{}` | `void` | Hides pre-warmed window (never destroys it) |

---

## 3. Local MCP Server Tool Schemas (Opt-In)

Exposed over `stdio` (or `127.0.0.1`) for Claude Desktop, OpenAI desktop agents, and IDEs.

### Tool 1: `search_local_files`
```json
{
  "name": "search_local_files",
  "description": "Search local files by filename, exact spreadsheet cell value, or semantic meaning.",
  "inputSchema": {
    "type": "object",
    "properties": {
      "query": { "type": "string", "description": "Natural language query, filename, or exact ID/cell value." },
      "mode": { "type": "string", "enum": ["hybrid", "exact", "semantic"], "default": "hybrid" },
      "limit": { "type": "integer", "minimum": 1, "maximum": 20, "default": 5 }
    },
    "required": ["query"]
  }
}
```

### Tool 2: `get_file_handle`
```json
{
  "name": "get_file_handle",
  "description": "Return the verified, read-only local path and metadata for a file ID returned by search_local_files.",
  "inputSchema": {
    "type": "object",
    "properties": {
      "file_id": { "type": "string" }
    },
    "required": ["file_id"]
  }
}
```