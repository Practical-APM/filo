//! Local Model Context Protocol (MCP) server (`filo --mcp` over `stdio` + opt-in `127.0.0.1`).
//!
//! Golden-Standard Coworker Layer:
//! - 7 strictly read-only tools (`search_local_files`, `get_file_handle`, `read_file_excerpt`,
//!   `read_spreadsheet_rows`, `list_recent_files`, `get_document_outline`, `read_files_batch`)
//! - Structured provenance citations (`filename`, `sheet`, `row`, `chunkIndex`, `uri`)
//! - Optional folder-scope least privilege (`allowed_folders`) & append-only JSONL audit trail
//! - Cross-framework HTTP REST (`/v1/call`, `/manifest.json`, `/mcp`) + authenticated MV3 browser
//!   extension handoff endpoint (`/v1/handoff/latest`).

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::db::Database;
use crate::embeddings::EmbeddingEngine;
use crate::guardrails::is_sensitive_path;
use crate::platform::verify_readable;
use crate::search::{search_hybrid_with_options, SearchMode, SearchOptions};

const MAX_EXTENSION_HANDOFF_FILE_BYTES: u64 = 25 * 1024 * 1024;

/// Primary MCP transport uses `filo --mcp` over `stdio`.
/// An optional `127.0.0.1` listener may be enabled in tray settings (off by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpConfig {
    pub stdio_enabled: bool,
    pub localhost_listener_enabled: bool,
    pub localhost_port: u16,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            stdio_enabled: true,
            localhost_listener_enabled: false,
            localhost_port: 3791,
        }
    }
}

/// Optional least-privilege policy and audit trail configuration for an MCP server instance.
#[derive(Debug, Clone)]
pub struct McpPolicy {
    pub allowed_folders: Vec<String>,
    pub audit_log_path: Option<PathBuf>,
    /// Default ON: blocks sensitive keys, `.ssh`, `Passwords`, `*credentials*`, `*secret*`, `*seed*` from agents.
    pub sensitive_guardrail: bool,
    pub custom_blocked_terms: Vec<String>,
}

impl Default for McpPolicy {
    fn default() -> Self {
        Self {
            allowed_folders: Vec::new(),
            audit_log_path: None,
            sensitive_guardrail: true,
            custom_blocked_terms: Vec::new(),
        }
    }
}

impl McpPolicy {
    pub fn is_record_allowed(&self, uri: &str, filename: &str) -> bool {
        if !is_uri_in_scope(uri, &self.allowed_folders) {
            return false;
        }
        if self.sensitive_guardrail && is_sensitive_path(uri, filename, &self.custom_blocked_terms)
        {
            return false;
        }
        true
    }
}

/// One staged local file queued for Track C Chrome/Edge MV3 browser extension injection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedBrowserFile {
    pub file_id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub local_path: String,
}

/// Pending Track C handoff batch waiting on localhost for the browser extension.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedHandoffBatch {
    pub batch_id: String,
    pub created_at_ms: u64,
    pub target_app: Option<String>,
    pub files: Vec<StagedBrowserFile>,
}

/// Shared runtime state held by the optional `127.0.0.1` listener.
#[derive(Debug)]
pub struct McpHttpSharedState {
    pub policy: Mutex<McpPolicy>,
    pub bridge_token: String,
    pub pending_handoff: Mutex<Option<StagedHandoffBatch>>,
}

pub fn generate_ephemeral_token() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    let rng = SystemRandom::new();
    if rng.fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        return format!("filo-{nanos:032x}");
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl McpHttpSharedState {
    pub fn new(policy: McpPolicy, bridge_token: String) -> Self {
        let token = if bridge_token.trim().is_empty() {
            generate_ephemeral_token()
        } else {
            bridge_token.trim().to_string()
        };
        Self {
            policy: Mutex::new(policy),
            bridge_token: token,
            pending_handoff: Mutex::new(None),
        }
    }
}

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
}

fn normalize_path_prefix(raw: &str) -> String {
    let trimmed = raw.trim().replace('\\', "/");
    trimmed.trim_end_matches('/').to_ascii_lowercase()
}

fn canonicalize_for_scope(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let path = Path::new(trimmed);
    if let Ok(canon) = fs::canonicalize(path) {
        return canon.to_string_lossy().to_string();
    }
    trimmed.to_string()
}

/// Check whether an indexed file URI falls within the configured MCP folder policy.
/// Resolves filesystem symlinks via `canonicalize` so symlinks never escape allowed folders.
/// Empty `allowed_folders` permits all indexed folders.
pub fn is_uri_in_scope(uri: &str, allowed_folders: &[String]) -> bool {
    if allowed_folders.is_empty() {
        return true;
    }
    let resolved_uri = canonicalize_for_scope(uri);
    let norm_uri = normalize_path_prefix(&resolved_uri);
    allowed_folders.iter().any(|folder| {
        let resolved_folder = canonicalize_for_scope(folder);
        let prefix = normalize_path_prefix(&resolved_folder);
        if prefix.is_empty() {
            return true;
        }
        norm_uri == prefix || norm_uri.starts_with(&format!("{prefix}/"))
    })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn append_audit_event(
    policy: &McpPolicy,
    tool: &str,
    summary: &str,
    file_ids: &[String],
    result_count: usize,
) {
    let Some(ref path) = policy.audit_log_path else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let entry = json!({
        "timestampMs": now_ms(),
        "tool": tool,
        "summary": summary,
        "fileIds": file_ids,
        "resultCount": result_count,
    });
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{entry}");
    }
}

fn append_denied_audit_event(policy: &McpPolicy, tool: &str, target: &str, reason: &str) {
    let Some(ref path) = policy.audit_log_path else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let entry = json!({
        "timestampMs": now_ms(),
        "tool": tool,
        "target": target,
        "denied": true,
        "reason": reason,
        "resultCount": 0,
    });
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{entry}");
    }
}

