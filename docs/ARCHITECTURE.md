# Technical Engineering Architecture & Tech Stack

## 1. Architectural Principles
1. **Zero-Network Core:** All file watching, parsing, speech-to-text, embeddings, and search run 100% locally. No file bytes leave the user's machine.
2. **Engine / UI Decoupling:** All indexing, search, and MCP logic lives in a standalone Rust crate (`/crates/core`). The Tauri desktop overlay (`/desktop`) is strictly a thin UI shell. This makes the engine crash-resistant and trivially ingestible by AI labs (OpenAI/Anthropic).
3. **Sub-200ms Reflex Budget:** Pre-warmed hidden window (`< 30ms`), SQLite FTS5 (`< 2ms`), `sqlite-vec` (`< 25ms`), and local Moonshine V2 Streaming ONNX ASR (`< 150ms`). Option A memory strategy keeps FTS5 + hidden window `< 50MB` idle by lazy-loading embedding/ASR ONNX sessions and unloading after a `90s` idle TTL.
4. **Root Folder = Landing Page:** The repository root serves the static Vite + React + TypeScript + Tailwind product landing page so it shares exact design tokens and overlay UI components with `/desktop` while keeping Rust and Tauri workspaces cleanly isolated.
5. **macOS-First Verification:** Target macOS-first execution (`Option+Space`, `NSDraggingSession`, `acceptFirstMouse`); keep Windows platform traits cleanly stubbed behind `#[cfg(target_os = "windows")]` guards.

---

## 2. Repository Structure (Monorepo)

```text
/                                 # ROOT: Product Landing Page (Vite + React + TS + Tailwind)
├── index.html
├── src/                          # Landing page components, interactive overlay demo, download links
├── package.json                  # Root web scripts (dev, build, preview, lint)
├── docs/                         # PRD.md, ROADMAP.md, ARCHITECTURE.md, DESIGN_SYSTEM.md, CONTRACTS.md, VERIFICATION.md
├── crates/
│   └── core/                     # Standalone Rust Engine (Zero UI dependencies)
│       ├── Cargo.toml
│       └── src/
│           ├── db/               # SQLite connection pool, migrations, FTS5 + sqlite-vec
│           ├── indexer/          # File watcher (notify), ignore rules, size/row caps, async worker queue
│           ├── parsers/          # calamine (Excel/CSV), pdfium-render (PDF), docx-rs, TXT/MD
│           ├── search/           # Hybrid BM25 + Vector search with RRF fusion
│           ├── voice/            # Local ONNX ASR (Moonshine V2 Streaming) + 90s idle TTL
│           ├── mcp/              # Local MCP Server (`filo --mcp` stdio + opt-in 127.0.0.1)
│           ├── platform.rs       # OS abstraction traits (macOS-first, Windows cfg stubs)
│           └── entitlements.rs   # Offline license / feature-flag interface
└── desktop/                      # Tauri v2 Desktop App (Thin UI Shell)
    ├── src/                      # Lightweight React + TypeScript overlay UI
    └── src-tauri/                # Tauri v2 Rust bridge (hotkey, drag-out, IPC commands)
```

---

## 3. High-Level System Architecture

```text
 [Global Hotkey: Option+Space]
               │
               ▼
 ┌─────────────────────────────────────────────────────────┐
 │  Tauri v2 Pre-Warmed Overlay (React/TS, <30ms wake)     │
 │  • Type Input  ──────────┐                              │
 │  • Voice Input (Mic) ──► Local ONNX ASR (<150ms)        │
 │  • Result Cards ───────► Native OS Drag-Out (NSDrag/OLE)│
 └──────────────────────────┬──────────────────────────────┘
                            │ Local IPC (Zero Network)
                            ▼
 ┌─────────────────────────────────────────────────────────┐
 │  crates/core (Background Rust Engine)                   │
 │  ├── Hybrid Search: SQLite FTS5 (<2ms) + sqlite-vec     │
 │  ├── Reciprocal Rank Fusion (RRF) Ranker                │
 │  ├── Async Indexer: notify watcher + calamine/PDF/DOCX  │
 │  └── Local MCP Server ◄──► Claude Desktop / AI Agents   │
 └──────────────────────────┬──────────────────────────────┘
                            │
                            ▼
 ┌─────────────────────────────────────────────────────────┐
 │  Local SQLite DB (WAL Mode) + Unified FileSource Schema │
 │  [local]  [gdrive (v2)]  [onedrive (v2)]                │
 └─────────────────────────────────────────────────────────┘
```

