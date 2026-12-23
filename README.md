# Fi/o (`filo`) — Local Voice, File Search & Quick Actions (macOS, Windows, Linux)

**Press a key. Say the file. Prep or drop it anywhere.**

Fi/o is a 100% local, strictly read-only desktop file search, local conversion, and direct drop reflex for macOS, Windows, and Linux. Hit your hotkey (`Option+Space` / `Alt+Space`), type or speak naturally (*"Can you find the last excel file I edited"*, *"8849"*, *"receipts from yesterday /pdf"*, *"my PAN card"*), preview or convert into a clean staged copy safely inside `/tmp/filo-cache/`, and paste (`⌘↵` / `Ctrl+Enter`) or drag straight into Gmail, Slack, Chrome, Notion, or Claude.

---

## Key Capabilities (Phase 0 – Phase 4 Verified)

- **Sub-Millisecond Exact & Spreadsheet Cell Search:** Instant `< 2 ms` lookups across filenames, `.xlsx` / `.xls` / `.csv` rows (capped safely at `50,000` rows per file), PDFs (`libpdfium`), `.docx`, Markdown, and code.
- **Native Zero-Download OCR:** Built-in Apple `Vision.framework` (`VNRecognizeTextRequest` on macOS), WinRT OCR (`Windows`), and Tesseract (`Linux`) extract searchable text from screenshots, receipts, and scanned PDFs with `0 MB` extra model download.
- **Offline Semantic Meaning + Natural Language Queries:** Quantized `bge-small-en-v1.5` (`sqlite-vec`) understands concepts and resolves temporal/folder/extension queries (`"screenshots from yesterday in Downloads"`, `"last excel file I edited"`).
- **Crowded-Room Offline Voice Search:** Clean 80 Hz high-pass speech capture paired with an AGC side-chain RNNoise (`nnnoiseless`) + `earshot` dual-consensus detector and Parakeet TDT-CTC 110M INT8 (`97.89%` word accuracy & `100.0%` Top-1 file match across clean and multi-speaker noisy queries).
- **Direct App Handoff (Phase 3):** Track A focused-app multi-file paste (`⌘↵` / `Ctrl+Enter`), Track B native Open/Upload dialog injection (`AXUIElement`, `#32770`, `xdotool`), and Track C Chrome/Edge MV3 browser extension for web dropzones.
- **Local Action Pipelines, Personal Voice Aliases & Vault Guardrails (Phase 4):**
  - Convert or prep staged copies safely (`0` edits to user originals): PDF -> Word (`.docx`) / `.txt` / PNG / All Pages ZIP / Split / Compress / Merge, Text/Notes/Code -> PDF or Word (`.docx`), Images & Multi-Image Receipts -> PDF / WebP / EXIF-stripped Clean PNG / Resize (`800px` / `1280px`) / Background Strip, Spreadsheet -> CSV Slice or PDF Table, plus Batch Rename & ZIP.
  - Type slash shortcuts inline (`/pdf`, `/docx`, `/txt`, `/nobg`, `/resize 800`, `/split 1-3`) or open `⌘K` (`Ctrl+K`) Action Palette, press `⌘⇧↵` to Run & Copy, `⌘⇧C` to grab matched rows, or `⌘O` to open folder.
  - Pin voice nicknames (`"my PAN card"`, `"Q4 deck"`) with context + frecency ranking, and keep `.ssh`, `Passwords`, `Keychain`, `.pem`, and credential patterns hidden by default across both overlay search and Local MCP.
- **Plug-and-Play Local MCP Server:** Built-in `filo --mcp` (`stdio` + opt-in `127.0.0.1:3791` HTTP/SSE) with 7 read-only folder-scoped tools, 1-click setup for Claude Desktop, Claude Code, Cursor, Windsurf, and Antigravity, plus TypeScript & Python SDK helpers.

---

## Real Performance vs. Ideal Targets (Plain English)

Measured live on Apple M1 (8 GB RAM, macOS `26.5.1`) against the release build of **Fi/o v0.4.0**:

| What It Measures (Plain English) | Ideal Goal | Fi/o Real Measured Result | Status |
| :--- | :--- | :--- | :--- |
| **Background memory (Idle RAM)** | Under `200 MB` | **`14.5–20.6 MB`** core idle (`120.6 MB` main UI shell; AI `--ml-worker` exits to `0 MB` after TTL) | **Beats Target** |
| **Installer download & app size** | Under `200 MB` | **`23.0 MB`** `.dmg` download · **`49.8 MiB`** installed app (`159 MB` one-time offline AI pack) | **Beats Target** |
| **Finding a file or Excel cell by typing** | Under `2 ms` | **`0.32 ms` median** (`0.35 ms` 95th percentile across a 60,000-cell sheet) | **Beats Target** |
| **Typo-tolerant search** *(e.g. "guradrails")* | Under `10 ms` | **`3.05 ms` median** (`3.53 ms` 95th percentile, `100%` top-3 recall across 1,500 files) | **Beats Target** |
| **Finding files by meaning (Semantic)** | Under `30 ms` warm | **`22.69 ms` median** (`23.68 ms` 95th percentile, `100%` Top-1 recall) | **Beats Target** |
| **Natural date/type & personal aliases** | Under `5 ms` | **`0.13 ms`** metadata (`100%` Top-1) · **`0.85 ms`** alias + app context + vault check | **Beats Target** |
| **Phase 4 local converts & slices** | Under `500 ms` | **Docs→PDF `0.29 ms` · TXT→Word `1.24 ms` · PNG→WebP `10.17 ms` · Img→PDF `25.72 ms` · Multi-Img→PDF `49.96 ms` · Sheet→PDF `2.77 ms` · 5k CSV slice `3.04 ms`** | **Beats Target** |
| **Local MCP 7-tool & vault scoping** | Under `3 ms` | **`0.19 ms` median** (`0.32 ms` p95 across 80 calls · `scope_enforced = true`) | **Beats Target** |
| **Understanding your voice (Voice-to-Text)** | `98%` accuracy | **`97.89%` word accuracy** across 20 clean + noisy cases (`100%` Top-1 match · `0.13 s` warm) | **Close** *(98%)* |

---

## Quick Install (macOS Apple Silicon)

1. Download [`Filo_0.4.0_aarch64.dmg`](public/downloads/Filo_0.4.0_aarch64.dmg) (or use the landing page Download menu for macOS `.dmg`, Windows `.exe`, or Linux `.AppImage`).
2. Drag **Filo** into **Applications** and open it—the Setup Wizard starts cleanly in the foreground without spamming permission popups.
3. Choose manual folders (`Desktop`, `Documents`, `Downloads`, or custom) or opt-in Full System Access, and toggle Microphone when ready.

---

## MCP Integration (Claude, Cursor, Windsurf, Antigravity)

See the complete step-by-step setup & troubleshooting guide in **[docs/MCP_GUIDE.md](docs/MCP_GUIDE.md)**.

Quick 1-click setup: open **Fi/o Command Center → MCP** and click **Add to Claude Desktop** (or **Claude Code**, **Cursor**, **Windsurf**, **Antigravity**), then click **Test Connection**.

---

## Repository Structure

- `/` — Product landing page (Vite + React + TypeScript + Tailwind CSS) + downloadable `.dmg` (`public/downloads/`)
- `/crates/core` — Standalone Rust engine (`filo-core`: SQLite/WAL, FTS5, `sqlite-vec`, Vision OCR, RNNoise/Parakeet ASR, MCP, `--ml-worker`) with zero UI dependencies
- `/desktop` — Tauri v2 shell + compact macOS overlay UI (`NSNonactivatingPanel`, `acceptFirstMouse: true`)
- `/docs` — Architecture, PRD, contracts, verification specs, and **[MCP_GUIDE.md](docs/MCP_GUIDE.md)**

---

## Development & Verification

```bash
# Rust core formatting, lint, and tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p filo-core
cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1

# Landing page (root)
pnpm install && pnpm dev   # http://localhost:5173
pnpm build

# Desktop app (Tauri v2)
cd desktop && pnpm install && pnpm lint && pnpm build && pnpm tauri dev
```

See [performance.md](performance.md) for measured release latency, memory, and accuracy benchmarks.
