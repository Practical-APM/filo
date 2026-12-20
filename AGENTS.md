# AGENTS.md — Filo (`Fi/o`) Engineering & Design Guardrails

This file defines non-negotiable rules for all development sessions on **Filo**. Read this before writing code or modifying architecture.

---

## 1. Naming & Branding Convention
- **Display Name / Logo:** `Fi/o` (pronounced *Filo*; the `i/o` signifies local-to-app file I/O). Use `Fi/o` in UI copy, marketing pages, and SVG logos.
- **Code / Technical Identifiers:** Always use `filo` (lowercase, **never** include a slash `/`).
  - Bundle ID: `com.filo.app`
  - Rust Crates: `filo-core`, `filo-desktop`
  - Temp Cache: `/tmp/filo-cache/`
  - Local DB: `filo.db`

---

## 2. Hard Product Invariants (Never Violate)
1. **100% Local & Offline (v1):** Zero cloud API calls for search, embeddings, file parsing, or voice transcription. Zero file bytes leave the machine.
2. **Strictly Read-Only:** Open all user files with read-only flags (`File::open`). Never rename, move, edit, or delete user files.
3. **No Persistent Floating Windows:** The overlay wakes on hotkey (`Option+Space` / `Alt+Space`) and vanishes immediately on drop, `Esc`, or focus loss.
4. **No AI Chat Sidebars:** Filo is a sub-3-second file search & drag-and-drop reflex—never add chat UIs, document summarizers, or LLM rewrite panels.
5. **1-Click Drag-Out:** The overlay window must set `acceptFirstMouse: true` so users can drag any result card on the very first click without focusing the window first.
6. **Engine / UI Decoupling:** Keep all indexing, SQLite, voice ASR, and MCP logic inside `/crates/core` (`filo-core`) with zero Tauri or UI dependencies.

---

## 3. Repository Boundaries
- `/` (Root): Static product landing page (Vite + React + TypeScript + Tailwind CSS). Do not mix Rust or Tauri source files into the root `src/` folder.
- `/crates/core`: Standalone Rust engine (`filo-core`).
- `/desktop`: Tauri v2 shell + lightweight React/TypeScript overlay UI.
- `/docs`: `PRD.md`, `ROADMAP.md`, `ARCHITECTURE.md`, `DESIGN_SYSTEM.md`, `CONTRACTS.md`, `VERIFICATION.md`.

---

## 4. Recommended IDE Skills to Invoke
When working on UI, landing page, or interaction tasks, prioritize and invoke the following skills if available in the IDE environment:
- **UI & Visual Craft:** `frontend-design`, `ui-ux-pro-max`, `design-system-architecture`, `tailwind-css-patterns`
- **Typography & Micro-Interactions:** `web-typography`, `micro-interactions`, `framer-motion` / `css-animations`
- **Desktop & Systems:** `rust-best-practices`, `tauri-v2`, `sqlite-optimization`
- **Quality & Accessibility:** `accessibility-wcag`, `performance-benchmarking`

---

## 5. Build, Lint & Test Commands
- **Landing Page (Root):** `pnpm dev` / `pnpm build`
- **Rust Core Engine:** `cargo test -p filo-core` / `cargo clippy -p filo-core -- -D warnings`
- **Desktop App:** `cd desktop && pnpm tauri dev`
- **Verification Gate:** Never mark a search or indexing task complete until `cargo test -p filo-core` passes latency benchmarks in [docs/VERIFICATION.md](docs/VERIFICATION.md).