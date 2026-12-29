#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;

use filo_core::mcp::{
    generate_ephemeral_token, mcp_manifest, run_mcp_http_blocking, run_mcp_stdio_with_policy,
    McpPolicy,
};
use filo_core::{BUNDLE_ID, DB_FILENAME};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CliSavedMcpSettings {
    #[serde(default = "default_true")]
    sensitive_guardrail_enabled: bool,
    #[serde(default)]
    custom_blocked_terms: Vec<String>,
    #[serde(default)]
    mcp_allowed_folders: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn load_cli_mcp_policy(app_dir: &std::path::Path, cli_scopes: Vec<String>) -> McpPolicy {
    let saved = fs::read_to_string(app_dir.join("settings.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<CliSavedMcpSettings>(&raw).ok())
        .unwrap_or_else(|| CliSavedMcpSettings {
            sensitive_guardrail_enabled: true,
            custom_blocked_terms: Vec::new(),
            mcp_allowed_folders: Vec::new(),
        });

    let allowed_folders = if cli_scopes.is_empty() {
        saved.mcp_allowed_folders
    } else {
        cli_scopes
    };

    McpPolicy {
        allowed_folders,
        audit_log_path: Some(app_dir.join("mcp_audit.jsonl")),
        sensitive_guardrail: saved.sensitive_guardrail_enabled,
        custom_blocked_terms: saved.custom_blocked_terms,
    }
}

fn parse_scope_flags(args: &[String]) -> Vec<String> {
    let mut scopes = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--scope" {
            if let Some(dir) = args.get(i + 1) {
                if !dir.starts_with('-') {
                    scopes.push(dir.clone());
                }
            }
        } else if let Some(val) = args[i].strip_prefix("--scope=") {
            if !val.trim().is_empty() {
                scopes.push(val.trim().to_string());
            }
        }
        i += 1;
    }
    scopes
}

fn parse_http_port(args: &[String]) -> Option<u16> {
    for i in 0..args.len() {
        if args[i] == "--http" {
            let port = args
                .get(i + 1)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(3791);
            return Some(port);
        } else if let Some(val) = args[i].strip_prefix("--http=") {
            return Some(val.parse::<u16>().unwrap_or(3791));
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn attach_parent_console_if_cli() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(target_os = "windows"))]
fn attach_parent_console_if_cli() {}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|arg| arg == "--mcp-manifest") {
        attach_parent_console_if_cli();
        let port = parse_http_port(&args).unwrap_or(3791);
        let manifest = mcp_manifest(port);
        println!(
            "{}",
            serde_json::to_string_pretty(&manifest).unwrap_or_default()
        );
        return;
    }

    if args.iter().any(|arg| arg == "--mcp") {
        let app_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(BUNDLE_ID);
        let db_path = app_dir.join(DB_FILENAME);
        let models_dir = app_dir.join("models");
        let policy = load_cli_mcp_policy(&app_dir, parse_scope_flags(&args));

        if let Some(port) = parse_http_port(&args) {
            attach_parent_console_if_cli();
            let cli_token = fs::read_to_string(app_dir.join("settings.json"))
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .and_then(|v| {
                    v.get("mcpBridgeToken")
                        .and_then(|t| t.as_str())
                        .map(str::to_string)
                })
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(generate_ephemeral_token);
            eprintln!("Fi/o MCP listening on http://127.0.0.1:{port} (X-Filo-Token: {cli_token})");
            if let Err(err) = run_mcp_http_blocking(db_path, models_dir, port, policy, cli_token) {
                eprintln!("filo --mcp --http exited with error: {err}");
                std::process::exit(1);
            }
        } else if let Err(err) = run_mcp_stdio_with_policy(&db_path, &models_dir, policy) {
            eprintln!("filo --mcp exited with error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--ml-worker") {
        let models_dir = args.get(pos + 1).map(PathBuf::from).unwrap_or_else(|| {
            dirs::data_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(BUNDLE_ID)
                .join("models")
        });
        let ttl_secs = args
            .get(pos + 2)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(filo_core::voice::ONNX_IDLE_TTL_SECS);
        if let Err(err) = filo_core::worker::run_ml_worker_stdio(&models_dir, ttl_secs) {
            eprintln!("filo --ml-worker exited with error: {err}");
            std::process::exit(1);
        }
        return;
    }

    filo_desktop_lib::run();
}