/// Read the latest MCP audit trail events (newest first) for Command Center compliance inspection.
pub fn read_mcp_audit_logs(path: &Path, limit: usize) -> Vec<Value> {
    use std::io::{Read as _, Seek as _, SeekFrom};

    const TAIL_BYTES: u64 = 128 * 1024;
    let Ok(mut file) = fs::File::open(path) else {
        return Vec::new();
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let truncated = len > TAIL_BYTES;
    if truncated && file.seek(SeekFrom::End(-(TAIL_BYTES as i64))).is_err() {
        return Vec::new();
    }
    let mut raw = String::new();
    if file.read_to_string(&mut raw).is_err() {
        return Vec::new();
    }
    let slice = if truncated {
        raw.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        raw.as_str()
    };
    let mut rows: Vec<Value> = slice
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .collect();
    rows.reverse();
    rows.truncate(limit.clamp(1, 200));
    rows
}

fn format_citation(filename: &str, detail: &str) -> String {
    if detail.trim().is_empty() {
        filename.to_string()
    } else {
        format!("{filename} · {}", detail.trim())
    }
}

/// Canonical 7-tool MCP definition catalog (strictly read-only).
pub fn mcp_tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "search_local_files",
                "description": "Search local files by filename, exact spreadsheet cell value, OCR text inside images/PDFs, date/folder intent, or semantic meaning.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": {
                            "type": "string",
                            "description": "Natural language query, filename, or exact ID/cell value."
                        },
                        "mode": {
                            "type": "string",
                            "enum": ["hybrid", "exact", "semantic"],
                            "default": "hybrid"
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 20,
                            "default": 5
                        }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "get_file_handle",
                "description": "Return the verified, read-only local path, size, and metadata for a file ID returned by search_local_files.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file_id": { "type": "string" }
                    },
                    "required": ["file_id"]
                }
            },
            {
                "name": "read_file_excerpt",
                "description": "Read paginated indexed text/PDF/OCR chunks for a file ID safely in read-only mode with chunk provenance citations.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file_id": { "type": "string" },
                        "chunk_offset": { "type": "integer", "minimum": 0, "default": 0 },
                        "max_chunks": { "type": "integer", "minimum": 1, "maximum": 10, "default": 3 }
                    },
                    "required": ["file_id"]
                }
            },
            {
                "name": "read_spreadsheet_rows",
                "description": "Inspect matching sheet tabs, rows, and column cell values inside an indexed Excel/CSV workbook with row citations.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file_id": { "type": "string" },
                        "filter": { "type": "string", "description": "Optional text or cell value to filter rows." },
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 15 }
                    },
                    "required": ["file_id"]
                }
            },
            {
                "name": "list_recent_files",
                "description": "List the user's most recently edited indexed local files, optionally filtered by extension or folder substring.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "limit": { "type": "integer", "minimum": 1, "maximum": 50, "default": 10 },
                        "extension": { "type": "string" },
                        "folder": { "type": "string" }
                    }
                }
            },
            {
                "name": "get_document_outline",
                "description": "Inspect a file's structure (Excel sheet tabs & row counts, or document chunk count & section headings) in one fast call before reading excerpts.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file_id": { "type": "string" }
                    },
                    "required": ["file_id"]
                }
            },
            {
                "name": "read_files_batch",
                "description": "Read concise excerpts or matching spreadsheet rows across 1 to 5 file IDs in one turn for multi-document cross-checking.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "file_ids": {
                            "type": "array",
                            "items": { "type": "string" },
                            "minItems": 1,
                            "maxItems": 5
                        },
                        "max_chunks_per_file": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 5,
                            "default": 2
                        }
                    },
                    "required": ["file_ids"]
                }
            }
        ]
    })
}

/// Machine-readable standalone MCP manifest (`filo --mcp-manifest` & `GET /manifest.json`).
pub fn mcp_manifest(http_port: u16) -> Value {
    json!({
        "name": "filo-mcp",
        "displayName": "Fi/o Local Context Server",
        "version": env!("CARGO_PKG_VERSION"),
        "protocolVersion": "2024-11-05",
        "readOnly": true,
        "cloudUploads": false,
        "transports": {
            "stdio": {
                "command": "filo",
                "args": ["--mcp"],
                "optionalFlags": ["--scope <folder_path>", "--http [port]"]
            },
            "http": {
                "baseUrl": format!("http://127.0.0.1:{http_port}"),
                "health": "/health",
                "manifest": "/manifest.json",
                "jsonRpc": "/mcp",
                "restCall": "/v1/call"
            }
        },
        "resources": {
            "uriScheme": "filo://file/{file_id}",
            "methods": ["resources/list", "resources/read"]
        },
        "sdks": {
            "typescript": "@filo/mcp-client",
            "python": "filo-mcp"
        },
        "tools": mcp_tools_list()["tools"]
    })
}

/// Process a single MCP JSON-RPC 2.0 request using default unrestricted indexed scope.
pub fn handle_mcp_request(
    raw_line: &str,
    db: &Database,
    embedder: Option<&EmbeddingEngine>,
) -> Option<String> {
    handle_mcp_request_with_policy(raw_line, db, embedder, &McpPolicy::default())
}

/// Process a single MCP JSON-RPC 2.0 request enforcing `McpPolicy` (folder scope + audit log).
pub fn handle_mcp_request_with_policy(
    raw_line: &str,
    db: &Database,
    embedder: Option<&EmbeddingEngine>,
    policy: &McpPolicy,
) -> Option<String> {
    let req: JsonRpcRequest = match serde_json::from_str(raw_line) {
        Ok(r) => r,
        Err(err) => {
            let resp = JsonRpcResponse {
                jsonrpc: "2.0",
                id: Value::Null,
                result: None,
                error: Some(json!({ "code": -32700, "message": format!("parse error: {err}") })),
            };
            return serde_json::to_string(&resp).ok();
        }
    };

    // JSON-RPC notifications have no `id` and expect no response.
    let id = req.id?;

    let response = match req.method.as_str() {
        "initialize" => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {
                    "tools": {},
                    "resources": {}
                },
                "serverInfo": {
                    "name": "filo",
                    "version": env!("CARGO_PKG_VERSION")
                }
            })),
            error: None,
        },
        "ping" => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(json!({})),
            error: None,
        },
        "tools/list" => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(mcp_tools_list()),
            error: None,
        },
        "resources/list" => {
            let items = db
                .list_recent_files(30, None, None)
                .unwrap_or_default()
                .into_iter()
                .filter(|r| policy.is_record_allowed(&r.uri, &r.filename))
                .take(15)
                .map(|r| {
                    json!({
                        "uri": format!("filo://file/{}", r.id),
                        "name": r.filename,
                        "description": r.uri,
                        "mimeType": "text/plain"
                    })
                })
                .collect::<Vec<_>>();
            JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({ "resources": items })),
                error: None,
            }
        }
        "resources/read" => {
            let uri = req.params.get("uri").and_then(Value::as_str).unwrap_or("");
            let file_id = uri.strip_prefix("filo://file/").unwrap_or("");
            match (
                db.get_file_by_id(file_id),
                db.read_file_chunks(file_id, 0, 10),
            ) {
                (Ok(Some(rec)), Ok((_total, chunks)))
                    if policy.is_record_allowed(&rec.uri, &rec.filename) =>
                {
                    append_audit_event(
                        policy,
                        "resources/read",
                        &rec.filename,
                        std::slice::from_ref(&rec.id),
                        chunks.len(),
                    );
                    let body = chunks
                        .into_iter()
                        .map(|(_, c)| {
                            if policy.sensitive_guardrail {
                                crate::guardrails::scrub_secrets(&c)
                            } else {
                                c
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "contents": [{
                                "uri": uri,
                                "mimeType": "text/plain",
                                "text": format!("# {} ({})\n\n{}", rec.filename, rec.uri, body)
                            }]
                        })),
                        error: None,
                    }
                }
                (Ok(Some(_)), _) => {
                    append_denied_audit_event(
                        policy,
                        "resources/read",
                        uri,
                        "outside_allowed_folders",
                    );
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: None,
                        error: Some(
                            json!({ "code": -32001, "message": "file outside allowed MCP folder scope" }),
                        ),
                    }
                }
                _ => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32002, "message": format!("resource not found: {uri}") }),
                    ),
                },
            }
        }
        "tools/call" => handle_tool_call(id, &req.params, db, embedder, policy),
        other => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(json!({ "code": -32601, "message": format!("method not found: {other}") })),
        },
    };

    serde_json::to_string(&response).ok()
}

