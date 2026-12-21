# Filo Local MCP Analysis: Turning Local Files into Every AI Coworker’s Essential Memory Layer

> **Audience:** Product, Engineering, and Teams building AI Coworkers / Desktop Agents  
> **Scope:** Current capabilities, real architectural gaps solved & remaining, and the strategic roadmap to make `filo --mcp` the indispensable local context layer for AI agents.

---

## 1. Executive Summary

Teams building AI coworkers (for Ops, Finance, Legal, Support, Research, and Engineering) hit the same wall quickly:

- They can wire up LLM reasoning, browser automation, Slack/email actions, and CRM connectors cleanly.
- **Yet the moment an agent needs the user's real working truth on disk**—an invoice inside a 4,000-row Excel sheet, a signed PDF sitting in `Downloads`, a screenshot of a receipt captured on macOS, or the latest draft edited 20 minutes ago—generic filesystem MCPs collapse into slow `find`/`grep` shell loops, blind binary reads, or cloud-sync privacy violations.

**Fi/o already owns the hardest half of that problem locally on the user’s machine**:
1. Sub-millisecond SQLite FTS5 + exact spreadsheet cell lookups (`~0.3 ms` FTS, `< 1 ms` cell lookup).
2. Local hybrid neural semantic retrieval (`bge-small-en-v1.5`, `< 25 ms` hybrid p95).
3. Built-in OS-native OCR over screenshots/PDFs + PDFium text extraction (`File::open` read-only).
4. Explicit, privacy-first folder consent (**Manual Folder Selection** default or opt-in **Full System Access**, zero `~/Music` or `~/Pictures` TCC probing).
5. Cross-platform support across macOS, Windows (`WinRT OCR`, `CF_HDROP`), and Linux (`Tesseract OCR`, `wl-copy`/`xclip`).

That puts Filo in a unique position: **not just a human hotkey launcher, but the local file & spreadsheet memory engine that makes third-party AI coworkers actually useful.**

---

## 2. What Filo MCP Currently Provides (Today's Baseline)

| Capability | Tool / Endpoint | Verified Behavior |
|---|---|---|
| Hybrid / Exact / Semantic Search | `search_local_files` | Combines exact filename & Excel cell ID lookup, FTS5 BM25, recency/type constraints, and `bge-small-en-v1.5` embeddings. Returns `fileId`, `filename`, `uri`, `matchType`, structured `snippet`, `modifiedAt`, `score`. |
| Verified Read-Only File Handle | `get_file_handle` | Performs live `File::open` verification so agents never act on stale/deleted/unreadable files; returns canonical path, byte size, modified timestamp, and URI. |
| Token-Bounded Document Reading *(New)* | `read_file_excerpt` | Streams clean indexed text chunks from PDFs, DOCX, Markdown, and OCR’d images (`chunk_offset`, `max_chunks`) so agents don’t blow their context window or need external PDF parsers. |
| Bounded Excel / CSV Grid Inspection *(New)* | `read_spreadsheet_rows` | Reads matching indexed rows (`filter`, `limit`) directly from `fts_index` without loading 50 MB Excel workbooks into Python/Node memory. |
| Temporal Workspace Awareness *(New)* | `list_recent_files` | Returns the latest modified indexed files (optionally filtered by `extension` or `folder`) so coworkers immediately know *"what invoice or deck was I just working on?"*. |
| Native MCP Resource Protocol *(New)* | `resources/list`, `resources/read` | Exposes indexed documents as `filo://file/<file_id>` resources for agents that natively attach MCP resources. |
| Zero-Friction Install & Transport | `filo --mcp` (`stdio`) + optional `127.0.0.1:3791` HTTP | 1-click installer writes clean configs for Claude Desktop, Claude Code, Cursor, Windsurf, and Antigravity without clobbering existing servers; built-in live `Test Connection` self-test. |

### Why teams already adopt Fi/o over stock filesystem MCP servers
Stock `@modelcontextprotocol/server-filesystem` only gives `read_file`, `list_directory`, and naive substring `search_files`:
- **Stock filesystem MCP cannot** search inside `.xlsx` cell grids by invoice ID in `0.9 ms`.
- **Stock filesystem MCP cannot** read text inside PNG screenshots or scanned PDFs.
- **Stock filesystem MCP cannot** answer semantic queries (*"the vendor MSA we signed last quarter"*).
- **Fi/o MCP does all three offline inside `< 70 MB` idle RAM with zero cloud egress.**

---

## 3. Where Current MCP Hits Limits for Agent/Coworker Builders (And How to Make It Irresistible)

To become a **must-install dependency** that AI coworker teams bundle or recommend during their own onboarding, five strategic gaps still separate today's solid baseline from true category leadership:

### Gap 1: Multi-Document Synthesis vs. Single-Snippet Guessing
- **Current friction:** Even with `read_file_excerpt` and `read_spreadsheet_rows`, multi-step workflows (e.g., *"Compare invoice 8849 in Excel against the vendor contract PDF and receipt screenshot"*) still require multiple round-trips (`search` -> `read_spreadsheet_rows` -> `search` -> `read_file_excerpt`).
- **Golden upgrade (`get_document_outline` & batch `read_files_batch`):** Return PDF section headers / sheet tab names + row counts in one call, plus batch excerpt fetching across 2–5 `file_id`s so an agent finishes multi-file cross-checking in two turns instead of eight.

