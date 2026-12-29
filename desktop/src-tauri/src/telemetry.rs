use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::settings::AppSettings;
use crate::DiagnosticPacket;

const MAX_QUEUED_EVENTS: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafeTelemetryEvent {
    pub ts_hour: String,
    pub kind: String,
    pub trigger: String,
    pub mic_kind: String,
    pub noise_mode: String,
    pub wake_bucket: String,
    pub search_bucket: String,
    pub voice_bucket: String,
    pub duration_bucket: String,
    pub result_bucket: String,
    pub selected_rank: u8,
    pub exit_action: String,
    pub staged_count: usize,
    pub had_ocr_hit: bool,
    pub had_cell_hit: bool,
    pub voice_outcome: String,
    pub mcp_connected_count: usize,
    pub mcp_calls_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetryBatchPayload<'a> {
    install_id: &'a str,
    app_version: &'a str,
    os: &'a str,
    os_major: &'a str,
    arch: &'a str,
    events: &'a [SafeTelemetryEvent],
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectFeedbackResult {
    pub ok: bool,
    pub reference_id: String,
    pub message: String,
}

pub fn api_origin() -> String {
    std::env::var("FILO_API_ORIGIN")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| option_env!("FILO_API_ORIGIN").map(str::to_string))
        .unwrap_or_else(|| "https://filosearch.com".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn post_json_with_fallback<T: Serialize + ?Sized>(
    client: &reqwest::blocking::Client,
    path: &str,
    body: &T,
) -> std::result::Result<reqwest::blocking::Response, reqwest::Error> {
    let primary = api_origin();
    let endpoint = format!("{primary}{path}");
    match client.post(&endpoint).json(body).send() {
        Ok(resp) => Ok(resp),
        Err(err)
            if std::env::var("FILO_API_ORIGIN").is_err() && primary == "https://filosearch.com" =>
        {
            let fallback = format!("https://filo-search.vercel.app{path}");
            client.post(&fallback).json(body).send().or(Err(err))
        }
        Err(err) => Err(err),
    }
}

pub fn current_ts_hour_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Convert unix seconds to clean ISO hour bucket without pulling extra chrono deps.
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{hour:02}:00:00Z")
}

pub fn current_ts_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

pub fn classify_mic_kind(preferred_mic: &str) -> &'static str {
    let lower = preferred_mic.to_ascii_lowercase();
    if lower.contains("bluetooth")
        || lower.contains("airpods")
        || lower.contains("hfp")
        || lower.contains("hands-free")
    {
        "bluetooth_hfp"
    } else if lower.contains("usb")
        || lower.contains("yeti")
        || lower.contains("shure")
        || lower.contains("rode")
    {
        "usb"
    } else if lower == "auto"
        || lower == "system_default"
        || lower.contains("built-in")
        || lower.contains("macbook")
    {
        "builtin"
    } else {
        "unknown"
    }
}

pub fn bucket_wake_us(us: u64) -> &'static str {
    if us == 0 {
        "na"
    } else if us < 15_000 {
        "lt_15ms"
    } else if us < 30_000 {
        "15_30ms"
    } else if us < 60_000 {
        "30_60ms"
    } else {
        "gt_60ms"
    }
}

pub fn bucket_duration_ms(ms: u64) -> &'static str {
    if ms < 1_000 {
        "lt_1s"
    } else if ms <= 3_000 {
        "1_to_3s"
    } else {
        "gt_3s"
    }
}

pub fn bucket_results(count: usize) -> &'static str {
    match count {
        0 => "0",
        1 => "1",
        2 | 3 => "2_3",
        _ => "4_plus",
    }
}

pub fn bucket_search_us(us: u64) -> &'static str {
    if us == 0 {
        "na"
    } else if us < 2_000 {
        "lt_2ms"
    } else if us < 10_000 {
        "2_10ms"
    } else if us <= 30_000 {
        "10_30ms"
    } else {
        "gt_30ms"
    }
}

pub fn bucket_voice_ms(ms: u64) -> &'static str {
    if ms == 0 {
        "na"
    } else if ms < 200 {
        "lt_200ms"
    } else if ms < 500 {
        "200_500ms"
    } else if ms <= 1_200 {
        "500_1200ms"
    } else {
        "gt_1200ms"
    }
}

