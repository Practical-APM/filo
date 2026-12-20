# Fi/o (`filo`) — Local Voice, Excel Cell & File Search for macOS

**Press a key. Say the file. Drop it anywhere.**

Fi/o is a 100% local, strictly read-only desktop file search & drag-and-drop reflex for macOS. Hit your hotkey (`Command+X` / `Option+Space`), type or speak naturally (*"Can you find the last excel file I edited"*, *"8849"*, *"receipts from yesterday"*), and drag the file directly into Gmail, Slack, Chrome, Notion, or Claude.

---

## Key Capabilities (Phase 0 – Phase 2 Verified)

- **Sub-Millisecond Exact & Spreadsheet Cell Search:** Instant `< 2 ms` lookups across filenames, `.xlsx` / `.xls` / `.csv` rows (capped safely at `50,000` rows per file), PDFs (`libpdfium`), `.docx`, and Markdown.
- **Zero-Download macOS Neural OCR:** Built-in Apple `Vision.framework` (`VNRecognizeTextRequest`) extracts searchable text from screenshots, receipts, and scanned PDFs with `0 MB` extra model download.
- **Offline Semantic Meaning + Natural Language Queries:** Quantized `bge-small-en-v1.5` (`sqlite-vec`) understands concepts and resolves temporal/folder/extension queries (`"screenshots from yesterday in Downloads"`, `"last excel file I edited"`).
- **Crowded-Room Offline Voice Search:** Clean 80 Hz high-pass speech capture paired with an AGC side-chain RNNoise (`nnnoiseless`) + `earshot` dual-consensus detector (`VoiceEndpointer`) and Parakeet TDT-CTC 110M INT8 (`126 MB`). Automatically prioritizes your Mac's crisp 48 kHz built-in microphone over slow 16 kHz Bluetooth speakers/headsets, keeps quiet rooms unmodified for sharp consonant clarity, and activates adaptive neural cleanup when background chatter is present (`97.89%` word accuracy & `100.0%` Top-1 file match across 20 clean and multi-speaker noisy queries).
- **Ephemeral `--ml-worker` Memory Isolation:** ONNX Runtime runs inside an auto-exiting child process (`filo --ml-worker`) so all ML memory returns to macOS after idle TTL, keeping idle app RAM at **`67–110 MB`**.
- **Plug-and-Play Local MCP Server:** Built-in `filo --mcp` (`stdio` + opt-in `127.0.0.1:3791`) with 1-click setup for Claude Desktop, Claude Code, Cursor, Windsurf, and Antigravity.

---

## Real Performance vs. Ideal Targets (Plain English)

Measured live on Apple M1 (8 GB RAM, macOS `26.5.1`) against the release build of **Fi/o v0.2.0**:

| What It Measures (Plain English) | Ideal Goal | Fi/o Real Measured Result | Status |
| :--- | :--- | :--- | :--- |
| **Background memory (Idle RAM)** | Under `200 MB` (quiet background app) | **`67.2 MB`** idle (`107.6 MB` right at startup; AI child process exits to `0 MB` after idle timeout) | **Beats Target** |
| **Installer download & app size** | Under `200 MB` | **`20.1 MB`** `.dmg` download · **`48 MB`** installed app (`159 MB` one-time offline AI pack downloaded later) | **Beats Target** |
| **Finding a file or Excel cell by typing** | Feels instant (under `2 ms`) | **`0.31 ms` median** (`0.34 ms` 95th percentile across a 60,000-cell sheet) | **Beats Target** |
| **Typo-tolerant search** *(e.g. "guradrails")* | Instant & forgiving (`< 10 ms`) | **`3.11 ms` median** (`3.61 ms` 95th percentile, `100%` top-3 recall across 1,500 files) | **Beats Target** |
| **Finding files by meaning (Semantic)** | Under `30 ms` warm | **`22.39 ms` median** (`23.28 ms` 95th percentile, `100%` Top-1 recall; `~1.78 s` first-ever warmup) | **Beats Target** |
| **Natural date/type queries** *(e.g. "invoice from last Tuesday")* | Under `2 seconds` (aim `< 5 ms`) | **`0.12 ms` median** (`0.97 ms` 95th percentile, `100%` Top-1 accuracy across 120 queries) | **Beats Target** |
| **Reading text inside screenshots & scanned PDFs (OCR)** | Under `1 second`/page with zero extra downloads | **`743 ms`** first cold image → **`282 ms`** per scanned PDF page (`0 MB` extra model download) | **Beats Target** |
| **Understanding your voice (Voice-to-Text)** | `98%` accuracy, works in noisy rooms | **`97.89%` word accuracy** across 20 clean + multi-speaker crowded-room cases (`100%` Top-1 file match) | **Near Target** *(98%)* |
| **Voice response speed (After you stop talking)** | Under `2 seconds` | **`0.13 seconds` median** (`0.24 s` 95th percentile when warm; `~4.96 s` first cold load after launch) | **Beats Target** *(warm)* |

> **Note on cold warmup vs. everyday speed:** The first time you wake AI search or voice right after launching Fi/o (or after the AI helper unloads to save RAM), loading the local model takes ~`1.8 s` (meaning search) or ~`5.0 s` (voice). Every query after that runs in **0.13 s** (voice) and **< 23 ms** (meaning search) — completely offline.

---

## Quick Install (macOS Apple Silicon)

1. Download [`Filo_0.2.0_aarch64.dmg`](public/downloads/Filo_0.2.0_aarch64.dmg) (or from the landing page).
2. Drag **Filo** into **Applications**.
3. On first preview launch (unsigned ad-hoc build), **Right-Click → Open** to approve macOS Gatekeeper (or run `xattr -dr com.apple.quarantine /Applications/Filo.app`).
4. Follow onboarding to grant **Full Disk Access** (or Folders) & **Microphone** and download the offline voice/semantic models once.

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
