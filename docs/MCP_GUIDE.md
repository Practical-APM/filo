# Fi/o MCP Setup & Usage Guide (Plug & Play)

Connect **Claude Desktop**, **Claude Code**, **Cursor**, **Windsurf**, or **Antigravity** directly to your local Fi/o file & spreadsheet index over stdio — **100% offline, strictly read-only (`File::open`), zero cloud uploads**.

---

## Option A: 1-Click Setup Inside Fi/o (Recommended)

1. Open **Fi/o Command Center** from the menu bar icon (`Fi/o` → **Preferences / Command Center**).
2. Click the **MCP** tab in the left sidebar.
3. Click **Add to Claude Desktop**, **Add to Claude Code**, **Add to Cursor**, **Add to Windsurf**, or **Add to Antigravity**.
4. Click **Test Connection** at the top right of the MCP tab to confirm `filo --mcp` responds with live tool counts and sample hits in `< 50 ms`.
5. Restart your AI app (or reload MCP servers in Cursor/Windsurf) to activate the tools.

> Fi/o merges the `"filo"` entry into each client's `mcpServers` map non-destructively without touching any other MCP servers you already use.

---

## Option B: 1-Line CLI Setup (Claude Code)

```bash
claude mcp add filo -- /Applications/Filo.app/Contents/MacOS/filo --mcp
```

Verify inside Claude Code:

```bash
claude mcp list
```

---

## Option C: Manual Config (Any MCP-Compatible Client)

Add the snippet below to your client's config file:

- **Claude Desktop (macOS):** `~/Library/Application Support/Claude/claude_desktop_config.json`
- **Claude Code:** `~/.claude.json`
- **Cursor:** `~/.cursor/mcp.json`
- **Windsurf:** `~/.codeium/windsurf/mcp_config.json`
- **Antigravity:** `~/.gemini/antigravity/mcp_config.json`

```json
{
  "mcpServers": {
    "filo": {
      "command": "/Applications/Filo.app/Contents/MacOS/filo",
      "args": ["--mcp"]
    }
  }
}
```

### Optional Localhost HTTP Mode (`127.0.0.1`) & Standalone CLI Flags
For browser extensions or custom Python/TypeScript workflows:
- Toggle **Localhost HTTP Listener** ON inside **Command Center → MCP** (`http://127.0.0.1:3791`), OR launch standalone headless HTTP directly via:
  ```bash
  /Applications/Filo.app/Contents/MacOS/filo --mcp --http 3791 --scope ~/Documents/Finance
  ```
- Inspect machine-readable tool schemas at any time:
  ```bash
  /Applications/Filo.app/Contents/MacOS/filo --mcp-manifest
  ```
- Health check: `GET http://127.0.0.1:3791/health` · Direct REST tool call: `POST http://127.0.0.1:3791/v1/call`.

---

## Available MCP Tools (7 Read-Only Tools)

### 1. `search_local_files`
Searches indexed filenames, Excel/CSV row cells, PDF text, OCR receipt/screenshot text, and semantic embeddings.

| Parameter | Type | Default | Notes |
|---|---|---|---|
| `query` | `string` | *(required)* | Filename, natural-language date/type query, or exact spreadsheet cell ID (e.g. `"8849"`). |
| `mode` | `"hybrid" \| "exact" \| "semantic"` | `"hybrid"` | Use `"exact"` for `< 2 ms` sub-millisecond ID/cell lookups, `"hybrid"` for full fusion. |
| `limit` | `integer` (`1..20`) | `5` | Max results returned. |

### 2. `get_file_handle`
Verifies read-only readability (`File::open`) and returns the canonical local file path and metadata for a `fileId` returned by `search_local_files`.

| Parameter | Type | Notes |
|---|---|---|
| `file_id` | `string` | ID from `search_local_files`. |

### 3. `read_file_excerpt`
Returns ordered, clean indexed text chunks from PDFs, Markdown, Office docs, or OCR receipts without streaming raw binary blobs into the context window.

| Parameter | Type | Default | Notes |
|---|---|---|---|
| `file_id` | `string` | *(required)* | ID from `search_local_files`. |
| `chunk_offset` | `integer` | `0` | Starting chunk offset. |
| `max_chunks` | `integer` (`1..10`) | `3` | Max sequential chunks to return. |

### 4. `read_spreadsheet_rows`
Reads matching indexed rows (`sheet`, `row`, `col`, cell text) inside any `.xlsx`, `.xls`, or `.csv` workbook.

| Parameter | Type | Default | Notes |
|---|---|---|---|
| `file_id` | `string` | *(required)* | ID from `search_local_files`. |
| `filter` | `string` | *(all rows)* | Optional text or cell value filter. |
| `limit` | `integer` (`1..50`) | `15` | Max rows returned. |

### 5. `list_recent_files`
Lists the most recently modified indexed files across your permitted folders, optionally filtered by extension or folder substring.

| Parameter | Type | Default | Notes |
|---|---|---|---|
| `limit` | `integer` (`1..50`) | `10` | Max files to list. |
| `extension` | `string` | *(all types)* | Optional lowercase extension filter (`pdf`, `xlsx`, `md`, `png`). |
| `folder` | `string` | *(all folders)* | Optional folder path substring filter. |

### MCP Resource URIs (`resources/list` & `resources/read`)
Fi/o also exposes recent indexed files as readable `filo://file/<file_id>` MCP resources for agent clients that attach context via resource URIs.

---

## Example Prompts to Try Right Away

- *"Use Filo to find invoice 8849 inside my local spreadsheets and summarize that row."*
- *"Search Filo for screenshots from yesterday in Downloads and pull the receipt total."*
- *"Ask Filo for the last Excel file I edited and inspect its sheet headers."*
- *"Locate my signed vendor agreement PDF via Filo and check its local path."*

---

## Smoke-Test From Terminal

Verify the MCP server directly over `stdio`:

```bash
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_local_files","arguments":{"query":"8849","mode":"exact","limit":3}}}\n' | /Applications/Filo.app/Contents/MacOS/filo --mcp
```

---

## Troubleshooting

1. **Client says `filo` tools not found after clicking Add:** Quit and relaunch Claude Desktop / Cursor / Windsurf completely (`Cmd+Q`) so it reloads its MCP config file.
2. **Search returns fewer files than expected:** Open **Fi/o Command Center → Folders** and confirm **Full Disk Access** (or `Downloads` / `Desktop` / `Documents`) is enabled for Fi/o.
3. **Database concurrency while Fi/o UI is running:** `filo --mcp` opens `filo.db` read-only over SQLite WAL (`PRAGMA query_only`), so queries work seamlessly even while background indexing runs.