fn queue_path() -> PathBuf {
    AppSettings::app_support_dir().join("telemetry_queue.json")
}

pub fn clear_queue() {
    let _ = fs::remove_file(queue_path());
}

fn load_queue() -> Vec<SafeTelemetryEvent> {
    let path = queue_path();
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(items) = serde_json::from_str::<Vec<SafeTelemetryEvent>>(&raw) {
            return items;
        }
    }
    Vec::new()
}

fn save_queue(items: &[SafeTelemetryEvent]) {
    let path = queue_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let start = items.len().saturating_sub(MAX_QUEUED_EVENTS);
    if let Ok(body) = serde_json::to_string(&items[start..]) {
        let _ = fs::write(path, body);
    }
}

pub fn enqueue_event(enabled: bool, event: SafeTelemetryEvent) {
    if !enabled {
        return;
    }
    let mut items = load_queue();
    items.push(event);
    save_queue(&items);
}

pub fn flush_queue_if_ready(
    enabled: bool,
    install_id: &str,
    app_version: &str,
) -> Result<usize, String> {
    if !enabled || install_id.is_empty() {
        return Ok(0);
    }
    let items = load_queue();
    if items.is_empty() {
        return Ok(0);
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| e.to_string())?;

    let chunk = &items[..items.len().min(50)];
    let payload = TelemetryBatchPayload {
        install_id,
        app_version,
        os: std::env::consts::OS,
        os_major: "desktop",
        arch: std::env::consts::ARCH,
        events: chunk,
    };

    let resp =
        post_json_with_fallback(&client, "/api/telemetry", &payload).map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!(
            "Telemetry endpoint returned HTTP {}",
            resp.status()
        ));
    }

    let sent_count = chunk.len();
    let remaining = &items[sent_count..];
    if remaining.is_empty() {
        clear_queue();
    } else {
        save_queue(remaining);
    }
    Ok(sent_count)
}

pub fn submit_feedback_direct(
    symptom_id: &str,
    category_label: &str,
    note: &str,
    diagnostics: &DiagnosticPacket,
) -> Result<DirectFeedbackResult, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ApiFeedbackResp {
        ok: Option<bool>,
        reference_id: Option<String>,
        message: Option<String>,
        error: Option<String>,
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;

    let body = serde_json::json!({
        "source": "desktop_app",
        "symptomId": symptom_id,
        "categoryLabel": category_label,
        "note": note,
        "platform": std::env::consts::OS,
        "appVersion": diagnostics.app_version,
        "page": "Command Center",
        "safeDiagnostics": {
            "voiceEngine": diagnostics.voice_engine,
            "noiseCancellationMode": diagnostics.noise_cancellation_mode,
            "semanticEnabled": diagnostics.semantic_enabled,
            "ocrEnabled": diagnostics.ocr_enabled,
            "deepDocReading": diagnostics.deep_doc_reading,
            "folderAccessMode": diagnostics.folder_access_mode,
            "indexedFiles": diagnostics.indexed_files,
            "embeddingsReady": diagnostics.embeddings_ready,
            "asrReady": diagnostics.asr_ready,
            "microphoneStatus": diagnostics.microphone_status,
            "lastWakeUs": diagnostics.last_wake_us,
            "lastSearchToDropMs": diagnostics.last_search_to_drop_ms,
        }
    });

    let resp = post_json_with_fallback(&client, "/api/feedback", &body).map_err(|e| {
        format!(
            "Could not reach Fi/o feedback server ({e}). You can copy or email the report below."
        )
    })?;

    let parsed: ApiFeedbackResp = resp.json().map_err(|e| e.to_string())?;
    if !parsed.ok.unwrap_or(false) {
        return Err(parsed
            .error
            .unwrap_or_else(|| "Unable to send feedback right now.".to_string()));
    }

    Ok(DirectFeedbackResult {
        ok: true,
        reference_id: parsed
            .reference_id
            .unwrap_or_else(|| "FILO-SENT".to_string()),
        message: parsed
            .message
            .unwrap_or_else(|| "Sent cleanly. Zero filenames or searches were shared.".to_string()),
    })
}
