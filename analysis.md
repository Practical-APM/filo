# Fi/o — Product Manager Phase-by-Phase Analysis

This living document captures product-management findings, user-friction risks, scope tradeoffs, and verification telemetry across every phase of building **Fi/o** (`filo`).

---

## Phase 0 Analysis — Foundation, Monorepo & Interactive Proof-of-Concept

### What Shipped
- Organized specification architecture under `/docs/` and [AGENTS.md](file:///Users/sakar/Filo/AGENTS.md), plus measurable gates in [docs/VERIFICATION.md](file:///Users/sakar/Filo/docs/VERIFICATION.md).
- Pure Rust engine (`filo-core`) cleanly separated from Tauri/UI dependencies, with WAL SQLite + FTS5 schema, `50MB` / `50,000`-row safety caps, RRF scoring, and `#[cfg(target_os = "macos")]` / Windows platform boundaries.
- Root Vite + React + Tailwind landing page with a working interactive overlay simulation (live filtering, `[Sheet · Row · Col]` Excel cell pills, simulated `#D97757` voice waveform, and browser drag-to-drop demo).
- Pre-warmed hidden Tauri v2 shell (`filo-desktop`, `com.filo.app`, `filo` binary).

### PM Findings & Risks Identified Entering Phase 1
1. **The "First-Click Drag" Trap (Critical UX Risk):** On macOS, an unfocused non-activating or newly shown borderless window often swallows the user's first `mousedown` just to focus the window, forcing a second drag attempt. That breaks the `< 3s` reflex promise. In Phase 1, we must verify `acceptFirstMouse: true` at the native `NSView`/WebView level and ensure `NSPanel` / `NSWindow` behavior works across Spaces and fullscreen apps.
2. **Hotkey Collision Risk:** `Option+Space` is occasionally bound by Raycast/Alfred/input-source switchers or types a non-breaking space (`\u{00A0}`) in editors if global shortcut registration fails. Phase 1 must surface clear registration status and tray-based shortcut remapping.
3. **Browser Drop Compatibility:** Chromium/Electron apps (Chrome, Slack, Claude Desktop, Gmail) reject macOS *file promises* from sandboxed/synthetic drag sources; they require real file URLs on `NSPasteboard` (`NSDraggingSession` via `tauri-plugin-drag` or native AppKit).
4. **Onboarding vs. Immediate Utility:** Users who open Fi/o for the first time want it to work immediately. Phase 2's FTS5 exact/filename/Excel search must work out-of-the-box in seconds, even before Phase 3 ONNX models finish downloading.

---

## Phase 1 Analysis — Hotkey, Pre-Warmed Overlay, Tray & Native Drag-Out

### What Shipped
- Pre-warmed hidden borderless overlay (`640×68` expanding dynamically up to `440px`) with `acceptFirstMouse: true` and `ActivationPolicy::Accessory` (zero Dock clutter).
- Multi-monitor active-cursor centering (`center_on_active_monitor`), global hotkey (`Option+Space` default, remappable from the monochrome `Fi/o` menu bar tray), and persisted `settings.json` (`~/Library/Application Support/com.filo.app/settings.json`).
- Native OS drag-out wired via `tauri-plugin-drag` (`2.2.0`) + `start_drag_out` / `finish_drag_out` with a `4px` drag-initiation threshold and `is_dragging` focus-blur guard so macOS does not dismiss the overlay before `NSDraggingSession` starts.
- Real macOS `NSPasteboard` `NSURL` file-handle copy (`copy_file_to_clipboard`) so `Cmd+V` pastes actual files into Slack, Gmail, Chrome, and Finder.

### PM Findings & Risks Identified Entering Phase 2
1. **Focus-Blur vs. OS Drag Race Condition (Mitigated):** A naive `WindowEvent::Focused(false) -> hide()` breaks native OS drag-out on macOS because starting `NSDraggingSession` shifts pointer/focus state. Guarding blur dismissal with `is_dragging` and hiding right after the drag callback resolves this cleanly.
2. **Transparent Window Click-Blocking:** Keeping the overlay fixed at `640×440` when empty would block clicks over the user's underlying browser/app. Resizing the native window between `68px` and `440px` based on visible result count eliminates dead-zone interference.
3. **Live Testing Note:** Automated headless builds verified `clippy`, `tsc`, and `vite build` cleanly; interactive `NSDraggingSession` drop verification into Chrome/Slack requires live GUI session testing on macOS.
4. **Next Bottleneck (Phase 2):** Replacing the quick directory listing with an incremental `FSEvents` + SQLite `FTS5` pipeline must guarantee zero UI thread blocking and `< 2ms` exact/Excel cell lookups even with 1,000+ row spreadsheets.

---

## Phase 2 Analysis — Local Watcher, Parsers, FTS5 & Excel Cell Engine

### What Shipped
- Full `filo-core` Stage 1 indexing pipeline (`Database`, `IndexerHandle`, `parsers`, `search_fts`) backed by dual-connection SQLite WAL mode (`read_db` for non-blocking searches, background `filo-indexer` worker for writes).
- Strictly read-only (`File::open`) parsers for `.xlsx`/`.xls` (`calamine`), `.csv` (`csv`), `.pdf` (`pdfium-render` dynamically bound to bundled `7.7 MB` `libpdfium.dylib`), `.docx` (`zip` + `quick-xml`), and `.txt`/`.md`/plain text.
- Preserved `[SheetName, ColumnHeader, RowIndex, CellValue]` context in `tabular_cells` and `fts_index`, enforcing the `50MB` content cap and `50,000`-row spreadsheet cap while keeping filenames/metadata searchable.
- Incremental `FSEvents` watching via `notify` with `300ms` burst debouncing and `modified_at`/`size_bytes` skip checks.

### PM Findings & Risks Identified Entering Phase 3
1. **MacOS Temp Path Ignore Trap (Caught & Fixed):** Checking hidden `.` components on the *full* path caused files inside `/var/folders/.../.tmpXXXX` (or symlinked hidden roots) to be skipped. Scoping ignore checks strictly to path components *relative to the watched root* resolved this cleanly.
2. **Real-World Spreadsheet Speed Confirmed:** Benchmarking a `1,000 × 20` (`20,000`-cell) workbook in `cargo test -p filo-core` passed the `< 5ms` exit gate cleanly with exact `[Sheet1 · Row 412 · Invoice_ID: 8849]` attribution.
3. **Cold Semantic Latency vs. `< 50MB` Idle RAM (Phase 3 Tension):** Under Option A, unloading ONNX sessions after `90s` idle keeps RAM `< 50MB` when tucked away, meaning the *first* semantic/voice query after idle pays model warm-up (~150–400ms) while FTS5 returns `< 2ms` immediately. The UI must render FTS5 hits instantaneously and stream/refine with semantic matches seamlessly without blocking typing.
4. **Offline Guarantee During Model Setup:** Downloading `bge-small-en-v1.5` and `moonshine-small-streaming-en` once during onboarding (into `~/Library/Application Support/com.filo.app/models/`) avoids bloating the `.dmg` while guaranteeing 100% offline execution thereafter.

---

## Phase 3 Analysis — Local Voice Reflex, `sqlite-vec` & Hybrid RRF Search

### What Shipped
- Registered `sqlite-vec` (`0.1.9`) automatically on every SQLite connection (`vec_chunks` 384-dim virtual table) alongside `EmbeddingEngine` (`Xenova/bge-small-en-v1.5` quantized ONNX) and `search_hybrid` combining FTS5 top-30 + `sqlite-vec` top-30 with RRF (`+0.05` filename substring, `+0.08` exact `tabular_cells`).
- Added throttled Stage 2 background embedding thread (`filo-embedder`) plus a `90s` Option A idle TTL reaper (`filo-onnx-reaper`) that unloads both embedding and ASR ONNX sessions when inactive.
- Implemented `MoonshineAsrEngine` (`Workmind/moonshine-streaming-small-ONNX` quantized encoder + KV-cached merged decoder) and `VoiceCaptureSession` (`cpal` 16 kHz mono capture + linear resampler + energy/length silence gate + `voice:partial`/`voice:final` streaming events).
- Added one-time streaming model downloader (`models.rs`) with atomic `.part` writes and animated 5-bar `#D97757` terracotta waveform in the desktop overlay.

### PM Findings & Risks Identified Entering Phase 4
1. **Silence Hallucination Prevention:** Moonshine needs a minimum energy/duration floor (`>= 150ms` and `RMS >= 0.002`) so quick `Tab` taps in quiet rooms do not inject phantom words into the search bar.
2. **macOS Microphone TCC Requirement (Critical Packaging Catch):** Bundled macOS apps crash or silently fail when opening `cpal` input streams unless `NSMicrophoneUsageDescription` is declared in `Info.plist`. Phase 4 must include `desktop/src-tauri/Info.plist`.
3. **Cold First-Run UX:** Requiring users to wait for ~230 MB of ONNX models before searching would violate the `< 15s` onboarding promise. Allowing users to skip or download in the background while FTS5 works immediately preserves instant time-to-value.
4. **Live Audio / HuggingFace Integration Boundary:** Unit tests verified `sqlite-vec` (`< 25ms`), `48kHz -> 16kHz` resampling, and idle-TTL state transitions cleanly; full end-to-end voice transcription accuracy depends on downloading the ONNX weights during onboarding on a machine with a microphone.

---

## Phase 4 Analysis — Local MCP Server, Onboarding, Packaging & PM Audit

### What Shipped
- Full JSON-RPC 2.0 MCP server in `crates/core/src/mcp/mod.rs` exposing `search_local_files` and `get_file_handle`, wired to both `filo --mcp` over `stdio` (tested directly against the release `Filo.app/Contents/MacOS/filo --mcp` binary) and an off-by-default `127.0.0.1:3791` HTTP JSON-RPC listener toggled from the tray or Setup UI.
- First-launch onboarding & preferences window (`#onboarding`) supporting folder-index visibility, one-time ONNX model download with byte progress (or instant skip to FTS5), global hotkey & voice key remapping, opt-in local reflex timing stats, and 1-click Claude Desktop / Cursor MCP config copy.
- `Entitlements` struct (unlocked by default in v1, offline-license hook ready for v2.1) and macOS `Info.plist` (`NSMicrophoneUsageDescription`).
- Compiled Apple Silicon release bundles: `target/release/bundle/macos/Filo.app` (`55.43 MiB` including `7.7 MB` `libpdfium.dylib`) and `target/release/bundle/dmg/Filo_0.1.0_aarch64.dmg` (`18.72 MiB`).

### PM Findings & Honest MVP Audit
1. **macOS `.app` Naming Constraint Caught Early:** Tauri v2 correctly rejects `/` inside `productName` (`Fi/o.app` would break filesystem paths). Using `Filo` for the bundle/binary (`Filo.app` / `filo`) while keeping `Fi/o` across UI typography and logos preserves brand identity without OS path bugs.
2. **Unsigned Local Build (Distribution Gap):** The generated `.app` and `.dmg` run locally, but public distribution without macOS Gatekeeper warnings still requires an Apple Developer ID certificate and `notarytool` notarization.
3. **Interactive GUI Verification Boundary:** Headless build, lint, clippy, MCP `stdio` RPC, PDFium extraction, `sqlite-vec` (`< 25ms`), and `1,000 × 20` Excel FTS5 (`< 5ms`) benchmarks all passed automatically. Live pointer drag-and-drop into third-party apps (Chrome/Slack/Gmail) and live microphone speech recognition require an interactive macOS desktop session with microphone + downloaded ONNX weights.
4. **Windows & v2 Features Intentionally Deferred:** Windows (`Alt+Space`, `IDataObject`, `.exe`/`.msi` CI), image/OCR indexing (v1.5), and Google Drive / OneDrive live delta sync (v2.0) remain cleanly stubbed or deferred per roadmap.

---

## Post-Audit Hardening — Closing Real Runtime & UX Gaps

### Bugs Caught & Fixed by Live Testing
1. **`tokenizers` 1.0 Version Mismatch (Real-Weights Blocker Fixed):** HuggingFace's `bge-small-en-v1.5` and `moonshine-small-streaming-en` ship `1.0` `tokenizer.json` files. Enabling `tokenizers/convert` automatically upgrades them at load time.
2. **Moonshine 80-Sample Frame Alignment (Real-Audio Crash Fixed):** Moonshine's `/embedder/Reshape` splits 16 kHz audio into 5 ms (`80`-sample) frames; unpadded lengths crashed ONNX inference. Padding `input_values` and `attention_mask` to multiples of 80 resolved it cleanly.
3. **KV Cache Name Mapping:** Switched Moonshine decoder KV caching from positional indexing (`idx - 1`) to exact tensor name mapping (`present.*` → `past_key_values.*`).
4. **Live CPU ONNX Benchmarks Observed:**
   - `Xenova/bge-small-en-v1.5` (`model_quantized.onnx`): **`9.03ms`** warm embedding (`sim_relevant = 0.746` vs `sim_unrelated = 0.420`).
   - `Workmind/moonshine-small-streaming-en`: **`80.71ms`** warm transcription on macOS `say`-synthesized 16 kHz speech (`"Sign vendor agreement."`).

### UX & macOS Reliability Upgrades
- **Two-Phase Non-Blocking Search:** `search_files` returns `< 2ms` FTS5 results immediately and emits `"search:refined"` asynchronously when semantic ranking finishes—preventing cold-start ONNX loads from stuttering typing.
- **Fullscreen Spaces & Synchronous Drag-Out:** Added `NSWindowCollectionBehavior::CanJoinAllSpaces | FullScreenAuxiliary | Transient` so `Option+Space` floats over fullscreen apps, pre-cached `dragIconPath` so `startDrag` runs synchronously on the `4px` move threshold, and added `150ms` `✓ Copied` feedback + calm empty/indexing rows.
- **3-Step Guided Onboarding vs. Separate Preferences:** Split Onboarding into a jargon-free 3-step wizard (live macOS Folder/Microphone TCC permission checks + System Settings deep links, one-time model setup, and a live "Try Mic" step) and moved hotkey/MCP/telemetry controls to a separate **Preferences** window. Removed the unimplemented `Fn` stub from v1 UI.


---

## Wispr Flow / Granola UX & Latency Overhaul (Voice VAD, Two-Pass Indexer & Visual Polish)

### Root Bottlenecks Identified & Eliminated
1. **Unbounded Keystroke Thread & SQLite Re-Open Storm:** `search_files` previously spawned an OS thread calling `Database::open` (executing WAL/DDL checks) on every keystroke (`query.len() >= 3`), while the overlay simultaneously invoked `get_index_status()` and `resize_overlay()` on every keystroke. Replaced with a single persistent `filo-search-refiner` thread (`110ms` debounce slot owning one long-lived `Database` connection) plus pushed `"index:status"` events and height-change-gated resizes.
2. **Voice Latency, CPU Thrashing & Manual-Stop Friction:** Previously a background thread re-ran Moonshine encoder+decoder inference every `350ms` over naively linearly resampled audio and never auto-stopped. Replaced with:
   - **Primary macOS Voice:** Native on-device `SFSpeechRecognizer` (`requiresOnDeviceRecognition = true` via `objc2-speech`) streaming `16 kHz` `AVAudioPCMBuffer` chunks with anti-aliased `BiquadLowPass` filtering (`7200 Hz`).
   - **Automatic End-of-Speech (`earshot` 2.0.0 VAD):** Confirms speech onset (`MIN_VOICED_FRAMES = 6`) and auto-terminates capture after `~640ms` (`40` × `16ms` frames) of trailing silence, firing an asynchronous `"voice:processing"` (`Polishing…`) → `"voice:final"` transition without blocking Tauri IPC (`stop_voice_capture` is `async`).
   - **Offline Fallback (`MoonshineAsrEngine`):** Uses `AudioCaptureStream` + `earshot` VAD and transcribes once at speech-end on a worker thread (zero `350ms` CPU thrashing).
3. **Two-Pass Stage 1 Indexing & Compact Row-Grouped Spreadsheet FTS:** Indexed watched-folder filenames first in `250`-item batches (Pass 1A) so every file is searchable within milliseconds, followed by size-ascending content parsing (Pass 1B) with one FTS5 row per non-empty spreadsheet row (`{sheet} · Row {row} · {col}: {val}`).
4. **Native Panel & Visual Craft:** Added `set_opaque(false)` + `NSColor::clearColor()` + `invalidateShadow()` in `FiloOverlayPanel` to eliminate dark corner backing artifacts; removed nested chrome borders around `Fi/o`, noisy permanent footers, and neon full-width cell strips ([design_fundamentals.md](file:///Users/sakar/Filo/design_fundamentals.md)); applied smart left-path truncation so matched Excel cell values remain visible; and streamlined both [Onboarding.tsx](file:///Users/sakar/Filo/desktop/src/Onboarding.tsx) and the root landing page around calm whitespace.


---

## v0.2 Release — Screenshot Bugs Fixed, Dual Hotkeys, Command Center, Paginated Landing & Playwright Suite

### Root Causes Caught from Live macOS Screenshots & Fixed
1. **3–4s Search Lag & Unrelated Vector Matches (`design_fundamentals.md` bug):**
   - `run_stage2_embedding_loop` contended directly on `EmbeddingEngine`'s mutex with live user queries; resolved via `set_search_active` yielding and non-blocking `try_lock` (`embed_background`).
   - `search_vec` had zero distance threshold and injected unrelated JSON/Markdown chunks (`review.json`, `imagegen-jobs.json`) whenever an exact filename returned zero FTS hits; added `0.85` (`0.68` for filename-shaped queries) L2 distance filtering, split underscore identifiers in `build_fts_match_query`, added `< 1ms` `LOWER(filename) LIKE` fallback, and surfaced concise two-level parent folder paths (`short_parent_hint`) so duplicate filenames are unambiguous.
   - Added custom watched folders (`merge_watch_roots`, `pick_watched_folder`, `remove_watched_folder`) so users can index project directories like `~/Filo` directly.
2. **Giant `512×512` Drag Ghost & Clipped Bottom Rows:**
   - Replaced `icons/icon.png` (`512×512`) drag preview in `ensure_drag_icon_path` with crisp `32×32` `drag-icon-32.png` (`icons/32x32.png`).
   - Replaced static row height estimation in [desktop/src/App.tsx](file:///Users/sakar/Filo/desktop/src/App.tsx) with synchronous `useLayoutEffect` + `ResizeObserver` measurement (`68–500px`), eliminating clipped 5th rows and sliced status strips (verified by Playwright `boundingBox()` assertions).
3. **Broken Voice Start/Stop, Retry UX & Dual Custom Hotkeys:**
   - Aligned `AppleVoiceSession` buffers directly with `request.nativeAudioFormat()`, raised `VoiceEndpointer` speech onset (`10` frames) + hangover (`55` frames) + `~1s` onset grace window, surfaced real `"voice:error"` payloads with an inline **`Retry`** pill instead of empty silent exits, and added Push-to-Talk vs. Auto-Stop support (`autoStop: false` on global Voice Hotkey hold `>= 250ms`).
   - Added two independent custom-recordable global shortcuts in [HotkeyRecorder.tsx](file:///Users/sakar/Filo/desktop/src/components/HotkeyRecorder.tsx): **Search Hotkey** (`Option+Space` default) and **Voice Hotkey** (`Option+Shift+Space` default).
4. **Versioned Onboarding (`onboardingVersion: 2`), OAuth Identity, Command Center & Updates:**
   - Bumped `CURRENT_ONBOARDING_VERSION = 2` so upgraded installs open the 4-step guided wizard automatically, framed every macOS permission with contextual explanations before TCC prompts, added GitHub Device Flow / Google Loopback PKCE + offline local profile sign-in/sign-out ([auth.rs](file:///Users/sakar/Filo/desktop/src-tauri/src/auth.rs)), and upgraded Preferences into a 6-tab **Command Center** with `tauri-plugin-updater` (`Check for Updates`, `Install & Relaunch`).
5. **Paginated Landing Experience (`/`), Working `.dmg` Download & 4 Mac Demos:**
   - Code-split the landing page into 4 lazy routes (`Overview`, `Workflows`, `Step-by-Step Guide`, `Developers & MCP`), embedded 4 self-playing + interactive macOS desktop demos with 3-step visual playbooks ([MacWorkflowDemos.tsx](file:///Users/sakar/Filo/src/components/MacWorkflowDemos.tsx)), and exposed `/downloads/Filo_0.2.0_aarch64.dmg` so clicking **Download for macOS** downloads the real installer directly.

---

## v0.4.0 Release — Phase 4 Implementation & Post-Phase-4 Competitive Analysis vs. Wispr Flow

### What Shipped in Phase 4 (`v0.4.0`)
1. **One-Keystroke Confirm & Insert (`Human Buffer`):** Added `Actions` / `⌘P` preview drawer (plus optional `confirmBeforeInsert` Command Center toggle) displaying filename, size, modified date, matching snippet, target app (`Ready for Slack`), and explicit `Confirm & Insert` / `Confirm & Copy Staged` buttons.
2. **100% Local Action Pipelines (`crates/core/src/transforms/mod.rs`):** Strictly read-only on source files (`File::open`), staging outputs into `/tmp/filo-cache/transforms/`:
   - **PDF:** `PDF -> Word (.docx)` OOXML export, `PDF -> PNG` page render, and `Compact PDF` image-compressed repack.
   - **Images:** `Resize (1280px)`, `Compact JPG`, and `WebP` conversion (`8.95 ms` measured for `1600×900 PNG → WebP` in `--release`) with automatic EXIF metadata stripping.
   - **Spreadsheets:** `Slice Matching Rows (.csv)` (`3.90 ms` measured for 5,000-row CSV) extracting header + rows matching the active search filter.
3. **Personal Dictionary / Voice Aliases & Frecency (`file_aliases` + `file_usage`):** Users can pin voice/text nicknames (`"my PAN card"`, `"Q4 deck"`) inside the overlay drawer (`1.24 ms` lookup measured) and manage them under **Command Center → Safety & Aliases**, while past picks boost frequent files above generic ambiguity.
4. **Foreground Context Ranking (`crates/core/src/search/context.rs`):** Zero-overhead deterministic ranking boost using the captured active app (`Cursor`/`VS Code`/`Terminal` prioritizes code/configs/docs; `Mail`/`Slack`/`Chrome` prioritizes PDFs, sheets & decks; `Figma`/`Preview` prioritizes visual formats).
5. **Sensitive-File Vault Guardrail (`crates/core/src/guardrails.rs`):** Enabled by default (`sensitive_guardrail_enabled: true`) across BOTH overlay search and all 7 MCP tools + `resources/*`, blocking `.ssh`, `Keychain`, `Passwords`, `*credentials*`, `*secret*`, `*seed*`, `.pem`, `.kdbx`, `.1pux`, plus user-defined blocked keywords.

### Honest Competitive Reality Check: Fi/o (Post-Phase 4) vs. Wispr Flow
- **Where Fi/o Now Beats or Matches Wispr Flow:**
  - **Privacy & Unit Economics:** `$0` per-user variable API cost; 100% local & offline SQLite + ONNX + native OCR; originals never leave the machine or get mutated; Sensitive-File Guardrail protects credentials cleanly.
  - **Deterministic Structured Precision:** Sub-millisecond (`0.32 ms`) exact spreadsheet cell lookup (`[Sheet · Row · Col]`), alias pinning (`"my PAN card"`), and in-place read-only transforms (`DOCX`, `PNG`, `WebP`, `CSV slice`) are things a pure dictation tool cannot do natively.
  - **Agent Ecosystem Moat (MCP):** Dual `stdio` + folder-scoped HTTP/REST MCP server with audit logs and browser MV3 extension handoff turns local knowledge into a structured AI coworker backend.
- **Where Wispr Flow Still Holds Real Advantages (Honest Gaps Remaining):**
  1. **OS-Level Polish & Code-Signing Gatekeeper Friction:** Until an Apple Developer ID certificate (`notarytool`) signs Fi/o for macOS and EV/OV code-signing signs Windows `.exe`, first-time testers still see unverified developer prompts. Wispr Flow ships notarized zero-friction installers + polished auto-updates.
  2. **Cold Speech Recognition Tail & Accent Adaptation:** Wispr Flow runs huge cloud Whisper + LLM rewrite models (`$10-15/mo` funded). Fi/o's 100% offline engine hits `97.89%` on synthetic benchmarks with zero API cost, yet live conversational jargon or heavy ambient cafeteria noise without an Apple Speech fallback still trails tuned cloud acoustics—meaning Personal File Aliases + phonetic recovery remain crucial compensatory moats.
  3. **Hardware Matrix Proof Across Windows & Linux:** macOS Apple Silicon numbers are benchmarked and verified live, whereas Windows `.exe`/WinRT OCR and Linux `.AppImage`/Tesseract are compiled cleanly in CI but await real-hardware benchmark submissions on community rigs.
  4. **Cross-Device Account Memory (Phase 5 / v2):** Wispr Flow syncs dictionary/snippets cleanly across devices via user accounts; Fi/o v1 stores aliases and frecency strictly locally (no cloud account database sync yet, and Phase 5 on-device local LLM Q&A remains planned).
