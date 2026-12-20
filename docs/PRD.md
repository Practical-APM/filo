# Product Requirements Document (PRD)

## 1. Product Summary
A lightweight, 100% local desktop utility that lets users press one global hotkey, find any file on their computer by typing or speaking, and drag-and-drop it straight into any open browser tab or app in under 3 seconds.

## 2. The Problem
Attaching or referencing a local file today takes ~30 seconds of broken focus: leaving the browser, opening Finder/File Explorer, hunting through nested folders, guessing vague filenames (`final_v3.pdf`, `IMG_8492.png`), or clicking through clunky OS upload dialogs.

## 3. The Core User Loop
1. **Wake:** Press a single global hotkey (default: `Option+Space` on macOS, remappable from the menu bar tray settings; `Alt+Space` stubbed for Windows) from any app.
2. **Search (Dual Input):**
   - **Type:** Start typing immediately for exact filenames, IDs, or spreadsheet cell values.
   - **Voice:** Hold or tap `Tab` while the overlay is focused (default, zero extra OS permissions; optional `Fn` if Accessibility/Input Monitoring permissions are granted) or click the mic button and speak naturally (e.g., *"the signed vendor contract from last month"* or *"invoice 8849"*).
3. **Grab & Drop:** Drag the matching file card directly from the overlay into Chrome, Slack, Gmail, Notion, WhatsApp Web, ChatGPT, or Claude—or press `Enter` to copy the file to the clipboard.
4. **Dismiss:** The overlay disappears automatically on drop, `Esc`, or focus loss. It never stays floating on screen.

## 4. Functional Requirements (v1 MVP)

### 4.1 Global Hotkey & Overlay UI
- Pre-warmed, borderless modal centered on the active monitor.
- Never persists as an always-on-top floating bar or dock clutter.
- Supports `acceptFirstMouse: true` so users can drag a result on the first click without clicking once to focus the window.

### 4.2 Dual-Mode Input (Type + Voice)
- Typing filters results live on every keystroke.
- Voice runs 100% locally on-device (zero cloud audio APIs) and streams transcription straight into the search bar.

### 4.3 Hybrid Local Search Engine
- **Exact Match:** Instant lookup by filename, file path, document ID, and exact keywords.
- **Semantic Match:** Understands plain-English intent when the user forgets the filename.
- **Tabular / Excel Cell Lookup:** Parses `.xlsx`, `.xls`, and `.csv` files while preserving `[SheetName, ColumnHeader, CellValue, RowIndex]`. Searching any unique cell value in a 1,000-row × 20-column spreadsheet must return the exact file and matching row context in milliseconds.
- **Supported v1 File Types:** `.pdf`, `.docx`, `.txt`, `.md`, `.xlsx`, `.xls`, `.csv` (files `> 50MB` skip content extraction and spreadsheets cap cell indexing at `50,000` rows per file, while still indexing filenames/metadata), plus filename-only indexing for all other file types.

### 4.4 Native OS Drag-and-Drop Out
- Dragging a result card initiates a native OS file drag session (`NSDraggingSession` on macOS, `IDataObject` on Windows) passing a real local file handle so web browsers and desktop apps accept it as a file upload.
- Strictly read-only: the app never modifies, renames, or moves user files.

### 4.5 Zero-Friction Onboarding & Privacy
- No account creation, no login wall, no cloud sync required.
- One-time ONNX model download during first-launch onboarding (with progress indicator) to keep the `.dmg` compact, followed by 100% offline execution.
- Auto-indexes `Desktop`, `Documents`, and `Downloads` on first launch while ignoring system/dev junk (`node_modules`, `.git`, `.DS_Store`, `target/`, `build/`).
- 100% offline capable after onboarding. Zero file contents, filenames, or voice data leave the machine.

### 4.6 Built-In Local MCP Server (AI Lab Readiness)
- Primary integration via `filo --mcp` over `stdio` for Claude Desktop, Cursor, OpenAI desktop agents, or IDEs, plus an opt-in (off-by-default) `127.0.0.1` listener toggle in tray settings.
- Exposes two deterministic tools:
  - `search_local_files(query, mode, limit)`
  - `get_file_handle(file_id)`

### 4.7 Product Landing Page (Root Folder)
- The repository root houses the fast, static product landing page showcasing the 3-second workflow, privacy guarantee, and download links (`.dmg` / `.exe`).

## 5. In Scope vs. Out of Scope (v1)

| In Scope (v1) | Out of Scope (v1) |
| :--- | :--- |
| Global hotkey + pre-warmed centered modal | Always-on-top floating widgets or sidebars |
| Typing + local on-device voice search | Cloud speech-to-text APIs |
| Local indexing (PDF, DOCX, TXT/MD, XLSX/CSV) | OCR on images/screenshots or video/audio indexing |
| Hybrid exact + semantic search | AI chat sidebar, summarization, or file rewriting |
| Native OS drag-and-drop out + clipboard copy | Auto-renaming or modifying user files |
| Opt-in local MCP server | User accounts, paywalls, or team workspaces |
| Unified DB schema ready for cloud drives | Live Google Drive / OneDrive sync (deferred to v2) |

## 6. Non-Functional Requirements (Performance & Reliability)
- **Overlay Wake Latency:** `< 30ms` from hotkey press to visible input.
- **Exact / Excel Cell Search Latency:** `< 2ms` (SQLite FTS5).
- **Semantic Search Latency:** `< 25ms` (`sqlite-vec` + RRF).
- **Voice Transcription Latency:** `< 150ms` end-to-end on CPU.
- **Idle Memory Footprint:** `< 50MB` RAM (FTS5 + pre-warmed window stay resident; ONNX embedding and ASR sessions lazy-load on wake/indexing and unload after a `90s` idle TTL).
- **Background Indexing:** Runs on low-priority threads; must never freeze the UI or spike fan noise.

## 7. Future-Proofing (v2 Ready)
- **Monetization Hooks:** Local `Entitlements` struct defaults to unlocked in v1; supports offline-signed license keys (Free: local filename/exact/voice/drag; Pro: deep semantic search, Excel cell indexing, OCR, Cloud Drives).
- **Cloud Drive Integration:** Database schema includes `source_type` (`local` | `gdrive` | `onedrive`) so v2 can add metadata-first delta sync and on-the-fly temp-file download during drag-and-drop without rewriting the engine.