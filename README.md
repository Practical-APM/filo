# Fi/o (`filo`) — Local Voice, Excel Cell & File Search for macOS

**Press a key. Say the file. Drop it anywhere.**

Fi/o is a 100% local, strictly read-only desktop file search & drag-and-drop reflex for macOS. Hit your hotkey (`Command+X` / `Option+Space`), type or speak naturally (*"Can you find the last excel file I edited"*, *"8849"*, *"receipts from yesterday"*), and drag the file directly into Gmail, Slack, Chrome, Notion, or Claude.

---

## Key Capabilities (Phase 0 – Phase 2 Verified)

- **Sub-Millisecond Exact & Spreadsheet Cell Search:** Instant `< 2 ms` lookups across filenames, `.xlsx` / `.xls` / `.csv` rows (capped safely at `50,000` rows per file), PDFs (`libpdfium`), `.docx`, and Markdown.
- **Zero-Download macOS Neural OCR:** Built-in Apple `Vision.framework` (`VNRecognizeTextRequest`) extracts searchable text from screenshots, receipts, and scanned PDFs with `0 MB` extra model download.
- **Offline Semantic Meaning + Natural Language Queries:** Quantized `bge-small-en-v1.5` (`sqlite-vec`) understands concepts and resolves temporal/folder/extension queries (`"screenshots from yesterday in Downloads"`, `"last excel file I edited"`).
- **Crowded-Room Offline Voice Search:** Pure-Rust 48 kHz RNNoise (`nnnoiseless`) + adaptive near-field foreground gating + Parakeet TDT-CTC 110M INT8 (`~126 MiB`) with spoken-number ITN (`98.95%` word accuracy & `100.0%` Top-1 retrieval on 20 clean + multi-speaker crowded-room queries).
- **Ephemeral `--ml-worker` Memory Isolation:** ONNX Runtime runs inside an auto-exiting child process (`filo --ml-worker`) so all ML memory returns to macOS after idle TTL, keeping idle app RAM around `~105–120 MiB`.
- **Plug-and-Play Local MCP Server:** Built-in `filo --mcp` (`stdio` + opt-in `127.0.0.1:3791`) with 1-click setup for Claude Desktop, Claude Code, Cursor, Windsurf, and Antigravity.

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