fn scrub_json_text_fields(val: &mut Value) {
    match val {
        Value::String(s) => *s = crate::guardrails::scrub_secrets(s),
        Value::Array(items) => {
            for item in items {
                scrub_json_text_fields(item);
            }
        }
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                if matches!(
                    k.as_str(),
                    "fileId" | "filename" | "extension" | "uri" | "sourceType"
                ) {
                    continue;
                }
                scrub_json_text_fields(v);
            }
        }
        _ => {}
    }
}

fn scope_denied_response(
    policy: &McpPolicy,
    id: Value,
    tool: &str,
    file_id: &str,
) -> JsonRpcResponse {
    append_denied_audit_event(policy, tool, file_id, "outside_allowed_folders");
    JsonRpcResponse {
        jsonrpc: "2.0",
        id,
        result: Some(json!({
            "isError": true,
            "content": [{ "type": "text", "text": format!("Access denied: {file_id} is outside allowed MCP folders") }]
        })),
        error: None,
    }
}

fn handle_tool_call(
    id: Value,
    params: &Value,
    db: &Database,
    embedder: Option<&EmbeddingEngine>,
    policy: &McpPolicy,
) -> JsonRpcResponse {
    let tool_name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match tool_name {
        "search_local_files" => {
            let Some(query) = args.get("query").and_then(Value::as_str) else {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32602, "message": "missing required parameter: query" }),
                    ),
                };
            };
            let mode = match args.get("mode").and_then(Value::as_str) {
                Some("exact") => SearchMode::Exact,
                Some("semantic") => SearchMode::Semantic,
                _ => SearchMode::Hybrid,
            };
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(5)
                .clamp(1, 20) as usize;
            let raw_limit = if policy.allowed_folders.is_empty() && !policy.sensitive_guardrail {
                limit
            } else {
                (limit * 3).min(40)
            };

            let search_opts = SearchOptions {
                target_app: None,
                sensitive_guardrail: policy.sensitive_guardrail,
                custom_blocked_terms: policy.custom_blocked_terms.clone(),
                screen_context: None,
            };
            match search_hybrid_with_options(
                db.conn(),
                query,
                mode,
                embedder,
                raw_limit,
                &search_opts,
            ) {
                Ok(mut results) => {
                    results.retain(|r| policy.is_record_allowed(&r.uri, &r.filename));
                    results.truncate(limit);
                    if policy.sensitive_guardrail {
                        for r in &mut results {
                            r.snippet = crate::guardrails::scrub_secrets(&r.snippet);
                        }
                    }
                    let ids: Vec<String> = results.iter().map(|r| r.file_id.clone()).collect();
                    append_audit_event(policy, "search_local_files", query, &ids, results.len());
                    let citations: Vec<Value> = results
                        .iter()
                        .map(|r| {
                            json!({
                                "fileId": r.file_id,
                                "citation": format_citation(&r.filename, &r.snippet),
                                "uri": r.uri,
                                "modifiedAt": r.modified_at
                            })
                        })
                        .collect();
                    let payload = json!({ "results": results, "citations": citations });
                    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": payload
                        })),
                        error: None,
                    }
                }
                Err(err) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32000, "message": err.to_string() })),
                },
            }
        }
        "get_file_handle" => {
            let Some(file_id) = args.get("file_id").and_then(Value::as_str) else {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32602, "message": "missing required parameter: file_id" }),
                    ),
                };
            };

            match db.get_file_by_id(file_id) {
                Ok(Some(record)) => {
                    if !policy.is_record_allowed(&record.uri, &record.filename) {
                        return scope_denied_response(policy, id, "get_file_handle", file_id);
                    }
                    let local_path = record
                        .local_cache_path
                        .clone()
                        .unwrap_or_else(|| record.uri.clone());
                    let readable = verify_readable(Path::new(&local_path));
                    append_audit_event(
                        policy,
                        "get_file_handle",
                        &record.filename,
                        std::slice::from_ref(&record.id),
                        1,
                    );
                    let payload = json!({
                        "fileId": record.id,
                        "filename": record.filename,
                        "extension": record.extension,
                        "uri": record.uri,
                        "localPath": local_path,
                        "sizeBytes": record.size_bytes,
                        "modifiedAt": record.modified_at,
                        "sourceType": record.source_type,
                        "readOnlyVerified": readable
                    });
                    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": payload
                        })),
                        error: None,
                    }
                }
                Ok(None) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": format!("File not found: {file_id}") }]
                    })),
                    error: None,
                },
                Err(err) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32000, "message": err.to_string() })),
                },
            }
        }
        "read_file_excerpt" => {
            let Some(file_id) = args.get("file_id").and_then(Value::as_str) else {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32602, "message": "missing required parameter: file_id" }),
                    ),
                };
            };
            let offset = args
                .get("chunk_offset")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let max_chunks = args
                .get("max_chunks")
                .and_then(Value::as_u64)
                .unwrap_or(3)
                .clamp(1, 10) as usize;

            match (
                db.get_file_by_id(file_id),
                db.read_file_chunks(file_id, offset, max_chunks),
            ) {
                (Ok(Some(rec)), Ok((total, chunks))) => {
                    if !policy.is_record_allowed(&rec.uri, &rec.filename) {
                        return scope_denied_response(policy, id, "read_file_excerpt", file_id);
                    }
                    append_audit_event(
                        policy,
                        "read_file_excerpt",
                        &rec.filename,
                        std::slice::from_ref(&rec.id),
                        chunks.len(),
                    );
                    let fname = rec.filename.clone();
                    let chunks = chunks
                        .into_iter()
                        .map(|(idx, content)| {
                            let safe_content = if policy.sensitive_guardrail {
                                crate::guardrails::scrub_secrets(&content)
                            } else {
                                content
                            };
                            json!({
                                "index": idx,
                                "citation": format!("{fname} · chunk #{idx}"),
                                "content": safe_content
                            })
                        })
                        .collect::<Vec<_>>();
                    let payload = json!({
                        "fileId": rec.id,
                        "filename": fname,
                        "uri": rec.uri,
                        "totalChunks": total,
                        "chunkOffset": offset,
                        "chunks": chunks
                    });
                    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": payload
                        })),
                        error: None,
                    }
                }
                (Ok(None), _) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": format!("File not found: {file_id}") }]
                    })),
                    error: None,
                },
                (Err(err), _) | (_, Err(err)) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32000, "message": err.to_string() })),
                },
            }
        }
        "read_spreadsheet_rows" => {
            let Some(file_id) = args.get("file_id").and_then(Value::as_str) else {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32602, "message": "missing required parameter: file_id" }),
                    ),
                };
            };
            let filter = args.get("filter").and_then(Value::as_str);
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(15)
                .clamp(1, 50) as usize;
            let rec = match db.get_file_by_id(file_id) {
                Ok(Some(r)) => {
                    if !policy.is_record_allowed(&r.uri, &r.filename) {
                        return scope_denied_response(policy, id, "read_spreadsheet_rows", file_id);
                    }
                    r
                }
                Ok(None) => {
                    return JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "isError": true,
                            "content": [{ "type": "text", "text": format!("File not found: {file_id}") }]
                        })),
                        error: None,
                    };
                }
                Err(err) => {
                    return JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: None,
                        error: Some(json!({ "code": -32000, "message": err.to_string() })),
                    };
                }
            };
            match db.read_spreadsheet_rows(file_id, filter, limit) {
                Ok(rows) => {
                    append_audit_event(
                        policy,
                        "read_spreadsheet_rows",
                        &rec.filename,
                        std::slice::from_ref(&rec.id),
                        rows.len(),
                    );
                    let payload = json!({
                        "fileId": file_id,
                        "filename": rec.filename,
                        "uri": rec.uri,
                        "rows": rows.into_iter().map(|(location, cells)| {
                            let mut cells_val = serde_json::to_value(&cells).unwrap_or(Value::Null);
                            if policy.sensitive_guardrail {
                                scrub_json_text_fields(&mut cells_val);
                            }
                            json!({
                                "location": location,
                                "citation": format_citation(&rec.filename, &location),
                                "cells": cells_val
                            })
                        }).collect::<Vec<_>>()
                    });
                    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": payload
                        })),
                        error: None,
                    }
                }
                Err(err) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32000, "message": err.to_string() })),
                },
            }
        }
        "list_recent_files" => {
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(10)
                .clamp(1, 50) as usize;
            let extension = args.get("extension").and_then(Value::as_str);
            let folder = args.get("folder").and_then(Value::as_str);
            let fetch_limit = if policy.allowed_folders.is_empty() && !policy.sensitive_guardrail {
                limit
            } else {
                50
            };
            match db.list_recent_files(fetch_limit, extension, folder) {
                Ok(mut records) => {
                    records.retain(|r| policy.is_record_allowed(&r.uri, &r.filename));
                    records.truncate(limit);
                    let ids: Vec<String> = records.iter().map(|r| r.id.clone()).collect();
                    append_audit_event(
                        policy,
                        "list_recent_files",
                        extension.unwrap_or("all"),
                        &ids,
                        records.len(),
                    );
                    let payload = json!({ "files": records });
                    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": payload
                        })),
                        error: None,
                    }
                }
                Err(err) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32000, "message": err.to_string() })),
                },
            }
        }
        "get_document_outline" => {
            let Some(file_id) = args.get("file_id").and_then(Value::as_str) else {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32602, "message": "missing required parameter: file_id" }),
                    ),
                };
            };
            match db.get_document_outline(file_id) {
                Ok(Some(outline)) => {
                    if !policy.is_record_allowed(&outline.record.uri, &outline.record.filename) {
                        return scope_denied_response(policy, id, "get_document_outline", file_id);
                    }
                    append_audit_event(
                        policy,
                        "get_document_outline",
                        &outline.record.filename,
                        std::slice::from_ref(&outline.record.id),
                        1,
                    );
                    let mut payload = serde_json::to_value(&outline).unwrap_or_default();
                    if policy.sensitive_guardrail {
                        scrub_json_text_fields(&mut payload);
                    }
                    let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
                    JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": payload
                        })),
                        error: None,
                    }
                }
                Ok(None) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "isError": true,
                        "content": [{ "type": "text", "text": format!("File not found: {file_id}") }]
                    })),
                    error: None,
                },
                Err(err) => JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(json!({ "code": -32000, "message": err.to_string() })),
                },
            }
        }
        "read_files_batch" => {
            let Some(file_ids_val) = args.get("file_ids").and_then(Value::as_array) else {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(
                        json!({ "code": -32602, "message": "missing required array parameter: file_ids" }),
                    ),
                };
            };
            let max_chunks = args
                .get("max_chunks_per_file")
                .and_then(Value::as_u64)
                .unwrap_or(2)
                .clamp(1, 5) as usize;
            let file_ids: Vec<String> = file_ids_val
                .iter()
                .filter_map(Value::as_str)
                .take(5)
                .map(ToString::to_string)
                .collect();

            let mut documents = Vec::with_capacity(file_ids.len());
            let mut accessed_ids = Vec::new();
            for fid in &file_ids {
                if let Ok(Some(rec)) = db.get_file_by_id(fid) {
                    if !policy.is_record_allowed(&rec.uri, &rec.filename) {
                        append_denied_audit_event(
                            policy,
                            "read_files_batch",
                            fid,
                            "outside_allowed_folders",
                        );
                        documents.push(json!({ "fileId": fid, "error": "outside_scope" }));
                        continue;
                    }
                    accessed_ids.push(rec.id.clone());
                    let chunks = db
                        .read_file_chunks(fid, 0, max_chunks)
                        .map(|(_, c)| c)
                        .unwrap_or_default();
                    let is_sheet = matches!(
                        rec.extension.to_ascii_lowercase().as_str(),
                        "xlsx" | "xls" | "ods" | "csv" | "tsv"
                    );
                    let sheet_rows = if is_sheet || chunks.is_empty() {
                        db.read_spreadsheet_rows(fid, None, 10).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let fname = rec.filename.clone();
                    documents.push(json!({
                        "fileId": rec.id,
                        "filename": fname,
                        "uri": rec.uri,
                        "chunks": chunks.into_iter().map(|(idx, content)| {
                            let safe_content = if policy.sensitive_guardrail {
                                crate::guardrails::scrub_secrets(&content)
                            } else {
                                content
                            };
                            json!({
                                "index": idx,
                                "citation": format!("{fname} · chunk #{idx}"),
                                "content": safe_content
                            })
                        }).collect::<Vec<_>>(),
                        "spreadsheetRows": sheet_rows.into_iter().map(|(loc, cells)| {
                            let mut cells_val = serde_json::to_value(&cells).unwrap_or(Value::Null);
                            if policy.sensitive_guardrail {
                                scrub_json_text_fields(&mut cells_val);
                            }
                            json!({
                                "location": loc,
                                "citation": format_citation(&fname, &loc),
                                "cells": cells_val
                            })
                        }).collect::<Vec<_>>()
                    }));
                } else {
                    documents.push(json!({ "fileId": fid, "error": "not_found" }));
                }
            }
            append_audit_event(
                policy,
                "read_files_batch",
                &format!("{} files", accessed_ids.len()),
                &accessed_ids,
                documents.len(),
            );
            let payload = json!({ "documents": documents });
            let text = serde_json::to_string_pretty(&payload).unwrap_or_default();
            JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "content": [{ "type": "text", "text": text }],
                    "structuredContent": payload
                })),
                error: None,
            }
        }
        unknown => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(json!({ "code": -32602, "message": format!("unknown tool: {unknown}") })),
        },
    }
}