---

## 4. Tech Stack

| Layer | Technology | Rationale |
| :--- | :--- | :--- |
| **Landing Page (Root)** | **Vite + React + TypeScript + Tailwind CSS** | Shares exact design tokens & overlay UI components with `/desktop`, sub-second static build. |
| **Desktop Shell** | **Tauri v2 (Rust) + React/TS** | `< 50MB` idle RAM (vs. Electron's ~200MB+), native OS hooks, fast startup. |
| **Native Drag-and-Drop** | **`tauri-plugin-drag` / `tauri-plugin-dragout`** | Emits real OS file handles (`NSDraggingSession` on macOS; `IDataObject` stubbed for Windows) accepted by Chrome, Slack, Gmail, and Notion. |
| **Local Voice (ASR)** | **Moonshine V2 Streaming (`moonshine-small-streaming-en`, MIT)** via `ort` | Tiny footprint, low-latency live partials on CPU, avoids Whisper's silence-hallucination bug. Lazy-loaded with 90s idle TTL. |
| **Database & Search** | **SQLite (`rusqlite`, WAL mode) + `FTS5` + `sqlite-vec`** | Single-file zero-config DB; `< 2ms` exact/cell lookup + `< 25ms` vector search. |
| **Local Embeddings** | **`fastembed-rs` (`bge-small-en-v1.5`, quantized)** | Runs locally on CPU via ONNX; lazy-loaded on wake/indexing and unloaded after `90s` idle TTL. |
| **File & Excel Parsers** | **`calamine` (Excel/CSV), `pdfium-render` (`libpdfium.dylib`), `docx-rs`** | Reliable extraction on real-world/malformed PDFs and fast 50k-row spreadsheet parsing without Python/Node overhead. |
| **File Watching** | **`notify` crate** (macOS `FSEvents`; Windows `ReadDirectoryChangesW` stubbed) | OS-native event hooks with debouncing so edits re-index incrementally. |
| **Agent Integration** | **Local MCP Server (`filo --mcp` `stdio` + opt-in `127.0.0.1`)** | Standardizes local file retrieval for Claude Desktop, Cursor, OpenAI agents, and IDEs. |

---

## 5. SQLite Database Schema (Unified Local + Cloud Ready)

Enable `PRAGMA journal_mode = WAL;` and `PRAGMA synchronous = NORMAL;` for concurrent reads during background indexing.

```sql
-- 1. Unified File Registry (Ready for v2 Google Drive / OneDrive)
CREATE TABLE files (
    id TEXT PRIMARY KEY,
    source_type TEXT NOT NULL DEFAULT 'local', -- 'local' | 'gdrive' | 'onedrive'
    external_id TEXT,                          -- NULL for local; Drive/Graph ID for cloud
    uri TEXT NOT NULL UNIQUE,                  -- Absolute local path or cloud URI
    filename TEXT NOT NULL,
    extension TEXT,
    size_bytes INTEGER,
    modified_at INTEGER NOT NULL,
    content_hash TEXT,                         -- Skip re-indexing unchanged files
    local_cache_path TEXT                      -- Populated on-the-fly for cloud drag-out
);

-- 2. Text Chunks (PDF, DOCX, TXT, MD)
CREATE TABLE chunks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    chunk_index INTEGER NOT NULL,
    content TEXT NOT NULL
);

-- 3. Tabular Cells (Excel / CSV — Relational Context Preserved)
CREATE TABLE tabular_cells (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_id TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    sheet_name TEXT NOT NULL,
    row_index INTEGER NOT NULL,
    col_header TEXT NOT NULL,
    cell_value TEXT NOT NULL
);

-- 4. FTS5 Virtual Table (Sub-2ms Exact Filename, Content & Excel Cell Search)
CREATE VIRTUAL TABLE fts_index USING fts5(
    file_id UNINDEXED,
    entity_type UNINDEXED, -- 'filename' | 'chunk' | 'cell'
    context_meta,          -- e.g., 'Sheet1 | Invoice_ID | Row 412'
    searchable_text,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- 5. Vector Table (sqlite-vec for Semantic Meaning Search)
CREATE VIRTUAL TABLE vec_chunks USING vec0(
    chunk_id INTEGER PRIMARY KEY,
    file_id TEXT,
    embedding float[384]   -- Matches bge-small-en-v1.5 dimensions
);
```

---

## 6. Core Data Flows & Engineering Best Practices

### 6.1 Hybrid Search with Reciprocal Rank Fusion (RRF)
1. Run `fts_index` query (BM25) for exact filename, ID, and Excel cell hits (`< 2ms`).
2. In parallel, embed the query string and query `vec_chunks` for top-20 semantic matches (`< 25ms`).
3. Fuse both ranked lists using RRF: `score = 1 / (60 + rank_fts) + 1 / (60 + rank_vec)`, with a deterministic boost for exact filename and exact Excel cell matches.

### 6.2 Excel / Tabular Ingestion Strategy
- Never flatten spreadsheets into raw prose blobs.
- `calamine` iterates rows and emits `[sheet_name | col_header | row_index]` + `cell_value` into `tabular_cells` and `fts_index`.
- Only high-level sheet summaries/headers are embedded into `vec_chunks`, keeping vector index size tiny while exact cell lookup stays `< 2ms`.

### 6.3 Native Drag-and-Drop Out & Cloud Materialization (v2)
- **Local Files:** Pass the verified `uri` directly to `tauri-plugin-drag` / `NSDraggingSession`. Set `acceptFirstMouse: true` on the overlay window.
- **Cloud Files (v2):** Because Chromium browsers reject macOS file promises, hovering or initiating a drag on a `gdrive`/`onedrive` result immediately downloads/exports the file into `/tmp/<app-cache>/` (e.g., Google Sheet → `.xlsx`) and hands that real local temp file path to the OS drag session.

### 6.4 Process Isolation, Resource Limits & Security
- **Two-Stage Indexing Queue & Safe Caps:** Stage 1 indexes filenames and FTS5 text immediately (app is usable in seconds, returning `< 2ms` FTS5 matches while embeddings warm up). Stage 2 computes vector embeddings on a throttled background thread (capped at 1–2 CPU cores) so laptops stay cool. Files `> 50MB` skip content extraction and spreadsheets cap cell indexing at `50,000` rows per file, while still indexing filenames/metadata.
- **Option A Idle RAM & ONNX Lifecycle:** ONNX models (`moonshine-small-streaming-en` and `bge-small-en-v1.5`) download once during onboarding (with progress UI) to keep the `.dmg` small, execute 100% offline afterward, lazy-load on wake/indexing, and unload after a `90s` idle TTL to hold idle RAM `< 50MB`.
- **Read-Only Guarantee:** Open all user files strictly with read-only flags (`File::open`).
- **Secrets & Tokens (v2):** Store OAuth PKCE tokens exclusively in macOS Keychain / Windows Credential Manager (`keyring` crate). Never store tokens in SQLite or plaintext files.
- **MCP Security:** Primary access via `filo --mcp` over `stdio`; optional `127.0.0.1` listener inside the tray settings is off by default and unreachable from the network.