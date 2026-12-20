#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use filo_core::{BUNDLE_ID, DB_FILENAME};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--mcp") {
        let app_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(BUNDLE_ID);
        let db_path = app_dir.join(DB_FILENAME);
        let models_dir = app_dir.join("models");
        if let Err(err) = filo_core::mcp::run_mcp_stdio(&db_path, &models_dir) {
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