/// Run the blocking `filo --mcp` JSON-RPC server over `stdio`.
pub fn run_mcp_stdio(db_path: &Path, models_dir: &Path) -> crate::Result<()> {
    run_mcp_stdio_with_policy(db_path, models_dir, McpPolicy::default())
}

/// Run `filo --mcp` over `stdio` enforcing an explicit folder-scope & audit policy.
pub fn run_mcp_stdio_with_policy(
    db_path: &Path,
    models_dir: &Path,
    policy: McpPolicy,
) -> crate::Result<()> {
    let db = Database::open(db_path)?;
    let _ = db.configure_read_only();
    let embedder = Arc::new(EmbeddingEngine::new(models_dir));
    let stop_watchdog = Arc::new(AtomicBool::new(false));
    let wd_stop = Arc::clone(&stop_watchdog);
    let wd_embedder = Arc::clone(&embedder);
    let watchdog = std::thread::Builder::new()
        .name("filo-mcp-idle-watchdog".to_string())
        .spawn(move || {
            let mut ticks = 0u32;
            while !wd_stop.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(500));
                ticks += 1;
                if ticks >= 30 {
                    ticks = 0;
                    let _ = wd_embedder.maybe_unload_idle();
                }
            }
        })
        .ok();

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();

    let mut line = String::new();
    loop {
        line.clear();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(reply) =
            handle_mcp_request_with_policy(trimmed, &db, Some(embedder.as_ref()), &policy)
        {
            writeln!(writer, "{reply}")?;
            writer.flush()?;
        }
    }
    stop_watchdog.store(true, Ordering::Release);
    if let Some(handle) = watchdog {
        let _ = handle.join();
    }
    Ok(())
}

