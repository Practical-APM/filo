# Development Roadmap

This roadmap is structured for a lean 4-week v1 MVP build followed by v1.5/v2 expansion. Every phase ends with a runnable, testable artifact.

---

## Phase 0: Repository Setup & Landing Page (Days 1–2)
- **Goal:** Establish a clean monorepo with the product landing page at the root folder and decoupled Rust/Tauri workspaces underneath.
- **Deliverables:**
  - Initialize root landing page (Vite + React + TypeScript + Tailwind) with interactive hero overlay simulation (live typing, mock Excel `[Sheet • Row • Col]` matching, simulated voice waveform), 3-second workflow visual, privacy badge, and placeholder GitHub Releases download CTAs.
  - Initialize `/crates/core` (pure Rust indexing, search, and MCP library—zero UI dependencies) with macOS-first platform traits and Windows `cfg` stubs.
  - Initialize `/desktop` (Tauri v2 shell + lightweight React/TypeScript overlay UI) sharing design tokens with root.
  - Configure CI/CD formatting, linting (`clippy`, `eslint`), and macOS build/test scripts.

---

## Phase 1: Hotkey, Pre-Warmed Overlay & Native Drag-and-Drop (Week 1)
- **Goal:** Nail the physical "Wispr Flow" feel before adding any AI or heavy indexing.
- **Deliverables:**
  - Global hotkey listener (`Option+Space`, remappable from tray settings; `Alt+Space` stubbed for Windows) waking a pre-warmed, hidden Tauri window in `< 30ms`.
  - Auto-dismiss on `Esc`, window blur, or successful drop.
  - Mock file list UI with keyboard navigation (`Up`/`Down`, `Enter` to copy file to clipboard).
  - Native OS drag-and-drop out (`tauri-plugin-drag` / `tauri-plugin-dragout`) with `acceptFirstMouse: true`.
- **Exit Criteria:** User can press hotkey, drag a local file card straight into Chrome (Gmail/Claude/Slack) on the first click, and the overlay vanishes cleanly.

---

## Phase 2: Local File Watcher, SQLite FTS5 & Excel Cell Engine (Week 2)
- **Goal:** Make exact filename, text, and 1,000-row Excel cell search instantaneous (`< 2ms`).
- **Deliverables:**
  - Background file watcher (`notify` / `FSEvents`) indexing `Desktop`, `Documents`, and `Downloads` with smart ignore rules (`node_modules`, `.git`, hidden files).
  - SQLite database with unified `FileSource` schema (`local` | `gdrive` | `onedrive`) and `FTS5` virtual tables.
  - Rust-native parsers running on low-priority worker threads:
    - `calamine` for `.xlsx`/`.xls`/`.csv` preserving `[SheetName, ColumnHeader, CellValue, RowIndex]` (capped at `50,000` rows per file).
    - `pdfium-render` (`libpdfium.dylib`) for PDFs and `docx-rs` for Word docs (skipping content extraction on files `> 50MB`, while still indexing filenames/metadata).
  - Live type-to-search connected to the overlay UI.
- **Exit Criteria:** Typing any unique cell value from a 1,000-row × 20-column Excel file surfaces the exact file and matching row snippet in `< 5ms`.

---

## Phase 3: Local Voice Reflex & Semantic Hybrid Search (Week 3)
- **Goal:** Add local on-device voice search and vague-memory semantic recall without hurting speed.
- **Deliverables:**
  - Local on-device ASR integration (**Moonshine V2 Streaming**, `moonshine-small-streaming-en`, MIT) via ONNX Runtime triggered by `Tab` (default) or mic button, with one-time onboarding download and `90s` idle TTL unload.
  - Local embedding pipeline (`fastembed-rs` with quantized `bge-small-en-v1.5`) stored in `sqlite-vec`, lazy-loaded and unloaded after `90s` idle TTL while FTS5 stays resident (`< 2ms`).
  - Hybrid search query combining `FTS5` (BM25) + `sqlite-vec` (cosine similarity) using **Reciprocal Rank Fusion (RRF)**.
  - Incremental background embedding queue so initial app launch is usable immediately via FTS5 while vectors finish indexing quietly.
- **Exit Criteria:** Holding the mic key and saying *"that vendor agreement from last month"* returns the right PDF in `< 200ms` total, 100% offline.

---

## Phase 4: Local MCP, Quick In-Place Actions & Safe Context (Week 4 — Complete)
- **Goal:** Ship local in-place file actions, personal voice aliases, foreground context ranking, sensitive-file guardrails, and plug-and-play MCP integration.
- **Deliverables:**
  - Local MCP server (`filo --mcp` over `stdio` primary integration + opt-in off-by-default `127.0.0.1` tray toggle) exposing 7 read-only tools + folder scope + audit log.
  - **One-Keystroke Confirm & Insert (`Enter` / `Cmd+Enter`)** preview buffer (filename, size, modified date, snippet, target app badge).
  - **100% Local Action Pipelines (`Transform -> Stage` into `/tmp/filo-cache/`):** PDF → DOCX / PNG / Compact PDF, Image Resize / Compress / WebP + EXIF strip, and CSV/Excel matching row slice—strictly read-only on original files.
  - **Personal Voice Dictionary & Frecency Auto-Ranking:** Pin aliases like `"my PAN card"` or `"Q4 deck"` to files and learn from past selections.
  - **Context-Aware Ranking + Sensitive-File Guardrail (ON by default):** Boost files matching the foreground app (`Cursor` vs `Slack`/`Gmail`) and exclude `.ssh`, `Keychain`, `Passwords`, `*credentials*`, `*secret*`, `*seed*`, and custom blocked keywords from both overlay search and MCP tools.
- **Exit Criteria:** Users can find by voice or alias, optionally convert/slice safely into cache, confirm in one glance, and drop straight into their target app in seconds.

---

## Post-MVP Expansion (v1.5 & v2)
- **v1.5 (Visual Recall):** Local on-device OCR (Apple Vision / Windows OCR) for screenshots and scanned PDFs.
- **v2.0 (Cloud Drives):** Google Drive (`changes.list`) and Microsoft OneDrive (`delta`) metadata-first sync using local OAuth PKCE (tokens in OS Keychain) + on-the-fly temp-file materialization when dragging cloud files into browsers.
- **v2.1 (Monetization):** Activate signed offline license keys (Stripe / LemonSqueezy) for Pro tier (semantic content search, Excel indexing, OCR, Cloud Drives).