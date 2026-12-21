//! Local Model Context Protocol (MCP) server (`filo --mcp` over `stdio` + opt-in `127.0.0.1`).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::db::Database;
use crate::embeddings::EmbeddingEngine;
use crate::platform::verify_readable;
use crate::search::{search_hybrid, SearchMode};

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

/// Canonical MCP tool definitions matching `docs/CONTRACTS.md` + read-only agent coworker primitives.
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
                "description": "Return the verified, read-only local path and metadata for a file ID returned by search_local_files.",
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
                "description": "Read paginated indexed text/PDF/OCR chunks for a file ID safely in read-only mode without loading huge files into context.",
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
                "description": "Inspect matching sheet, row, and column cell values inside an indexed Excel/CSV file.",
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
            }
        ]
    })
}

/// Process a single MCP JSON-RPC 2.0 request against the local SQLite index.
pub fn handle_mcp_request(
    raw_line: &str,
    db: &Database,
    embedder: Option<&EmbeddingEngine>,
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
                .list_recent_files(15, None, None)
                .unwrap_or_default()
                .into_iter()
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
                (Ok(Some(rec)), Ok((_total, chunks))) => {
                    let body = chunks
                        .into_iter()
                        .map(|(_, c)| c)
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
        "tools/call" => handle_tool_call(id, &req.params, db, embedder),
        other => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(json!({ "code": -32601, "message": format!("method not found: {other}") })),
        },
    };

    serde_json::to_string(&response).ok()
}

fn handle_tool_call(
    id: Value,
    params: &Value,
    db: &Database,
    embedder: Option<&EmbeddingEngine>,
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

            match search_hybrid(db.conn(), query, mode, embedder, limit) {
                Ok(results) => {
                    let payload = json!({ "results": results });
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
                    let local_path = record
                        .local_cache_path
                        .clone()
                        .unwrap_or_else(|| record.uri.clone());
                    let readable = verify_readable(Path::new(&local_path));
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
                    let payload = json!({
                        "fileId": rec.id,
                        "filename": rec.filename,
                        "uri": rec.uri,
                        "totalChunks": total,
                        "chunkOffset": offset,
                        "chunks": chunks.into_iter().map(|(idx, content)| json!({ "index": idx, "content": content })).collect::<Vec<_>>()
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
            match db.read_spreadsheet_rows(file_id, filter, limit) {
                Ok(rows) => {
                    let payload = json!({
                        "fileId": file_id,
                        "rows": rows.into_iter().map(|(location, cells)| json!({ "location": location, "cells": cells })).collect::<Vec<_>>()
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
            match db.list_recent_files(limit, extension, folder) {
                Ok(records) => {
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
    let db = Database::open(db_path)?;
    let _ = db.configure_read_only();
    let embedder = EmbeddingEngine::new(models_dir);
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
        if let Some(reply) = handle_mcp_request(trimmed, &db, Some(&embedder)) {
            writeln!(writer, "{reply}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

/// Handle for the opt-in local-only `127.0.0.1` MCP listener.
pub struct McpHttpHandle {
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl McpHttpHandle {
    pub fn start(
        db_path: std::path::PathBuf,
        models_dir: std::path::PathBuf,
        port: u16,
    ) -> crate::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let stop_flag = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop_flag);

        let worker = thread::Builder::new()
            .name("filo-mcp-localhost".to_string())
            .spawn(move || {
                let Ok(db) = Database::open(&db_path) else {
                    return;
                };
                let _ = db.configure_read_only();
                let embedder = EmbeddingEngine::new(&models_dir);
                while !worker_stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = handle_http_connection(stream, &db, &embedder);
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(40));
                        }
                        Err(_) => break,
                    }
                }
            })?;

        Ok(Self {
            stop_flag,
            worker: Some(worker),
        })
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

fn handle_http_connection(
    mut stream: TcpStream,
    db: &Database,
    embedder: &EmbeddingEngine,
) -> std::io::Result<()> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }

    let mut content_length = 0usize;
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
            }
        }
    }

    if request_line.starts_with("GET /health") {
        let body = r#"{"status":"ok","server":"filo-mcp"}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(resp.as_bytes())?;
        return Ok(());
    }

    let mut body_buf = vec![0u8; content_length.min(1024 * 1024)];
    if content_length > 0 {
        reader.read_exact(&mut body_buf)?;
    }
    let body_str = String::from_utf8_lossy(&body_buf);
    let reply =
        handle_mcp_request(body_str.trim(), db, Some(embedder)).unwrap_or_else(|| "{}".to_string());

    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        reply.len(),
        reply
    );
    stream.write_all(resp.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::FileMetadata;
    use crate::parsers::{ParsedDocument, TabularCell};
    use crate::search::SourceType;

    #[test]
    fn handles_mcp_initialize_list_and_tool_calls() {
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
        assert!(list_reply.contains("get_file_handle"));

        let search_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search_local_files","arguments":{"query":"8849","mode":"exact","limit":5}}}"#,
            &db,
            None,
        )
        .expect("search reply");
        assert!(search_reply.contains(&file_id));
        assert!(search_reply.contains("Q4_Vendor_Ledger.xlsx"));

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

        let recent_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"list_recent_files","arguments":{"limit":5}}}"#,
            &db,
            None,
        )
        .expect("recent reply");
        assert!(recent_reply.contains("Q4_Vendor_Ledger.xlsx"));

        let res_reply = handle_mcp_request(
            r#"{"jsonrpc":"2.0","id":7,"method":"resources/list","params":{}}"#,
            &db,
            None,
        )
        .expect("resources reply");
        assert!(res_reply.contains("filo://file/"));
    }
}