/// Run standalone blocking HTTP/REST/MCP listener (`filo --mcp --http [port]`).
pub fn run_mcp_http_blocking(
    db_path: PathBuf,
    models_dir: PathBuf,
    port: u16,
    policy: McpPolicy,
    bridge_token: String,
) -> crate::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let shared = Arc::new(McpHttpSharedState::new(policy, bridge_token));
    let db = Database::open(&db_path)?;
    let _ = db.configure_read_only();
    let embedder = EmbeddingEngine::new(&models_dir);
    let mut idle_ticks: u32 = 0;
    listener.set_nonblocking(true)?;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                idle_ticks = 0;
                let _ = handle_http_connection(stream, &db, &embedder, port, &shared);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                idle_ticks = idle_ticks.saturating_add(1);
                if idle_ticks >= 250 {
                    idle_ticks = 0;
                    embedder.maybe_unload_idle();
                }
                thread::sleep(Duration::from_millis(60));
            }
            Err(_) => break,
        }
    }
    Ok(())
}

/// Handle for the opt-in local-only `127.0.0.1` MCP + Track C extension listener.
pub struct McpHttpHandle {
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    shared: Arc<McpHttpSharedState>,
}

impl McpHttpHandle {
    pub fn start(db_path: PathBuf, models_dir: PathBuf, port: u16) -> crate::Result<Self> {
        Self::start_with_policy(
            db_path,
            models_dir,
            port,
            McpPolicy::default(),
            String::new(),
        )
    }