### Gap 2: Deterministic Citation & Deep-Link Handles
- **Current friction:** Agents quote numbers or clauses from a local PDF/spreadsheet without giving the human a clickable source citation (`page`, `sheet`, `row`, `line_range`).
- **Golden upgrade:** Include structured provenance (`sheet`, `row`, `col`, `chunk_index`, `char_offset`) in `search_local_files`, `read_file_excerpt`, and `read_spreadsheet_rows` responses, plus a local `filo://open/<file_id>?row=...` or verified path metadata so coworker UIs can render **"Source: Q4_Ledger.xlsx · Sheet1 · Row 412"** trust pills.

### Gap 3: Folder-Scoped & Agent-Scoped Least Privilege
- **Current friction:** Every connected MCP client sees the entire Filo index (`watched_folders`). An untrusted coding agent or external coworker might only need `~/Projects/Acme` and `~/Downloads/Invoices`, not personal tax folders.
- **Golden upgrade (Per-Client Scope Profiles & Read Audit Log):** Let users grant scoped folder profiles inside Fi/o Command Center → MCP (e.g., *"Finance Coworker: only `~/Documents/Invoices`"*), and expose a transparent **MCP Access Audit Trail** showing which AI client queried or read which file handle and when. For enterprise agent builders, auditable least-privilege beats raw filesystem access every time.

### Gap 4: Cross-Platform SDK & Zero-Config Discovery for Agent Builders
- **Current friction:** Builders integrating Fi/o into their own agent runtimes have to inspect config JSON paths or hand-roll JSON-RPC checks.
- **Golden upgrade:**
  1. Ship tiny `@filo/mcp-client` (TypeScript) & `filo-mcp` (Python) discovery helpers that auto-locate the local `filo` binary (`macOS` `/Applications/Filo.app/...`, `Windows` `%LOCALAPPDATA%\Filo\filo.exe`, `Linux` `AppImage`/`/usr/bin/filo`) or probe `127.0.0.1:3791` if HTTP is enabled.
  2. Support `filo --mcp --wait-ready` / automatic background index warming (`search_local_files` gracefully surfaces `indexing_in_progress` + partial FTS hits without timing out).
  3. Add `--json` schema inspection (`filo --mcp-manifest`) so coworker frameworks ingest Fi/o's tool schemas automatically.

### Gap 5: Event-Driven Freshness (`notifications/resources/updated`)
- **Current friction:** Coworkers running long tasks (like monitoring an inbox + Downloads folder for incoming vendor PDFs) have to poll `list_recent_files`.
- **Golden upgrade:** Wire `indexer`'s `notify` file-watcher events directly to MCP `notifications/resources/list_changed` and `notifications/resources/updated` over stdio/SSE so an agent wakes the instant a user exports a spreadsheet or saves a receipt.

---

## 4. Prioritized Roadmap to Make Filo MCP Indispensable

| Phase | Target Audience Need | Concrete Deliverables | Success Metric |
|---|---|---|---|
| **Now (Shipped in v0.2)** | Instant search + verified read-only reading for spreadsheets, docs, and recents | 5 tools (`search_local_files`, `get_file_handle`, `read_file_excerpt`, `read_spreadsheet_rows`, `list_recent_files`) + `resources/list` & `resources/read` + 1-click install for 5 clients | Coworker resolves local context + reads rows/excerpts in `< 25 ms` without shell scripts |
| **Next (v0.3 — Coworker Pack)** | Multi-file cross-checking, citations, and least-privilege trust | Add `get_workbook_schema`, provenance fields (`sheet`, `row`, `chunk_index`), scoped folder policies per MCP client, and live MCP Audit Log in Command Center | Enterprises approve agent connection because sensitive personal folders stay isolated |
| **Scale (v0.4 — Ecosystem SDK)** | Drop-in integration for third-party AI coworker products | `@filo/mcp-client` & `filo-mcp` Python package, cross-platform binary resolver, `notifications/resources/updated` push events, and "Works with Fi/o" partner deep-link install (`filo://connect-mcp?client=...`) | Third-party AI startups embed *"Connect Local Files via Fi/o"* directly in their onboarding |

---

## 5. Bottom Line for Product Positioning

Every AI coworker company needs local context, yet almost none of them want to build and maintain:
- Cross-platform file watchers that respect OS privacy/TCC boundaries,
- Native WinRT / Vision / Tesseract OCR pipelines,
- Fast spreadsheet cell parsers,
- Local ONNX embeddings + sub-200 MB RAM governance.

**If Fi/o owns that painful local substrate cleanly and exposes it through the fastest, safest read-only MCP server on desktop**, Fi/o stops competing for single-session attention and becomes the **default local memory layer for the entire AI agent ecosystem**—free for humans on their own laptop, and essential infrastructure for every coworker team.
