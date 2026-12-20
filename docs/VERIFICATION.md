# VERIFICATION.md — Performance & Quality Gates

All phases must satisfy these verification gates before moving to the next phase.

## 1. Latency & Resource Gates

| Metric | Gate | Measurement Method |
| :--- | :--- | :--- |
| **Overlay Wake** | `< 30ms` | Hotkey trigger timestamp to first painted/focused input frame in Tauri overlay |
| **Exact / Excel Cell Search** | `< 2ms` (`< 5ms` 1,000×20 exit gate) | `cargo test -p filo-core` benchmark against SQLite FTS5 (`1,000` rows × `20` columns) |
| **Semantic / Hybrid Search** | `< 25ms` (`< 30ms` IPC roundtrip) | `sqlite-vec` top-30 + FTS5 top-30 + RRF fusion with warm session |
| **Voice Transcription (ASR)** | `< 150ms` CPU (`< 200ms` end-to-end) | Moonshine V2 Streaming (`moonshine-small-streaming-en`) ONNX inference |
| **Idle Memory Footprint** | `< 50MB` RAM | Pre-warmed hidden desktop process after `90s` ONNX idle TTL unload |

## 2. Phase Exit Gates

### Phase 0: Repository Setup & Landing Page
- `pnpm build` and `pnpm lint` pass at `/` (root Vite + React + TS + Tailwind landing page).
- `cargo fmt --check`, `cargo clippy -p filo-core -- -D warnings`, and `cargo test -p filo-core` pass.
- `cd desktop && pnpm lint && pnpm build` and `cargo check -p filo-desktop` pass.

### Phase 1: Hotkey, Pre-Warmed Overlay & Native Drag-and-Drop
- `Option+Space` wakes hidden centered overlay in `< 30ms` on macOS.
- `acceptFirstMouse: true` verified: dragging a mock file card into Chrome/Finder succeeds on the first click and auto-dismisses the overlay.
- `Esc`, blur, and `Enter` (clipboard copy) dismiss cleanly.

### Phase 2: File Watcher, SQLite FTS5 & Excel Cell Engine
- `notify` (`FSEvents`) indexes `Desktop`, `Documents`, `Downloads` asynchronously while skipping `> 50MB` content and capping spreadsheets at `50,000` rows.
- Benchmark test proves any unique cell value in a `1,000 × 20` `.xlsx` returns matching file + `[Sheet · Row · Col]` snippet in `< 5ms` (`< 2ms` FTS5 query).

### Phase 3: Local Voice Reflex & Semantic Hybrid Search
- One-time onboarding downloads Moonshine V2 Streaming + `bge-small-en-v1.5` quantized ONNX models, then passes with network disabled.
- `Tab` push-to-talk streams live partials and retrieves semantic match in `< 200ms`.
- ONNX sessions unload after `90s` idle TTL, returning idle RAM `< 50MB`.

### Phase 4: Local MCP Server, Entitlements & Beta Release
- `filo --mcp` over `stdio` responds to `search_local_files` and `get_file_handle`.
- Optional `127.0.0.1` listener toggle defaults to `false`.
- Signed macOS `.dmg` installs cleanly in `< 15s` onboarding.