    pub fn start_with_policy(
        db_path: PathBuf,
        models_dir: PathBuf,
        port: u16,
        policy: McpPolicy,
        bridge_token: String,
    ) -> crate::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop_flag);
        let shared = Arc::new(McpHttpSharedState::new(policy, bridge_token));
        let worker_shared = Arc::clone(&shared);

        let worker = thread::Builder::new()
            .name("filo-mcp-localhost".to_string())
            .spawn(move || {
                let db = Arc::new(Mutex::new(match Database::open(&db_path) {
                    Ok(d) => {
                        let _ = d.configure_read_only();
                        d
                    }
                    Err(_) => return,
                }));
                let embedder = Arc::new(EmbeddingEngine::new(&models_dir));
                let active_workers = Arc::new(std::sync::atomic::AtomicUsize::new(0));
                let mut idle_ticks: u32 = 0;
                while !worker_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            idle_ticks = 0;
                            if active_workers.load(Ordering::Relaxed) < 8 {
                                let w_count = Arc::clone(&active_workers);
                                w_count.fetch_add(1, Ordering::AcqRel);
                                let db_c = Arc::clone(&db);
                                let emb_c = Arc::clone(&embedder);
                                let shared_c = Arc::clone(&worker_shared);
                                let _ = thread::Builder::new()
                                    .name("filo-mcp-conn".to_string())
                                    .spawn(move || {
                                        if let Ok(db_guard) = db_c.lock() {
                                            let _ = handle_http_connection(
                                                stream, &db_guard, &emb_c, port, &shared_c,
                                            );
                                        }
                                        w_count.fetch_sub(1, Ordering::AcqRel);
                                    });
                            } else if let Ok(db_guard) = db.lock() {
                                let _ = handle_http_connection(
                                    stream,
                                    &db_guard,
                                    &embedder,
                                    port,
                                    &worker_shared,
                                );
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            idle_ticks = idle_ticks.saturating_add(1);
                            if idle_ticks >= 375 {
                                idle_ticks = 0;
                                embedder.maybe_unload_idle();
                            }
                            thread::sleep(Duration::from_millis(40));
                        }
                        Err(_) => break,
                    }
                }
            })?;

        Ok(Self {
            stop_flag,
            worker: Some(worker),
            shared,
        })
    }

    pub fn bridge_token(&self) -> &str {
        &self.shared.bridge_token
    }

    pub fn update_policy(&self, policy: McpPolicy) {
        if let Ok(mut g) = self.shared.policy.lock() {
            *g = policy;
        }
    }

    pub fn stage_handoff_batch(&self, batch: StagedHandoffBatch) {
        if let Ok(mut g) = self.shared.pending_handoff.lock() {
            *g = Some(batch);
        }
    }
}

impl Drop for McpHttpHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn is_allowed_loopback_host(host: &str) -> bool {
    let clean = host.trim().to_ascii_lowercase();
    if clean.is_empty() {
        return false;
    }
    let without_port = if clean.starts_with('[') {
        clean.split(']').next().unwrap_or("")
    } else {
        clean.split(':').next().unwrap_or("")
    };
    matches!(without_port, "127.0.0.1" | "localhost" | "[::1" | "::1")
}

