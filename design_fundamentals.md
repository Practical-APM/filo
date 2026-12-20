# Design Fundamentals — Wispr Flow & Granola Craft Guide for `Fi/o`

This document distills the UI, UX, motion, and latency principles used by **Wispr Flow**, **Granola**, and **Raycast**—and translates them into concrete implementation rules for **Fi/o**.

---

## 1. The Six Core Principles

### 1.1 Zero-Prose Restraint (Say More by Printing Less)
- **What top tools do:** Granola and Wispr Flow never write paragraphs on marketing cards or inside modal surfaces. Every screen holds **one focal idea**, a 3–6 word headline, and generous negative space (`#FAF8F5` warm ivory canvas).
- **Fi/o Rule:**
  - Never show developer vocabulary (`FTS5`, `ONNX`, `NSDraggingSession`, `sqlite-vec`, `bge-small`, `127.0.0.1`) in consumer-facing surfaces (landing hero, overlay, onboarding).
  - Cap landing-page feature beats to **1 visual + 1 short headline + 1 crisp sentence**.
  - On the overlay, let filenames, paths, and matched words breathe—never stack permanent instructional footers or debug latency badges on every row.

### 1.2 Chrome Subtraction (Borders Are a Last Resort)
- **What top tools do:** Instead of boxes inside boxes (`border` around logo + `border` around cards + `border` around action pills), hierarchy comes from spacing, font weight (`300`/`400`/`500`), and subtle background luminance shifts (`#FFFFFF` over `#FAF8F5`).
- **Fi/o Rule:**
  - Render `Fi/o` directly as clean inline typography inside the input bar—no nested bordered square around the logo.
  - Only reveal the subtle `↩ Copy` action on hover/active focus; keep the drag grip whisper-quiet (`opacity-35`, `opacity-90` on hover).
  - On macOS transparent `NSPanel` windows, always configure `setOpaque(false)` and `NSColor::clearColor()` so rounded `16px` corners have zero dark square backing artifacts.

### 1.3 Focal Highlighting & Smart Truncation
- **What top tools do:** When surfacing a deep match (like a cell inside a 40,000-row Excel workbook), users care about *what matched* (`DAMSON PLUM`) and *where* (`Row 844`), not a 55-character timestamped sheet ID that pushes the match off-screen.
- **Fi/o Rule:**
  - Split spreadsheet context into **muted location** (`…hotelsonlysource · Row 114 · Hotel Name`) + **highlighted value** (`DAMSON PLUM`) inside a clean `flex` row where the location truncates (`min-w-0 truncate`) and the matched value (`shrink-0 max-w-[45%] truncate`) is **always visible**.
  - Use a soft, restrained highlight tint (`#F2EFE9` / `#D97757` subtle underline or soft `#E8F0FE` chip on just the matched value—never a full-width neon strip).

### 1.4 Auto-Terminating Voice Loop & Asynchronous Polish
- **What top tools do:** In Wispr Flow, voice feels effortless because you never have to remember to turn the mic off. You speak naturally, pause, and the app automatically finishes, shows a brief `"Polishing…"` state, and delivers clean text.
- **Fi/o Rule:**
  - **`Tab` = Speak & Auto-Stop:** Tapping `Tab` starts recording; holding `Tab` (`>= 220ms`) stops on release; tapping `Tab` hands-free uses **VAD (`earshot` 650ms trailing silence)** to stop automatically after you finish speaking.
  - **Never thrash CPU for partials on every keyframe:** Stream lightweight on-device `SFSpeechRecognizer` partials (Apple Neural Engine) or run Moonshine only at VAD speech-end on an async worker thread so the UI never freezes.
  - Show clear, calm state transitions: `Listening` (5-bar `#D97757` terracotta waveform) → `Polishing…` (subtle pulse) → instant results.

### 1.5 Sub-30ms Perceived Responsiveness (Never Block the Input Loop)
- **What top tools do:** Raycast and Spotlight never make the search box wait for heavy disk I/O or ML inference.
- **Fi/o Rule:**
  - **Pass 1A Indexing (< 300ms):** Index all filenames and metadata first across watched folders so every file is findable seconds after launch.
  - **Pass 1B Content Indexing:** Parse document/spreadsheet contents in size-ascending order on background threads with compact row-level FTS5 entries.
  - **Single Long-Lived Refiner Connection:** Never open SQLite (`Database::open`) or spawn unbounded threads on keystrokes. Return `< 2ms` FTS5 hits synchronously and refine via a single debounced worker owning one persistent WAL read connection.
  - **Smooth Window Sizing:** Avoid micro-flicker resize loops on every keystroke; resize cleanly only when result count changes and use `cubic-bezier(0.16, 1, 0.3, 1)` CSS entrance transitions.

### 1.6 Calm Progressive Onboarding
- **What top tools do:** Granola welcomes the user in plain English with one clear action per step and zero system diagnostics clutter.
- **Fi/o Rule:**
  - Step 1: Plain-English Folder & Voice permission check (`Allow` buttons only when needed).
  - Step 2: Optional 1-click offline smart-search model setup (or instant skip).
  - Step 3: Live 5-second voice + drag test (`"Speak a filename and pause — it stops on its own"`).
  - Tuck MCP / localhost ports / hotkey remapping / reflex stats quietly into **Preferences**.

---

## 2. Implementation Checklist for `Fi/o`

1. **Desktop Overlay (`desktop/src/App.tsx`):**
   - Inline borderless `Fi/o` wordmark in input well.
   - Structured `ResultSnippet` rendering: truncated sheet/column path + always-visible matched cell value.
   - Remove noisy permanent footer; surface status only during `Listening`, `Polishing…`, or initial `Indexing…`.
   - `Tab` tap-with-VAD-autostop + hold-to-talk.
2. **Native Panel (`desktop/src-tauri/src/macos_native.rs`):**
   - `panel.as_panel().setOpaque(false)` and `setBackgroundColor(Some(&NSColor::clearColor()))`.
   - Primary voice engine via `objc2-speech` (`SFSpeechRecognizer` with `requiresOnDeviceRecognition = true`) + `earshot` VAD endpointer (`650ms` silence hangover).
3. **Core Engine (`crates/core`):**
   - `earshot` VAD state machine (`VoiceEndpointer`) + `rubato` anti-aliased resampling.
   - Two-Pass Stage 1 indexer (Pass 1A filenames first, Pass 1B size-sorted content) + compact row-grouped FTS5 indexing.
   - Persistent `search-refiner` worker in `lib.rs` (zero per-keystroke `Database::open`).
4. **Root Landing Page (`src/App.tsx` & `src/components/OverlaySimulator.tsx`):**
   - Remove boxed card grids and engineering jargon.
   - Hero + streamlined interactive overlay + 3 airy visual beats + clean footer.