fn validated_extension_origin(origin: &str) -> Option<&str> {
    let trimmed = origin.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    for prefix in [
        "chrome-extension://",
        "moz-extension://",
        "safari-web-extension://",
    ] {
        if let Some(id) = lower.strip_prefix(prefix) {
            let valid_id = id.len() >= 4
                && !id.contains('/')
                && !id.contains('?')
                && !id.contains('#')
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            return if valid_id { Some(trimmed) } else { None };
        }
    }
    if lower == "tauri://localhost"
        || lower == "http://tauri.localhost"
        || lower == "https://tauri.localhost"
    {
        Some(trimmed)
    } else {
        None
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() || ab.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &str,
    allowed_origin: Option<&str>,
) -> std::io::Result<()> {
    let cors_headers = if let Some(origin) = allowed_origin {
        format!(
            "Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\nAccess-Control-Allow-Headers: Content-Type, X-Filo-Token, Authorization\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n"
        )
    } else {
        "Vary: Origin\r\n".to_string()
    };
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\n{cors_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(resp.as_bytes())
}

fn handle_http_connection(
    mut stream: TcpStream,
    db: &Database,
    embedder: &EmbeddingEngine,
    port: u16,
    shared: &McpHttpSharedState,
) -> std::io::Result<()> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }

    let mut content_length = 0usize;
    let mut provided_token = String::new();
    let mut host_header = String::new();
    let mut origin_header = String::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            break;
        }
        let trimmed = header.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("x-filo-token") {
                provided_token = v.trim().to_string();
            } else if k.eq_ignore_ascii_case("authorization") && provided_token.is_empty() {
                if let Some(bearer) = v
                    .trim()
                    .strip_prefix("Bearer ")
                    .or_else(|| v.trim().strip_prefix("bearer "))
                {
                    provided_token = bearer.trim().to_string();
                }
            } else if k.eq_ignore_ascii_case("host") {
                host_header = v.trim().to_string();
            } else if k.eq_ignore_ascii_case("origin") {
                origin_header = v.trim().to_string();
            }
        }
    }

    if !is_allowed_loopback_host(&host_header) {
        return write_http_response(
            &mut stream,
            "403 Forbidden",
            "application/json",
            r#"{"error":"invalid loopback Host header"}"#,
            None,
        );
    }

    let validated_origin = if origin_header.is_empty() {
        None
    } else if let Some(allowed) = validated_extension_origin(&origin_header) {
        Some(allowed)
    } else {
        return write_http_response(
            &mut stream,
            "403 Forbidden",
            "application/json",
            r#"{"error":"browser origin not permitted"}"#,
            None,
        );
    };

    if request_line.starts_with("OPTIONS ") {
        return write_http_response(
            &mut stream,
            "204 No Content",
            "text/plain",
            "",
            validated_origin,
        );
    }

    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .split('?')
        .next()
        .unwrap_or("/");

    if request_line.starts_with("GET ") && path == "/health" {
        let body = json!({
            "status": "ok",
            "server": "filo-mcp",
            "version": env!("CARGO_PKG_VERSION"),
            "authRequired": true,
            "toolsCount": 7
        })
        .to_string();
        return write_http_response(
            &mut stream,
            "200 OK",
            "application/json",
            &body,
            validated_origin,
        );
    }

    if !constant_time_eq(&provided_token, &shared.bridge_token) {
        return write_http_response(
            &mut stream,
            "401 Unauthorized",
            "application/json",
            r#"{"error":"valid X-Filo-Token header required"}"#,
            validated_origin,
        );
    }

    if request_line.starts_with("GET ") && path == "/manifest.json" {
        let body = mcp_manifest(port).to_string();
        return write_http_response(
            &mut stream,
            "200 OK",
            "application/json",
            &body,
            validated_origin,
        );
    }

    let policy = shared.policy.lock().map(|g| g.clone()).unwrap_or_default();

    if path == "/v1/handoff/latest" || path == "/v1/handoff/consume" {
        if request_line.starts_with("POST ") && path == "/v1/handoff/consume" {
            if let Ok(mut g) = shared.pending_handoff.lock() {
                *g = None;
            }
            append_audit_event(
                &policy,
                "handoff_consume",
                "cleared browser extension queue",
                &[],
                0,
            );
            return write_http_response(
                &mut stream,
                "200 OK",
                "application/json",
                r#"{"ok":true}"#,
                validated_origin,
            );
        }
        let batch_opt = shared.pending_handoff.lock().ok().and_then(|g| g.clone());
        let Some(batch) = batch_opt else {
            return write_http_response(
                &mut stream,
                "200 OK",
                "application/json",
                r#"{"pending":false,"files":[]}"#,
                validated_origin,
            );
        };
        let mut encoded_files = Vec::new();
        let mut delivered_ids = Vec::new();
        for f in &batch.files {
            if !policy.is_record_allowed(&f.local_path, &f.filename) {
                continue;
            }
            let p = Path::new(&f.local_path);
            if !p.exists() || f.size_bytes > MAX_EXTENSION_HANDOFF_FILE_BYTES {
                continue;
            }
            if let Ok(mut fh) = File::open(p) {
                let mut bytes = Vec::new();
                if fh.read_to_end(&mut bytes).is_ok() {
                    delivered_ids.push(f.file_id.clone());
                    encoded_files.push(json!({
                        "fileId": f.file_id,
                        "filename": f.filename,
                        "mimeType": f.mime_type,
                        "sizeBytes": f.size_bytes,
                        "base64": base64::engine::general_purpose::STANDARD.encode(&bytes),
                    }));
                }
            }
        }
        if !encoded_files.is_empty() {
            append_audit_event(
                &policy,
                "handoff_latest",
                &format!("{} file(s) staged for extension", encoded_files.len()),
                &delivered_ids,
                encoded_files.len(),
            );
        }
        let body = json!({
            "pending": !encoded_files.is_empty(),
            "batchId": batch.batch_id,
            "createdAtMs": batch.created_at_ms,
            "targetApp": batch.target_app,
            "files": encoded_files,
        })
        .to_string();
        return write_http_response(
            &mut stream,
            "200 OK",
            "application/json",
            &body,
            validated_origin,
        );
    }

    let mut body_buf = vec![0u8; content_length.min(1024 * 1024)];
    if content_length > 0 {
        reader.read_exact(&mut body_buf)?;
    }
    let body_str = String::from_utf8_lossy(&body_buf);

    if path == "/v1/call" {
        let parsed: Value = serde_json::from_str(body_str.trim()).unwrap_or_else(|_| json!({}));
        let tool = parsed
            .get("name")
            .or_else(|| parsed.get("tool"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let args = parsed
            .get("arguments")
            .or_else(|| parsed.get("args"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let rpc_wrap = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        })
        .to_string();
        let reply = handle_mcp_request_with_policy(&rpc_wrap, db, Some(embedder), &policy)
            .unwrap_or_else(|| "{}".to_string());
        return write_http_response(
            &mut stream,
            "200 OK",
            "application/json",
            &reply,
            validated_origin,
        );
    }

    let reply = handle_mcp_request_with_policy(body_str.trim(), db, Some(embedder), &policy)
        .unwrap_or_else(|| "{}".to_string());
    write_http_response(
        &mut stream,
        "200 OK",
        "application/json",
        &reply,
        validated_origin,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::FileMetadata;
    use crate::parsers::{ParsedDocument, TabularCell};
    use crate::search::SourceType;

    #[test]
    fn handles_mcp_initialize_list_and_all_seven_tool_calls() {
        let mut db = Database::open_in_memory().expect("open db");
        let tmp = tempfile::NamedTempFile::new().expect("temp file");
        let uri = tmp.path().to_string_lossy().to_string();

        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: uri.clone(),
            filename: "Q4_Vendor_Ledger.xlsx".to_string(),
            extension: "xlsx".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_000,
            content_hash: None,
            local_cache_path: None,
        };
        let doc = ParsedDocument {
            chunks: vec![],
            tabular_cells: vec![TabularCell {
                sheet_name: "Sheet1".to_string(),
                row_index: 412,
                col_header: "Invoice_ID".to_string(),
                cell_value: "8849".to_string(),
            }],
            warnings: vec![],
        };
        let file_id = db.upsert_indexed_file(&meta, &doc).expect("upsert");

        let init_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            &db,
            None,
        )
        .expect("init reply");
        assert!(init_reply.contains("protocolVersion"));

        let list_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
            &db,
            None,
        )
        .expect("list reply");
        assert!(list_reply.contains("search_local_files"));
        assert!(list_reply.contains("get_document_outline"));
        assert!(list_reply.contains("read_files_batch"));

        let search_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_local_files","arguments":{"query":"8849","mode":"exact","limit":5}}}"#,
            &db,
            None,
        )
        .expect("search reply");
        assert!(search_reply.contains(&file_id));
        assert!(search_reply.contains("citations"));

        let handle_req = format!(
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"get_file_handle","arguments":{{"file_id":"{file_id}"}}}}}}"#
        );
        let handle_reply = handle_mcp_request(&handle_req, &db, None).expect("handle reply");
        assert!(handle_reply.contains("readOnlyVerified"));

        let sheet_req = format!(
            r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"read_spreadsheet_rows","arguments":{{"file_id":"{file_id}","filter":"8849"}}}}}}"#
        );
        let sheet_reply = handle_mcp_request(&sheet_req, &db, None).expect("sheet reply");
        assert!(sheet_reply.contains("Row 412"));
        assert!(sheet_reply.contains("citation"));

        let outline_req = format!(
            r#"{{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{{"name":"get_document_outline","arguments":{{"file_id":"{file_id}"}}}}}}"#
        );
        let outline_reply = handle_mcp_request(&outline_req, &db, None).expect("outline reply");
        assert!(outline_reply.contains("Sheet1"));
        assert!(outline_reply.contains("totalSpreadsheetRows"));

        let batch_req = format!(
            r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"read_files_batch","arguments":{{"file_ids":["{file_id}"]}}}}}}"#
        );
        let batch_reply = handle_mcp_request(&batch_req, &db, None).expect("batch reply");
        assert!(batch_reply.contains("Row 412"));
        assert!(batch_reply.contains("8849"));
        assert!(batch_reply.contains("Q4_Vendor_Ledger.xlsx"));

        let recent_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"list_recent_files","arguments":{"limit":5}}}"#,
            &db,
            None,
        )
        .expect("recent reply");
        assert!(recent_reply.contains("Q4_Vendor_Ledger.xlsx"));

        let res_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":9,"method":"resources/list","params":{}}"#,
            &db,
            None,
        )
        .expect("resources reply");
        assert!(res_reply.contains("filo://file/"));
    }

    #[test]
    fn enforces_folder_scope_policy_and_records_audit_trail() {
        let mut db = Database::open_in_memory().expect("open db");
        let audit_tmp = tempfile::NamedTempFile::new().expect("audit file");
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Private/Taxes.pdf".to_string(),
            filename: "Taxes.pdf".to_string(),
            extension: "pdf".to_string(),
            size_bytes: 1024,
            modified_at: 1_700_000_000,
            content_hash: None,
            local_cache_path: None,
        };
        let doc = ParsedDocument {
            chunks: vec!["tax return confidential".to_string()],
            tabular_cells: vec![],
            warnings: vec![],
        };
        let file_id = db.upsert_indexed_file(&meta, &doc).expect("upsert");

        let policy = McpPolicy {
            allowed_folders: vec!["/Users/sakar/Work".to_string()],
            audit_log_path: Some(audit_tmp.path().to_path_buf()),
            ..Default::default()
        };
        let denied = handle_mcp_request_with_policy(
            &format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"get_file_handle","arguments":{{"file_id":"{file_id}"}}}}}}"#
            ),
            &db,
            None,
            &policy,
        )
        .expect("scope reply");
        assert!(denied.contains("outside allowed MCP folders"));

        let allowed_policy = McpPolicy {
            allowed_folders: vec!["/Users/sakar/Private".to_string()],
            audit_log_path: Some(audit_tmp.path().to_path_buf()),
            ..Default::default()
        };
        let allowed = handle_mcp_request_with_policy(
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"get_file_handle","arguments":{{"file_id":"{file_id}"}}}}}}"#
            ),
            &db,
            None,
            &allowed_policy,
        )
        .expect("allowed reply");
        assert!(allowed.contains("Taxes.pdf"));

        let logs = read_mcp_audit_logs(audit_tmp.path(), 10);
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0]["tool"], "get_file_handle");
        assert_eq!(logs[1]["denied"], true);

        // Verify read_spreadsheet_rows, resources/read, and get_document_outline scrub inline secrets.
        let secret_meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: "/Users/sakar/Private/notes.csv".to_string(),
            filename: "notes.csv".to_string(),
            extension: "csv".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_001,
            content_hash: None,
            local_cache_path: None,
        };
        let secret_doc = ParsedDocument {
            chunks: vec!["Contact Alice sk-live1234567890abcdef token=xyz987".to_string()],
            tabular_cells: vec![TabularCell {
                sheet_name: "Sheet1".to_string(),
                row_index: 2,
                col_header: "Note".to_string(),
                cell_value: "Bearer ghp_1234567890abcdef9999 safe_cell".to_string(),
            }],
            warnings: vec![],
        };
        let secret_id = db
            .upsert_indexed_file(&secret_meta, &secret_doc)
            .expect("upsert secret");
        let rows_out = handle_mcp_request_with_policy(
            &format!(
                r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"read_spreadsheet_rows","arguments":{{"file_id":"{secret_id}"}}}}}}"#
            ),
            &db,
            None,
            &allowed_policy,
        )
        .expect("rows");
        assert!(!rows_out.contains("ghp_1234567890abcdef9999"));
        assert!(rows_out.contains("safe_cell"));
        let res_out = handle_mcp_request_with_policy(
            &format!(
                r#"{{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{{"uri":"filo://file/{secret_id}"}}}}"#
            ),
            &db,
            None,
            &allowed_policy,
        )
        .expect("res");
        assert!(!res_out.contains("sk-live1234567890abcdef"));
        assert!(res_out.contains("Contact Alice"));
    }

    #[test]
    fn generates_machine_readable_manifest() {
        let m = mcp_manifest(3791);
        assert_eq!(m["tools"].as_array().map_or(0, Vec::len), 7);
        assert_eq!(m["transports"]["http"]["restCall"], "/v1/call");
    }

    #[test]
    fn http_bridge_enforces_token_origin_and_host_on_all_data_routes() {
        let tmp_dir = tempfile::tempdir().expect("tempdir");
        let db_path = tmp_dir.path().join("mcp_auth.db");
        {
            let mut db = Database::open(&db_path).expect("init db");
            let meta = FileMetadata {
                source_type: SourceType::Local,
                external_id: None,
                uri: "/Users/sakar/Work/Q4_Roadmap.txt".to_string(),
                filename: "Q4_Roadmap.txt".to_string(),
                extension: "txt".to_string(),
                size_bytes: 64,
                modified_at: 1_700_000_000,
                content_hash: None,
                local_cache_path: None,
            };
            let _ = db.upsert_indexed_file(&meta, &ParsedDocument::default());
        }

        let probe = TcpListener::bind(("127.0.0.1", 0)).expect("bind port");
        let port = probe.local_addr().unwrap().port();
        drop(probe);

        let handle = McpHttpHandle::start(db_path, tmp_dir.path().to_path_buf(), port)
            .expect("start http handle");
        let token = handle.bridge_token().to_string();
        assert!(
            !token.is_empty(),
            "empty bridge_token must auto-generate random token"
        );

        let send_raw = |req: &str| -> String {
            let mut conn = TcpStream::connect(("127.0.0.1", port)).expect("connect");
            conn.write_all(req.as_bytes()).expect("write");
            let mut resp = String::new();
            let _ = conn.read_to_string(&mut resp);
            resp
        };

        let mut health = String::new();
        for _ in 0..20 {
            let r = send_raw(&format!(
                "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
            ));
            if r.contains("200 OK") {
                health = r;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(health.contains("200 OK"));
        assert!(!health.contains("Access-Control-Allow-Origin: *"));

        let body = r#"{"name":"list_recent_files","arguments":{"limit":5}}"#;
        let unauth = send_raw(&format!(
            "POST /v1/call HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ));
        assert!(unauth.starts_with("HTTP/1.1 401 Unauthorized"));

        let unauth_manifest = send_raw(&format!(
            "GET /manifest.json HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        ));
        assert!(unauth_manifest.starts_with("HTTP/1.1 401 Unauthorized"));

        let bad_origin = send_raw(&format!(
            "POST /v1/call HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example\r\nX-Filo-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ));
        assert!(bad_origin.starts_with("HTTP/1.1 403 Forbidden"));

        let bad_host = send_raw(&format!(
            "GET /health HTTP/1.1\r\nHost: evil.rebind.example:{port}\r\nConnection: close\r\n\r\n"
        ));
        assert!(bad_host.starts_with("HTTP/1.1 403 Forbidden"));

        let auth_ok = send_raw(&format!(
            "POST /v1/call HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: chrome-extension://abcdef\r\nX-Filo-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ));
        assert!(auth_ok.starts_with("HTTP/1.1 200 OK"));
        assert!(auth_ok.contains("Access-Control-Allow-Origin: chrome-extension://abcdef"));
        assert!(auth_ok.contains("Q4_Roadmap.txt"));
    }
}
