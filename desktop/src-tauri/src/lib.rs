//! Thin Tauri v2 shell bridging `filo-core` to the React/TS overlay.

mod auth;
mod handoff;
mod macos_native;
mod screen_context;
mod settings;
mod telemetry;
mod voice_guard;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use auth::open_external_url;
use filo_core::db::{Database, FileAliasRecord, FileMetadata};
use filo_core::embeddings::EmbeddingEngine;
use filo_core::entitlements::{Entitlements, LocalReflexStats};
use filo_core::guardrails::is_sensitive_path;
use filo_core::indexer::{resolve_watch_roots_scoped, IndexStatus, IndexerHandle, IndexerOptions};
use filo_core::mcp::{
    read_mcp_audit_logs, McpHttpHandle, McpPolicy, StagedBrowserFile, StagedHandoffBatch,
};
use filo_core::models::{download_missing_models, models_status, ModelsStatus};
use filo_core::parsers::{ParsedDocument, TabularCell};
use filo_core::search::context::context_app_profile_label;
use filo_core::search::{
    count_hidden_sensitive_matches, parse_overlay_voice_command, search_fts_with_options,
    search_hybrid_with_options, short_parent_hint, strip_wake_prefix, MatchType,
    ScreenContextSnapshot, SearchMode, SearchOptions, SearchResult, SourceType,
    VoiceOverlayCommand,
};
use filo_core::transforms::{
    execute_batch_transform_to_cache, execute_transform_to_cache_with_models,
    inspect_file_media_meta, maybe_unload_idle_matting, parse_command_intent,
    resolve_transform_for_file, supported_actions_for_extension, BatchTransformAction,
    BatchTransformOutput, CommandActionHint, ParsedCommandIntent, TransformAction,
    TransformActionSpec, TransformOutput,
};
use filo_core::voice::wake::{
    enroll_wake_sample, has_non_bluetooth_input_device, HandsFreeListener, WakeVerificationOutcome,
    WakeVoiceprintProfile,
};
use filo_core::voice::{
    list_audio_input_devices as list_core_audio_devices, AudioInputDeviceInfo,
    FallbackCaptureSession, MoonshineAsrEngine,
};
use filo_core::DB_FILENAME;
use handoff::{HandoffOutcome, TargetAppContext};
use macos_native::PermissionStatus;
use serde::Serialize;
use settings::{
    default_search_hotkey, default_voice_hotkey, parse_hotkey_shortcut, to_accelerator,
    AppSettings, CURRENT_ONBOARDING_VERSION,
};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
#[cfg(not(target_os = "macos"))]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_updater::UpdaterExt;

pub enum ActiveVoiceSession {
    #[cfg(target_os = "macos")]
    Apple(macos_native::apple_speech::AppleVoiceSession),
    Moonshine(FallbackCaptureSession),
}

pub struct SearchRequest {
    seq: u64,
    raw_query: String,
    query: String,
    mode: SearchMode,
    limit: usize,
    fts_ids: Vec<String>,
    options: SearchOptions,
}

pub type ActiveResultsMetaMap =
    Arc<Mutex<std::collections::HashMap<String, (usize, String, String)>>>;

pub struct DesktopState {
    pub settings: Mutex<AppSettings>,
    pub read_db: Mutex<Database>,
    pub embedder: Arc<EmbeddingEngine>,
    pub asr: Arc<MoonshineAsrEngine>,
    pub voice_session: Mutex<Option<ActiveVoiceSession>>,
    pub hands_free_listener: Mutex<Option<HandsFreeListener>>,
    pub pending_wake_preroll: Mutex<Option<(Vec<f32>, Instant)>>,
    pub hands_free_menu_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    pub hands_free_pause_reason: Mutex<Option<String>>,
    pub calibration_capture: Mutex<Option<FallbackCaptureSession>>,
    pub mcp_listener: Mutex<Option<McpHttpHandle>>,
    pub mcp_menu_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    pub indexer: IndexerHandle,
    pub fda_scan_started: AtomicBool,
    pub is_dragging: Arc<AtomicBool>,
    pub search_seq: Arc<AtomicU64>,
    pub search_tx: mpsc::Sender<SearchRequest>,
    pub search_shortcut: Mutex<Shortcut>,
    pub voice_shortcut: Mutex<Shortcut>,
    pub hotkeys_suspended: AtomicBool,
    pub voice_hotkey_down_at: Mutex<Option<Instant>>,
    pub voice_started_at: Mutex<Option<Instant>>,
    pub voice_target_window: Mutex<String>,
    pub last_wake_us: AtomicU64,
    pub last_search_us: AtomicU64,
    pub last_results_count: AtomicU64,
    pub overlay_had_drop: AtomicBool,
    pub wake_started: Mutex<Option<Instant>>,
    pub target_context: Mutex<Option<TargetAppContext>>,
    pub screen_context: Mutex<Option<ScreenContextSnapshot>>,
    pub reflex_stats: Mutex<LocalReflexStats>,
    pub active_query: Mutex<String>,
    pub active_query_is_voice: AtomicBool,
    pub onboarding_live_test: AtomicBool,
    pub active_results_meta: ActiveResultsMetaMap,
    pub last_picked_file_ids: Mutex<Vec<String>>,
    pub tray_stats_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    pub drag_icon_path: PathBuf,
    pub db_path: PathBuf,
    pub models_dir: PathBuf,
    pub shortcut_items: Mutex<Vec<(String, CheckMenuItem<tauri::Wry>)>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceFinalPayload {
    pub transcript: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceErrorPayload {
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayWokePayload {
    pub mode: String,
    pub target_app: Option<String>,
    pub context_label: Option<String>,
    pub is_file_dialog: bool,
    pub accessibility_granted: bool,
    pub direct_handoff_enabled: bool,
    pub screen_context_label: Option<String>,
    pub screen_context_entities: Vec<String>,
    pub screen_context_suppressed: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreviewInfo {
    pub file_id: String,
    pub filename: String,
    pub extension: String,
    pub uri: String,
    pub size_bytes: u64,
    pub modified_at: i64,
    pub aliases: Vec<String>,
    pub supported_actions: Vec<TransformActionSpec>,
    pub context_label: Option<String>,
    pub preview_excerpt: Option<String>,
    pub page_count: Option<usize>,
    pub dimensions: Option<(u32, u32)>,
    pub sheet_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedFoldersPayload {
    pub default_roots: Vec<String>,
    pub custom_roots: Vec<String>,
    pub active_roots: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckPayload {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefinedSearchPayload {
    pub query: String,
    pub results: Vec<SearchResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DragPayload {
    pub uri: String,
    pub uris: Vec<String>,
    pub icon_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReflexMetrics {
    pub last_wake_us: u64,
    pub hotkey: String,
    pub voice_hotkey: String,
    pub voice_trigger: String,
    pub single_key_chord_safe: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingLiveRepPayload {
    pub kind: String,
    pub mode: String,
}

fn ensure_drag_icon_path() -> PathBuf {
    let icon_path = AppSettings::app_support_dir().join("drag-icon-32.png");
    if let Some(parent) = icon_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&icon_path, include_bytes!("../icons/32x32.png"));
    icon_path
}

fn pdfium_lib_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "libpdfium.dylib"
    }
    #[cfg(target_os = "windows")]
    {
        "pdfium.dll"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "libpdfium.so"
    }
}

fn resolve_pdfium_dir(app: &AppHandle) -> Option<PathBuf> {
    let lib_name = pdfium_lib_name();
    if let Ok(res_dir) = app.path().resource_dir() {
        let nested = res_dir.join("resources");
        if nested.join(lib_name).exists() {
            return Some(nested);
        }
        if res_dir.join(lib_name).exists() {
            return Some(res_dir);
        }
    }
    let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources");
    if dev_dir.join(lib_name).exists() {
        return Some(dev_dir);
    }
    None
}

fn center_on_active_monitor(app: &AppHandle, window: &tauri::WebviewWindow) {
    let Ok(monitors) = window.available_monitors() else {
        let _ = window.center();
        return;
    };
    if monitors.is_empty() {
        let _ = window.center();
        return;
    }

    let cursor = app.cursor_position().ok();
    let active_monitor = cursor
        .and_then(|pos| {
            monitors.iter().find(|m| {
                let m_pos = m.position();
                let m_size = m.size();
                let x0 = m_pos.x as f64;
                let y0 = m_pos.y as f64;
                let x1 = x0 + m_size.width as f64;
                let y1 = y0 + m_size.height as f64;
                pos.x >= x0 && pos.x <= x1 && pos.y >= y0 && pos.y <= y1
            })
        })
        .unwrap_or(&monitors[0]);

    let scale = active_monitor.scale_factor();
    let m_pos = active_monitor.position();
    let m_size = active_monitor.size();

    let logical_w = m_size.width as f64 / scale;
    let logical_h = m_size.height as f64 / scale;
    let origin_x = m_pos.x as f64 / scale;
    let origin_y = m_pos.y as f64 / scale;

    let target_x = origin_x + ((logical_w - 640.0) / 2.0).max(0.0);
    let target_y = origin_y + (logical_h * 0.22).max(48.0);

    let _ = window.set_position(LogicalPosition::new(target_x, target_y));
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FolderAccessPayload {
    blocked: bool,
}

pub fn wake_overlay(app: &AppHandle, mode: &str, toggle_if_visible: bool) {
    let Some(window) = app.get_webview_window("overlay") else {
        return;
    };

    if toggle_if_visible && macos_native::is_overlay_visible(app, &window) {
        macos_native::hide_overlay(app, &window);
        return;
    }

    if let Some(st) = app.try_state::<DesktopState>() {
        st.overlay_had_drop.store(false, Ordering::Relaxed);
        st.last_search_us.store(0, Ordering::Relaxed);
        st.last_results_count.store(0, Ordering::Relaxed);
        if let Ok(mut target) = st.voice_target_window.lock() {
            *target = "overlay".to_string();
        }
        if let Ok(mut aq) = st.active_query.lock() {
            aq.clear();
        }
    }

    let started = Instant::now();
    let captured_target = handoff::capture_frontmost_target();
    let (target_app, is_file_dialog) = match captured_target.as_ref() {
        Some(ctx) => (ctx.app_name.clone(), ctx.is_file_dialog),
        None => (None, false),
    };
    let (
        accessibility_granted,
        direct_handoff_enabled,
        onboarding_live,
        screen_ctx_on,
        screen_blocked_apps,
    ) = app
        .try_state::<DesktopState>()
        .map(|st| {
            if let Ok(mut g) = st.target_context.lock() {
                *g = captured_target.clone();
            }
            let (direct, sc_on, sc_blocked) = st
                .settings
                .lock()
                .map(|s| {
                    (
                        s.direct_handoff_enabled,
                        s.screen_context_enabled,
                        s.screen_context_blocked_apps.clone(),
                    )
                })
                .unwrap_or((false, true, Vec::new()));
            (
                handoff::has_accessibility_permission(),
                direct,
                st.onboarding_live_test.load(Ordering::Relaxed),
                sc_on,
                sc_blocked,
            )
        })
        .unwrap_or((
            handoff::has_accessibility_permission(),
            false,
            false,
            true,
            Vec::new(),
        ));

    let captured_screen = screen_context::capture_screen_context(
        captured_target.as_ref(),
        screen_ctx_on,
        &screen_blocked_apps,
    );
    let (screen_context_label, screen_context_entities, screen_context_suppressed) =
        match captured_screen.as_ref() {
            Some(sc) => (
                sc.summary_label.clone(),
                sc.entities.clone(),
                sc.suppressed_reason.clone(),
            ),
            None => (None, Vec::new(), None),
        };
    if let Some(st) = app.try_state::<DesktopState>() {
        detach_hands_free_listener(&st);
        if let Ok(mut g) = st.screen_context.lock() {
            *g = captured_screen;
        }
    }

    center_on_active_monitor(app, &window);
    let context_label = context_app_profile_label(target_app.as_deref()).map(ToString::to_string);
    macos_native::show_overlay(app, &window);
    let _ = app.emit(
        "overlay:woke",
        OverlayWokePayload {
            mode: mode.to_string(),
            target_app,
            context_label,
            is_file_dialog,
            accessibility_granted,
            direct_handoff_enabled,
            screen_context_label,
            screen_context_entities,
            screen_context_suppressed,
        },
    );
    if onboarding_live {
        let _ = app.emit(
            "onboarding:live-rep",
            OnboardingLiveRepPayload {
                kind: if mode == "voice" {
                    "voice".to_string()
                } else {
                    "wake".to_string()
                },
                mode: mode.to_string(),
            },
        );
    }

    let elapsed_us = started.elapsed().as_micros() as u64;
    if let Some(state) = app.try_state::<DesktopState>() {
        state.last_wake_us.store(elapsed_us, Ordering::Relaxed);
        let (semantic_on, voice_on, use_system_dictation) = state
            .settings
            .lock()
            .map(|s| (s.semantic_enabled, s.voice_enabled, s.use_system_dictation))
            .unwrap_or((true, true, false));
        if semantic_on {
            state.embedder.warm_async();
        }
        if voice_on && mode == "voice" && !use_system_dictation {
            state.asr.warm_async();
        }
        if let Ok(mut w) = state.wake_started.lock() {
            *w = Some(started);
        }
        let telemetry_on = state
            .settings
            .lock()
            .map(|s| s.telemetry_opt_in)
            .unwrap_or(false);
        if telemetry_on {
            if let Ok(mut stats) = state.reflex_stats.lock() {
                stats.enabled = true;
                stats.hotkey_wake_count += 1;
                stats.last_wake_us = elapsed_us;
                let n = stats.hotkey_wake_count;
                stats.avg_wake_us = ((stats.avg_wake_us * (n - 1)) + elapsed_us) / n;
                save_reflex_stats(&stats);
            }
        }
        let (onboarding_pending, full_mode, watched) = state
            .settings
            .lock()
            .map(|s| {
                (
                    s.needs_onboarding(),
                    s.folder_access_mode == "full_system",
                    s.watched_folders.clone(),
                )
            })
            .unwrap_or((true, false, Vec::new()));
        let check_app = app.clone();
        std::thread::spawn(move || {
            // Never trigger OS permission popups on wake before onboarding completes or when user
            // explicitly chose manual folder picking.
            let should_probe = !onboarding_pending && full_mode;
            let perms = macos_native::check_permissions(should_probe);
            let has_manual_folders = !watched.is_empty();
            let blocked = !onboarding_pending
                && ((full_mode && !perms.full_disk_access && !perms.folders_granted)
                    || (!full_mode && !has_manual_folders && !perms.folders_granted));
            let _ = check_app.emit("overlay:folder-access", FolderAccessPayload { blocked });
            if full_mode && !onboarding_pending {
                if let Some(st) = check_app.try_state::<DesktopState>() {
                    if blocked {
                        st.fda_scan_started.store(false, Ordering::Relaxed);
                    } else if !st.fda_scan_started.swap(true, Ordering::Relaxed) {
                        st.indexer.update_roots(resolve_watch_roots_scoped(
                            perms.full_disk_access,
                            full_mode,
                            &watched,
                        ));
                        st.indexer.trigger_rescan();
                    }
                }
            }
        });
    }
}

pub fn toggle_overlay(app: &AppHandle) {
    wake_overlay(app, "search", true);
}

fn open_window_by_label(app: &AppHandle, label: &str) {
    macos_native::bring_app_to_foreground(app);
    if let Some(win) = app.get_webview_window(label) {
        let _ = win.center();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn restore_accessory_if_idle(app: &AppHandle) {
    let any_open = ["onboarding", "preferences"].iter().any(|lbl| {
        app.get_webview_window(lbl)
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false)
    });
    if !any_open {
        macos_native::restore_accessory_mode(app);
    }
}

fn resolve_file_path(state: &DesktopState, file_id: &str) -> Option<PathBuf> {
    if let Some(raw_staged) = file_id.strip_prefix("staged:") {
        let candidate = PathBuf::from(raw_staged);
        let cache_root = filo_core::default_cache_dir();
        if let (Ok(canon_root), Ok(canon_cand)) =
            (cache_root.canonicalize(), candidate.canonicalize())
        {
            if canon_cand.starts_with(&canon_root) && canon_cand.is_file() {
                return Some(canon_cand);
            }
        }
        return None;
    }
    let db = state.read_db.lock().ok()?;
    let record = db.get_file_by_id(file_id).ok().flatten()?;
    Some(PathBuf::from(record.local_cache_path.unwrap_or(record.uri)))
}

fn spawn_record_selection_and_learn(state: &DesktopState, file_ids: Vec<String>) {
    if let Ok(mut picked) = state.last_picked_file_ids.lock() {
        *picked = file_ids.clone();
    }
    let query_snapshot = state
        .active_query
        .lock()
        .map(|q| q.trim().to_string())
        .unwrap_or_default();
    let was_voice = state.active_query_is_voice.load(Ordering::Relaxed);
    let real_ids: Vec<String> = file_ids
        .into_iter()
        .filter(|id| !id.is_empty() && !id.starts_with("staged:"))
        .collect();
    if real_ids.is_empty() {
        return;
    }
    let skipped_top_ids: Vec<String> = state
        .active_results_meta
        .lock()
        .map(|meta| {
            let min_picked_rank = real_ids
                .iter()
                .filter_map(|fid| meta.get(fid).map(|(idx, _, _)| *idx))
                .min()
                .unwrap_or(usize::MAX);
            meta.iter()
                .filter(|(fid, (idx, _, _))| {
                    *idx < min_picked_rank && !real_ids.iter().any(|p| p == *fid)
                })
                .map(|(fid, _)| fid.clone())
                .collect()
        })
        .unwrap_or_default();
    let db_path = state.db_path.clone();
    std::thread::spawn(move || {
        if let Ok(db) = Database::open(&db_path) {
            for id in real_ids {
                let _ = db.record_file_selection(&id);
                if !query_snapshot.is_empty() {
                    let _ = db.record_query_selection_with_skips(
                        &query_snapshot,
                        &id,
                        &skipped_top_ids,
                    );
                    if was_voice {
                        if let Ok(Some(rec)) = db.get_file_by_id(&id) {
                            let stem = rec
                                .filename
                                .rsplit_once('.')
                                .map_or(rec.filename.as_str(), |(s, _)| s)
                                .replace(['_', '-'], " ");
                            let _ = db.record_voice_correction(&query_snapshot, &stem);
                        }
                    }
                }
            }
        }
    });
}

fn classify_app_bucket(app_name: Option<&str>) -> String {
    use filo_core::search::context::AppContextCategory;
    match filo_core::search::context::classify_target_app(app_name) {
        Some(AppContextCategory::Developer) => "ide",
        Some(AppContextCategory::Communication) => "chat",
        Some(AppContextCategory::Design) => "design",
        Some(AppContextCategory::Productivity) => "productivity",
        None => "other",
    }
    .to_string()
}

fn tray_stats_label(stats: &LocalReflexStats) -> String {
    format!(
        "Grabs this week: {}  ·  100% Local",
        stats.weekly_grabs_count
    )
}

fn build_search_options(state: &DesktopState) -> SearchOptions {
    let target_app = state
        .target_context
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|ctx| ctx.app_name.clone()));
    let screen_context = state.screen_context.lock().ok().and_then(|g| g.clone());
    let (guardrail, blocked) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.sensitive_guardrail_enabled,
                s.custom_blocked_terms.clone(),
            )
        })
        .unwrap_or((true, Vec::new()));
    SearchOptions {
        target_app,
        sensitive_guardrail: guardrail,
        custom_blocked_terms: blocked,
        screen_context,
    }
}

fn emit_to_voice_target<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    let target = app
        .try_state::<DesktopState>()
        .and_then(|st| st.voice_target_window.lock().ok().map(|g| g.clone()))
        .unwrap_or_else(|| "overlay".to_string());
    let _ = app.emit_to(&target, event, payload);
}

fn record_voice_telemetry(app: &AppHandle, voice_ms: u64, outcome: &str) {
    let Some(state) = app.try_state::<DesktopState>() else {
        return;
    };
    let (telemetry_on, mic_pref, noise_mode) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.telemetry_opt_in,
                s.preferred_mic.clone(),
                s.noise_cancellation_mode.clone(),
            )
        })
        .unwrap_or((false, "auto".to_string(), "auto".to_string()));
    if !telemetry_on {
        return;
    }
    let elapsed_ms = state
        .voice_started_at
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .map_or(voice_ms, |t| t.elapsed().as_millis() as u64);
    let wake_us = state.last_wake_us.load(Ordering::Relaxed);
    let search_us = state.last_search_us.load(Ordering::Relaxed);
    let result_count = state.last_results_count.load(Ordering::Relaxed) as usize;
    telemetry::enqueue_event(
        true,
        telemetry::SafeTelemetryEvent {
            ts_hour: telemetry::current_ts_hour_utc(),
            kind: "voice_session".to_string(),
            trigger: "tab_voice".to_string(),
            mic_kind: telemetry::classify_mic_kind(&mic_pref).to_string(),
            noise_mode,
            wake_bucket: telemetry::bucket_wake_us(wake_us).to_string(),
            search_bucket: telemetry::bucket_search_us(search_us).to_string(),
            voice_bucket: telemetry::bucket_voice_ms(voice_ms).to_string(),
            duration_bucket: telemetry::bucket_duration_ms(elapsed_ms).to_string(),
            result_bucket: telemetry::bucket_results(result_count).to_string(),
            selected_rank: 0,
            exit_action: "na".to_string(),
            staged_count: 0,
            had_ocr_hit: false,
            had_cell_hit: false,
            voice_outcome: outcome.to_string(),
            mcp_connected_count: 0,
            mcp_calls_count: 0,
        },
    );
}

fn record_drop_metric_with_action(state: &DesktopState, exit_action: &str, staged_count: usize) {
    record_drop_metric_detailed(state, exit_action, staged_count, None);
}

fn record_drop_metric_detailed(
    state: &DesktopState,
    exit_action: &str,
    staged_count: usize,
    direct_paste_succeeded: Option<bool>,
) {
    state.overlay_had_drop.store(true, Ordering::Relaxed);
    let (telemetry_on, mic_pref, noise_mode) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.telemetry_opt_in,
                s.preferred_mic.clone(),
                s.noise_cancellation_mode.clone(),
            )
        })
        .unwrap_or((false, "auto".to_string(), "auto".to_string()));

    let elapsed_ms = state
        .wake_started
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .map_or(0, |t| t.elapsed().as_millis() as u64);
    let wake_us = state.last_wake_us.load(Ordering::Relaxed);
    let search_us = state.last_search_us.load(Ordering::Relaxed);
    let result_count =
        (state.last_results_count.load(Ordering::Relaxed) as usize).max(staged_count.max(1));
    let from_voice = state.active_query_is_voice.load(Ordering::Relaxed);

    let first_picked_id = state
        .last_picked_file_ids
        .lock()
        .ok()
        .and_then(|g| g.first().cloned());
    let meta_hit = first_picked_id.as_deref().and_then(|fid| {
        state
            .active_results_meta
            .lock()
            .ok()
            .and_then(|m| m.get(fid).cloned())
    });
    let target_app = state
        .target_context
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|ctx| ctx.app_name.clone()));
    let app_bucket = classify_app_bucket(target_app.as_deref());

    let mut selected_rank = 1usize;
    let mut had_ocr = false;
    let mut had_sheet = false;
    let updated_label = if let Ok(mut stats) = state.reflex_stats.lock() {
        let now = filo_core::entitlements::now_unix_secs();
        filo_core::entitlements::sync_week_window(&mut stats, now);
        stats.enabled = telemetry_on;
        let grab_n = staged_count.max(1) as u64;
        stats.drop_count = stats.drop_count.saturating_add(grab_n);
        stats.weekly_grabs_count = stats.weekly_grabs_count.saturating_add(grab_n);
        stats.last_search_to_drop_ms = elapsed_ms;
        stats.total_pick_count = stats.total_pick_count.saturating_add(1);
        if let Some(succeeded) = direct_paste_succeeded {
            stats.paste_attempt_count = stats.paste_attempt_count.saturating_add(1);
            if succeeded {
                stats.paste_success_count = stats.paste_success_count.saturating_add(1);
            }
        }
        if let Some((rank_idx, match_kind, ext)) = meta_hit {
            selected_rank = rank_idx + 1;
            if rank_idx == 0 {
                stats.top1_pick_count = stats.top1_pick_count.saturating_add(1);
            }
            if rank_idx <= 1 {
                stats.top2_pick_count = stats.top2_pick_count.saturating_add(1);
            }
            if match_kind == "ocr" {
                had_ocr = true;
                stats.ocr_hits_count = stats.ocr_hits_count.saturating_add(1);
            }
            if matches!(ext.as_str(), "xlsx" | "xls" | "csv") {
                had_sheet = true;
                stats.excel_skips_estimate = stats.excel_skips_estimate.saturating_add(1);
            }
        }
        *stats.app_pick_counts.entry(app_bucket).or_insert(0) += 1;
        save_reflex_stats(&stats);
        Some(tray_stats_label(&stats))
    } else {
        None
    };

    if let (Some(lbl), Ok(guard)) = (updated_label, state.tray_stats_item.lock()) {
        if let Some(ref item) = *guard {
            let _ = item.set_text(lbl);
        }
    }

    if !telemetry_on {
        return;
    }
    telemetry::enqueue_event(
        true,
        telemetry::SafeTelemetryEvent {
            ts_hour: telemetry::current_ts_hour_utc(),
            kind: "search_session".to_string(),
            trigger: if from_voice {
                "tab_voice".to_string()
            } else {
                "hotkey_search".to_string()
            },
            mic_kind: telemetry::classify_mic_kind(&mic_pref).to_string(),
            noise_mode,
            wake_bucket: telemetry::bucket_wake_us(wake_us).to_string(),
            search_bucket: telemetry::bucket_search_us(search_us).to_string(),
            voice_bucket: "na".to_string(),
            duration_bucket: telemetry::bucket_duration_ms(elapsed_ms).to_string(),
            result_bucket: telemetry::bucket_results(result_count).to_string(),
            selected_rank: selected_rank.min(255) as u8,
            exit_action: exit_action.to_string(),
            staged_count,
            had_ocr_hit: had_ocr,
            had_cell_hit: had_sheet,
            voice_outcome: "na".to_string(),
            mcp_connected_count: 0,
            mcp_calls_count: 0,
        },
    );
}

fn emit_onboarding_drop_if_testing(app: &AppHandle, state: &DesktopState, mode: &str) {
    if state.onboarding_live_test.load(Ordering::Relaxed) {
        let _ = app.emit(
            "onboarding:live-rep",
            OnboardingLiveRepPayload {
                kind: "drop".to_string(),
                mode: mode.to_string(),
            },
        );
    }
}

fn record_drop_metric(state: &DesktopState) {
    record_drop_metric_with_action(state, "drag", 1);
}

fn current_watch_roots(folder_access_mode: &str, custom: &[String]) -> Vec<PathBuf> {
    if folder_access_mode == "full_system" {
        resolve_watch_roots_scoped(macos_native::has_full_disk_access(), true, custom)
    } else {
        resolve_watch_roots_scoped(false, false, custom)
    }
}

#[tauri::command]
fn search_files(
    state: State<'_, DesktopState>,
    query: String,
    mode: Option<SearchMode>,
    limit: Option<usize>,
    from_voice: Option<bool>,
) -> Vec<SearchResult> {
    let search_started = Instant::now();
    state
        .active_query_is_voice
        .store(from_voice.unwrap_or(false), Ordering::Relaxed);
    let max_results = limit.unwrap_or(6).clamp(1, 20);
    let seq = state.search_seq.fetch_add(1, Ordering::Relaxed) + 1;
    let search_mode = mode.unwrap_or_default();
    let options = build_search_options(&state);
    let parsed_cmd = parse_command_intent(&query);
    let effective_query =
        if parsed_cmd.action_hint.is_some() && !parsed_cmd.clean_search_query.is_empty() {
            parsed_cmd.clean_search_query
        } else {
            query.clone()
        };

    // Always return `< 2ms` FTS5 hits immediately so typing never blocks on cold ONNX loads.
    let fts_hits = {
        let Ok(db) = state.read_db.lock() else {
            return Vec::new();
        };
        search_fts_with_options(db.conn(), &effective_query, max_results, &options)
            .unwrap_or_default()
    };
    state.last_search_us.store(
        search_started.elapsed().as_micros() as u64,
        Ordering::Relaxed,
    );
    state
        .last_results_count
        .store(fts_hits.len() as u64, Ordering::Relaxed);

    if let Ok(mut aq) = state.active_query.lock() {
        *aq = effective_query.clone();
    }
    if let Ok(mut meta_map) = state.active_results_meta.lock() {
        meta_map.clear();
        for (idx, item) in fts_hits.iter().enumerate() {
            let mkind = if item.snippet.contains("(OCR)") {
                "ocr".to_string()
            } else if matches!(item.match_type, MatchType::Semantic) {
                "semantic".to_string()
            } else if matches!(item.match_type, MatchType::Cell) {
                "cell".to_string()
            } else {
                "filename".to_string()
            };
            meta_map.insert(
                item.file_id.clone(),
                (idx, mkind, item.extension.to_ascii_lowercase()),
            );
        }
    }

    let semantic_enabled = state
        .settings
        .lock()
        .map(|s| s.semantic_enabled)
        .unwrap_or(true);

    let trimmed = effective_query.trim();
    let looks_like_ext = trimmed.contains('.')
        && !trimmed.contains(' ')
        && trimmed
            .rsplit('.')
            .next()
            .is_some_and(|e| (1..=6).contains(&e.len()));
    let should_refine = semantic_enabled
        && search_mode != SearchMode::Exact
        && trimmed.chars().count() >= 3
        && (!looks_like_ext || fts_hits.is_empty())
        && state.embedder.is_available();

    if should_refine {
        state.embedder.set_search_active(true);
        let fts_ids: Vec<String> = fts_hits.iter().map(|r| r.file_id.clone()).collect();
        let _ = state.search_tx.send(SearchRequest {
            seq,
            raw_query: query,
            query: effective_query,
            mode: search_mode,
            limit: max_results,
            fts_ids,
            options,
        });
    }

    fts_hits
}

#[tauri::command]
fn clear_active_screen_context(state: State<'_, DesktopState>) {
    if let Ok(mut g) = state.screen_context.lock() {
        *g = None;
    }
}

#[tauri::command]
fn block_screen_context_app(state: State<'_, DesktopState>, app_name: String) -> AppSettings {
    if let Ok(mut g) = state.screen_context.lock() {
        *g = None;
    }
    let clean = app_name.trim().to_string();
    if let Ok(mut settings) = state.settings.lock() {
        if !clean.is_empty()
            && !settings
                .screen_context_blocked_apps
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&clean))
        {
            settings.screen_context_blocked_apps.push(clean);
            let _ = settings.save();
        }
        return settings.clone();
    }
    AppSettings::default()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedWakeTranscript {
    pub matched_wake: bool,
    pub remaining: String,
}

#[tauri::command]
fn parse_overlay_voice_command_ipc(
    utterance: String,
    has_results: bool,
) -> Option<VoiceOverlayCommand> {
    parse_overlay_voice_command(&utterance, has_results)
}

#[tauri::command]
fn strip_wake_prefix_ipc(transcript: String) -> ParsedWakeTranscript {
    let (matched_wake, remaining) = strip_wake_prefix(&transcript);
    ParsedWakeTranscript {
        matched_wake,
        remaining,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandsFreeStatusPayload {
    pub enabled: bool,
    pub active: bool,
    pub pause_reason: Option<String>,
    pub calibrated: bool,
    pub sample_count: usize,
    pub wake_phrase: String,
}

fn wake_voiceprint_path() -> PathBuf {
    AppSettings::app_support_dir().join("wake_voiceprint.json")
}

fn detach_hands_free_listener(state: &DesktopState) {
    let stale = state
        .hands_free_listener
        .lock()
        .ok()
        .and_then(|mut g| g.take());
    if let Some(listener) = stale {
        std::thread::spawn(move || drop(listener));
    }
}

fn build_hands_free_status(state: &DesktopState) -> HandsFreeStatusPayload {
    let (enabled, wake_phrase) = state
        .settings
        .lock()
        .map(|s| (s.hands_free_enabled, s.hands_free_wake_phrase.clone()))
        .unwrap_or((false, "Hey Fi/o".to_string()));
    let active = state
        .hands_free_listener
        .lock()
        .map(|g| g.as_ref().is_some_and(|l| l.is_alive()))
        .unwrap_or(false);
    let pause_reason = state
        .hands_free_pause_reason
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let profile = WakeVoiceprintProfile::load(&wake_voiceprint_path());
    let sample_count = profile.sample_count();
    HandsFreeStatusPayload {
        enabled,
        active,
        pause_reason,
        calibrated: sample_count >= 3,
        sample_count,
        wake_phrase,
    }
}

fn sync_hands_free_state(app: &AppHandle) {
    let Some(state) = app.try_state::<DesktopState>() else {
        return;
    };
    let (
        enabled,
        voice_enabled,
        needs_setup,
        pref_mic,
        noise_mode,
        pause_calls,
        battery_saver,
        chime_on,
    ) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.hands_free_enabled,
                s.voice_enabled,
                s.needs_onboarding(),
                s.preferred_mic.clone(),
                s.noise_cancellation_mode.clone(),
                s.hands_free_pause_in_calls,
                s.hands_free_battery_saver,
                s.hands_free_chime_enabled,
            )
        })
        .unwrap_or((
            false,
            true,
            true,
            "auto".to_string(),
            "auto".to_string(),
            true,
            true,
            true,
        ));

    let overlay_visible = app
        .get_webview_window("overlay")
        .is_some_and(|w| macos_native::is_overlay_visible(app, &w));
    let voice_busy = state
        .voice_session
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false)
        || state
            .calibration_capture
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false);

    if !enabled
        || !voice_enabled
        || needs_setup
        || overlay_visible
        || voice_busy
        || !state.asr.is_available()
    {
        detach_hands_free_listener(&state);
        let reason = if !enabled {
            None
        } else if !state.asr.is_available() {
            Some("Download voice pack first".to_string())
        } else {
            None
        };
        let changed = state
            .hands_free_pause_reason
            .lock()
            .map(|mut pr| {
                let c = *pr != reason;
                *pr = reason;
                c
            })
            .unwrap_or(false);
        if changed {
            let _ = app.emit("hands-free:status", build_hands_free_status(&state));
        }
        return;
    }

    let pref_opt = if pref_mic == "auto" {
        None
    } else {
        Some(pref_mic.as_str())
    };
    let has_non_bt = has_non_bluetooth_input_device(pref_opt);
    let pause_check = voice_guard::should_pause_hands_free(pause_calls, battery_saver, has_non_bt);
    if pause_check != voice_guard::HandsFreePauseReason::Active {
        detach_hands_free_listener(&state);
        let notice = pause_check.as_notice();
        let changed = state
            .hands_free_pause_reason
            .lock()
            .map(|mut pr| {
                let c = *pr != notice;
                *pr = notice;
                c
            })
            .unwrap_or(false);
        if changed {
            let _ = app.emit("hands-free:status", build_hands_free_status(&state));
        }
        return;
    }

    let already_listening = state
        .hands_free_listener
        .lock()
        .map(|g| g.as_ref().is_some_and(|l| l.is_alive()))
        .unwrap_or(false);
    if !already_listening {
        detach_hands_free_listener(&state);
    }
    if already_listening {
        if let Ok(mut pr) = state.hands_free_pause_reason.lock() {
            if pr.is_some() {
                *pr = None;
                let _ = app.emit("hands-free:status", build_hands_free_status(&state));
            }
        }
        return;
    }

    let mut profile = WakeVoiceprintProfile::load(&wake_voiceprint_path());
    if let Ok(s) = state.settings.lock() {
        let custom = s.hands_free_wake_phrase.trim();
        if !custom.is_empty() {
            profile.wake_phrase = custom.to_string();
        }
    }
    let hints = state
        .read_db
        .lock()
        .map(|db| filo_core::search::top_voice_context_hints(db.conn(), 60))
        .unwrap_or_default();
    let wake_app = app.clone();
    match HandsFreeListener::start(
        pref_opt.map(ToString::to_string),
        profile,
        Arc::clone(&state.asr),
        noise_mode,
        hints,
        move |outcome| {
            let app_ref = wake_app.clone();
            if let Some(st) = app_ref.try_state::<DesktopState>() {
                detach_hands_free_listener(&st);
            }
            voice_guard::play_soft_earcon("wake", chime_on);
            match outcome {
                WakeVerificationOutcome::WakeAndListen(trailing_16k) => {
                    if let Some(st) = app_ref.try_state::<DesktopState>() {
                        if let Ok(mut pre) = st.pending_wake_preroll.lock() {
                            *pre = if trailing_16k.is_empty() {
                                None
                            } else {
                                Some((trailing_16k, Instant::now()))
                            };
                        }
                    }
                    let _ = app_ref.run_on_main_thread({
                        let wake_inner = app_ref.clone();
                        move || {
                            wake_overlay(&wake_inner, "hands_free_listen", false);
                        }
                    });
                }
                WakeVerificationOutcome::OneBreathQuery(q) => {
                    let _ = app_ref.run_on_main_thread({
                        let wake_inner = app_ref.clone();
                        move || {
                            wake_overlay(&wake_inner, "hands_free", false);
                            let _ =
                                wake_inner.emit("voice:final", VoiceFinalPayload { transcript: q });
                        }
                    });
                }
                WakeVerificationOutcome::Rejected => {}
            }
        },
    ) {
        Ok(listener) => {
            if let Ok(mut guard) = state.hands_free_listener.lock() {
                *guard = Some(listener);
            }
            if let Ok(mut pr) = state.hands_free_pause_reason.lock() {
                *pr = None;
            }
            let _ = app.emit("hands-free:status", build_hands_free_status(&state));
        }
        Err(err) => {
            let msg = if err.to_string().contains("bluetooth_only_mic") {
                "Paused — switch from Bluetooth mic to stay crisp".to_string()
            } else {
                format!("Mic unavailable: {err}")
            };
            if let Ok(mut pr) = state.hands_free_pause_reason.lock() {
                *pr = Some(msg);
            }
            let _ = app.emit("hands-free:status", build_hands_free_status(&state));
        }
    }
}

#[tauri::command]
fn get_hands_free_status(state: State<'_, DesktopState>) -> HandsFreeStatusPayload {
    build_hands_free_status(&state)
}

#[tauri::command]
fn capture_wake_calibration_sample(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<(), String> {
    if let Ok(mut hf) = state.hands_free_listener.lock() {
        *hf = None;
    }
    let mut cal_guard = state
        .calibration_capture
        .lock()
        .map_err(|_| "calibration mutex poisoned".to_string())?;
    if cal_guard.is_some() {
        return Err("Recording already in progress — say 'Hey Fi/o'".to_string());
    }
    let pref_mic = state
        .settings
        .lock()
        .map(|s| s.preferred_mic.clone())
        .unwrap_or_else(|_| "auto".to_string());
    let emit_app = app.clone();
    let session = FallbackCaptureSession::start_for_device(
        Some(&pref_mic),
        true,
        |_lvl| {},
        move |audio_16k| {
            if let Some(st) = emit_app.try_state::<DesktopState>() {
                if let Ok(mut cg) = st.calibration_capture.lock() {
                    *cg = None;
                }
                let path = wake_voiceprint_path();
                let mut profile = WakeVoiceprintProfile::load(&path);
                match enroll_wake_sample(&mut profile, &audio_16k) {
                    Ok(_) => {
                        let _ = profile.save(&path);
                        let status = build_hands_free_status(&st);
                        let _ = emit_app.emit("wake-calibration:updated", status);
                    }
                    Err(e) => {
                        let _ = emit_app.emit("wake-calibration:error", e.to_string());
                    }
                }
            }
        },
    )
    .map_err(|e| e.to_string())?;
    *cal_guard = Some(session);
    Ok(())
}

#[tauri::command]
fn clear_wake_calibration(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> HandsFreeStatusPayload {
    if let Ok(mut cg) = state.calibration_capture.lock() {
        *cg = None;
    }
    let _ = std::fs::remove_file(wake_voiceprint_path());
    let status = build_hands_free_status(&state);
    let _ = app.emit("hands-free:status", status.clone());
    status
}

#[tauri::command]
fn parse_search_command(query: String) -> ParsedCommandIntent {
    parse_command_intent(&query)
}

#[tauri::command]
fn check_guardrail_hidden_count(state: State<'_, DesktopState>, query: String) -> usize {
    let options = build_search_options(&state);
    let parsed_cmd = parse_command_intent(&query);
    let effective = if parsed_cmd.action_hint.is_some() && !parsed_cmd.clean_search_query.is_empty()
    {
        parsed_cmd.clean_search_query
    } else {
        query
    };
    let Ok(db) = state.read_db.lock() else {
        return 0;
    };
    count_hidden_sensitive_matches(db.conn(), &effective, &options)
}

#[tauri::command]
fn resize_overlay(window: tauri::Window, height: f64) -> Result<(), String> {
    let clamped = height.clamp(68.0, 660.0);
    window
        .set_size(LogicalSize::new(640.0, clamped))
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn get_drag_icon_path(state: State<'_, DesktopState>) -> String {
    state.drag_icon_path.to_string_lossy().to_string()
}

#[tauri::command]
fn set_dragging(app: AppHandle, state: State<'_, DesktopState>, dragging: bool, dismiss: bool) {
    state.is_dragging.store(dragging, Ordering::Relaxed);
    if !dragging && dismiss {
        record_drop_metric(&state);
        emit_onboarding_drop_if_testing(&app, &state, "drag");
        if let Some(window) = app.get_webview_window("overlay") {
            macos_native::hide_overlay(&app, &window);
        }
    }
}

#[tauri::command]
fn start_voice_capture(
    app: AppHandle,
    window: tauri::WebviewWindow,
    state: State<'_, DesktopState>,
    auto_stop: Option<bool>,
) -> Result<(), String> {
    detach_hands_free_listener(&state);
    let origin_label = window.label().to_string();
    let mut guard = state
        .voice_session
        .lock()
        .map_err(|_| "voice mutex poisoned".to_string())?;
    if guard.is_some() {
        return Ok(());
    }
    if let Ok(mut target) = state.voice_target_window.lock() {
        *target = origin_label;
    }
    if let Ok(mut started) = state.voice_started_at.lock() {
        *started = Some(Instant::now());
    }

    let (voice_enabled, use_auto_stop, use_system_dictation, folders_ok, preferred_mic, noise_mode) =
        state
            .settings
            .lock()
            .map(|s| {
                (
                    s.voice_enabled,
                    auto_stop.unwrap_or(s.voice_auto_stop),
                    s.use_system_dictation,
                    s.folders_authorized || !s.needs_onboarding(),
                    s.preferred_mic.clone(),
                    s.noise_cancellation_mode.clone(),
                )
            })
            .unwrap_or((
                true,
                auto_stop.unwrap_or(true),
                false,
                false,
                "auto".to_string(),
                "auto".to_string(),
            ));

    if !voice_enabled {
        return Err("Voice search is turned off in Settings -> Voice & Safety".to_string());
    }

    let mut perms = macos_native::check_permissions(folders_ok);
    if perms.microphone_status == "not_determined" {
        perms = macos_native::request_microphone_permission(folders_ok);
    }
    if perms.microphone_status != "granted" {
        if perms.microphone_status == "denied" || perms.microphone_status == "restricted" {
            return Err("Microphone access is off — allow Fi/o in System Settings".to_string());
        }
        #[cfg(target_os = "macos")]
        return Err("Allow microphone access in the macOS prompt, then click Retry".to_string());
        #[cfg(target_os = "windows")]
        return Err(
            "Allow microphone access in Windows Privacy Settings, then click Retry".to_string(),
        );
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        return Err("Allow microphone access in system settings, then click Retry".to_string());
    }

    let make_level_emitter = || {
        let level_gate = Mutex::new(Instant::now() - Duration::from_millis(50));
        let level_app = app.clone();
        move |lvl: f32| {
            if let Ok(mut last) = level_gate.lock() {
                if last.elapsed() >= Duration::from_millis(33) {
                    *last = Instant::now();
                    emit_to_voice_target(&level_app, "voice:level", lvl);
                }
            }
        }
    };

    #[cfg(target_os = "macos")]
    if use_system_dictation && macos_native::apple_speech::is_apple_speech_ready() {
        let contextual_hints = state
            .read_db
            .lock()
            .map(|db| filo_core::search::top_voice_context_hints(db.conn(), 100))
            .unwrap_or_default();
        let partial_app = app.clone();
        let proc_app = app.clone();
        let final_app = app.clone();
        let err_app = app.clone();
        match macos_native::apple_speech::AppleVoiceSession::start_with_mode(
            use_auto_stop,
            &noise_mode,
            contextual_hints,
            make_level_emitter(),
            move |partial| {
                emit_to_voice_target(
                    &partial_app,
                    "voice:partial",
                    VoiceFinalPayload {
                        transcript: partial,
                    },
                );
            },
            move || {
                emit_to_voice_target(&proc_app, "voice:processing", ());
            },
            move |transcript| {
                if let Some(st) = final_app.try_state::<DesktopState>() {
                    if let Ok(mut vs) = st.voice_session.lock() {
                        *vs = None;
                    }
                }
                if transcript.trim().is_empty() {
                    record_voice_telemetry(&final_app, 0, "empty_silence");
                    emit_to_voice_target(
                        &final_app,
                        "voice:error",
                        VoiceErrorPayload {
                            message: "Didn't catch any words — try again or hold Tab".to_string(),
                        },
                    );
                } else {
                    record_voice_telemetry(&final_app, 0, "success");
                    emit_to_voice_target(
                        &final_app,
                        "voice:final",
                        VoiceFinalPayload { transcript },
                    );
                }
            },
            move |err_msg| {
                if let Some(st) = err_app.try_state::<DesktopState>() {
                    if let Ok(mut vs) = st.voice_session.lock() {
                        *vs = None;
                    }
                }
                record_voice_telemetry(&err_app, 0, "error");
                emit_to_voice_target(
                    &err_app,
                    "voice:error",
                    VoiceErrorPayload { message: err_msg },
                );
            },
        ) {
            Ok(apple) => {
                *guard = Some(ActiveVoiceSession::Apple(apple));
                return Ok(());
            }
            Err(err) => {
                eprintln!("Fi/o: system dictation unavailable, falling back to local voice: {err}");
            }
        }
    }
    let _ = use_system_dictation;

    if !state.asr.is_available() {
        return Err(
            "Offline voice pack isn't installed yet (see Setup Wizard / Voice tab)".to_string(),
        );
    }

    let auto_app = app.clone();
    let asr = Arc::clone(&state.asr);
    asr.warm_async();
    let screen_entities: Vec<String> = state
        .screen_context
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|sc| sc.entities.clone()))
        .unwrap_or_default();
    let voice_hints: Vec<String> = state
        .read_db
        .lock()
        .map(|db| {
            filo_core::search::top_voice_context_hints_with_screen(db.conn(), &screen_entities, 80)
        })
        .unwrap_or_default();
    let auto_hints = voice_hints.clone();
    let auto_noise_mode = noise_mode.clone();
    let preroll_16k = state
        .pending_wake_preroll
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .and_then(|(pcm, captured_at)| {
            if captured_at.elapsed() < Duration::from_millis(2_500) {
                Some(pcm)
            } else {
                None
            }
        });
    let session = FallbackCaptureSession::start_for_device_with_preroll(
        Some(&preferred_mic),
        use_auto_stop,
        preroll_16k.as_deref(),
        make_level_emitter(),
        move |audio| {
            emit_to_voice_target(&auto_app, "voice:processing", ());
            if let Some(st) = auto_app.try_state::<DesktopState>() {
                if let Ok(mut vs) = st.voice_session.lock() {
                    *vs = None;
                }
            }
            let t0 = Instant::now();
            let res = asr.transcribe_with_hints_and_mode(&audio, &auto_hints, &auto_noise_mode);
            let voice_ms = t0.elapsed().as_millis() as u64;
            match res {
                Ok(t) if !t.trim().is_empty() => {
                    record_voice_telemetry(&auto_app, voice_ms, "success");
                    emit_to_voice_target(
                        &auto_app,
                        "voice:final",
                        VoiceFinalPayload { transcript: t },
                    );
                }
                Ok(_) => {
                    record_voice_telemetry(&auto_app, voice_ms, "empty_silence");
                    emit_to_voice_target(
                        &auto_app,
                        "voice:error",
                        VoiceErrorPayload {
                            message: "No speech heard — speak closer or click Retry".to_string(),
                        },
                    );
                }
                Err(e) => {
                    record_voice_telemetry(&auto_app, voice_ms, "error");
                    emit_to_voice_target(
                        &auto_app,
                        "voice:error",
                        VoiceErrorPayload {
                            message: e.to_string(),
                        },
                    );
                }
            }
        },
    )
    .map_err(|e| e.to_string())?;

    *guard = Some(ActiveVoiceSession::Moonshine(session));
    Ok(())
}

fn finish_active_voice(app: &AppHandle) {
    let Some(state) = app.try_state::<DesktopState>() else {
        return;
    };
    let existing = state
        .voice_session
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());

    let Some(session) = existing else {
        return;
    };

    match session {
        #[cfg(target_os = "macos")]
        ActiveVoiceSession::Apple(apple) => {
            apple.finish();
        }
        ActiveVoiceSession::Moonshine(fallback) => {
            let audio = fallback.stop();
            emit_to_voice_target(app, "voice:processing", ());
            let asr = Arc::clone(&state.asr);
            let screen_entities: Vec<String> = state
                .screen_context
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|sc| sc.entities.clone()))
                .unwrap_or_default();
            let voice_hints: Vec<String> = state
                .read_db
                .lock()
                .map(|db| {
                    filo_core::search::top_voice_context_hints_with_screen(
                        db.conn(),
                        &screen_entities,
                        80,
                    )
                })
                .unwrap_or_default();
            let noise_mode = state
                .settings
                .lock()
                .map(|s| s.noise_cancellation_mode.clone())
                .unwrap_or_else(|_| "auto".to_string());
            let emit_app = app.clone();
            tauri::async_runtime::spawn(async move {
                let res = tauri::async_runtime::spawn_blocking(move || {
                    let t0 = Instant::now();
                    let out = asr.transcribe_with_hints_and_mode(&audio, &voice_hints, &noise_mode);
                    (out, t0.elapsed().as_millis() as u64)
                })
                .await;
                match res {
                    Ok((Ok(t), voice_ms)) if !t.trim().is_empty() => {
                        record_voice_telemetry(&emit_app, voice_ms, "success");
                        emit_to_voice_target(
                            &emit_app,
                            "voice:final",
                            VoiceFinalPayload { transcript: t },
                        );
                    }
                    Ok((Ok(_), voice_ms)) => {
                        record_voice_telemetry(&emit_app, voice_ms, "empty_silence");
                        emit_to_voice_target(
                            &emit_app,
                            "voice:error",
                            VoiceErrorPayload {
                                message: "No speech heard — hold key while speaking or retry"
                                    .to_string(),
                            },
                        );
                    }
                    Ok((Err(e), voice_ms)) => {
                        record_voice_telemetry(&emit_app, voice_ms, "error");
                        emit_to_voice_target(
                            &emit_app,
                            "voice:error",
                            VoiceErrorPayload {
                                message: e.to_string(),
                            },
                        );
                    }
                    Err(e) => {
                        record_voice_telemetry(&emit_app, 0, "error");
                        emit_to_voice_target(
                            &emit_app,
                            "voice:error",
                            VoiceErrorPayload {
                                message: e.to_string(),
                            },
                        );
                    }
                }
            });
        }
    }
}

pub(crate) fn is_voice_active(app: &AppHandle) -> bool {
    app.try_state::<DesktopState>()
        .and_then(|st| st.voice_session.lock().ok().map(|g| g.is_some()))
        .unwrap_or(false)
}

pub(crate) fn abort_active_voice(app: &AppHandle) {
    let mut should_resync_hf = false;
    let mut had_active = false;
    if let Some(state) = app.try_state::<DesktopState>() {
        if let Ok(mut guard) = state.voice_session.lock() {
            had_active = guard.take().is_some();
        }
        if let Ok(mut sc) = state.screen_context.lock() {
            *sc = None;
        }
        should_resync_hf = state
            .settings
            .lock()
            .map(|s| s.hands_free_enabled)
            .unwrap_or(false);
    }
    if had_active {
        record_voice_telemetry(app, 0, "cancelled");
    }
    emit_to_voice_target(app, "voice:cancelled", ());
    if should_resync_hf {
        let resume_app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            sync_hands_free_state(&resume_app);
        });
    }
}

#[tauri::command]
async fn stop_voice_capture(app: AppHandle) -> Result<(), String> {
    finish_active_voice(&app);
    Ok(())
}

#[tauri::command]
async fn cancel_voice_capture(app: AppHandle) -> Result<(), String> {
    abort_active_voice(&app);
    Ok(())
}

#[tauri::command]
fn list_audio_input_devices() -> Vec<AudioInputDeviceInfo> {
    list_core_audio_devices()
}

#[tauri::command]
fn start_drag_out(
    state: State<'_, DesktopState>,
    file_id: String,
    staged_file_ids: Option<Vec<String>>,
) -> Result<DragPayload, String> {
    let target_ids: Vec<String> = match staged_file_ids {
        Some(ids) if !ids.is_empty() => ids,
        _ => vec![file_id],
    };
    let mut uris = Vec::with_capacity(target_ids.len());
    for fid in &target_ids {
        let path =
            resolve_file_path(&state, fid).ok_or_else(|| format!("unknown file id: {fid}"))?;
        if !filo_core::platform::verify_readable(&path) {
            return Err(format!("file is no longer readable: {}", path.display()));
        }
        uris.push(path.to_string_lossy().to_string());
    }
    let primary_uri = uris
        .first()
        .cloned()
        .ok_or_else(|| "no draggable files supplied".to_string())?;
    spawn_record_selection_and_learn(&state, target_ids);
    state.is_dragging.store(true, Ordering::Relaxed);
    Ok(DragPayload {
        uri: primary_uri,
        uris,
        icon_path: state.drag_icon_path.to_string_lossy().to_string(),
    })
}

#[tauri::command]
fn finish_drag_out(
    app: AppHandle,
    state: State<'_, DesktopState>,
    dismiss: bool,
) -> Result<(), String> {
    state.is_dragging.store(false, Ordering::Relaxed);
    if dismiss {
        record_drop_metric(&state);
        emit_onboarding_drop_if_testing(&app, &state, "drag");
        if let Some(window) = app.get_webview_window("overlay") {
            macos_native::hide_overlay(&app, &window);
        }
    }
    Ok(())
}

#[tauri::command]
fn copy_file_to_clipboard(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
) -> Result<(), String> {
    copy_files_to_clipboard(app, state, vec![file_id])
}

#[tauri::command]
fn copy_files_to_clipboard(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_ids: Vec<String>,
) -> Result<(), String> {
    let mut paths = Vec::with_capacity(file_ids.len());
    for file_id in &file_ids {
        let path = resolve_file_path(&state, file_id)
            .ok_or_else(|| format!("unknown file id: {file_id}"))?;
        paths.push(path);
    }
    let copied_count = paths.len();
    macos_native::copy_files_to_pasteboard(&paths)?;
    spawn_record_selection_and_learn(&state, file_ids);
    let target = state.target_context.lock().ok().and_then(|g| g.clone());
    record_drop_metric_with_action(&state, "copy", copied_count);
    emit_onboarding_drop_if_testing(&app, &state, "copy");
    if let Ok(listener_guard) = state.mcp_listener.lock() {
        if let Some(ref handle) = *listener_guard {
            let staged_browser_files: Vec<StagedBrowserFile> = paths
                .iter()
                .filter_map(|p| {
                    let meta = std::fs::metadata(p).ok()?;
                    let fname = p.file_name()?.to_string_lossy().to_string();
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let mime = match ext.as_str() {
                        "pdf" => "application/pdf",
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "xlsx" => {
                            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                        }
                        "csv" => "text/csv",
                        "md" => "text/markdown",
                        "txt" => "text/plain",
                        _ => "application/octet-stream",
                    };
                    Some(StagedBrowserFile {
                        file_id: fname.clone(),
                        filename: fname,
                        mime_type: mime.to_string(),
                        size_bytes: meta.len(),
                        local_path: p.to_string_lossy().to_string(),
                    })
                })
                .collect();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            handle.stage_handoff_batch(StagedHandoffBatch {
                batch_id: format!("batch-{now}"),
                created_at_ms: now,
                target_app: target.as_ref().and_then(|t| t.app_name.clone()),
                files: staged_browser_files,
            });
        }
    }
    if let Some(window) = app.get_webview_window("overlay") {
        macos_native::hide_overlay(&app, &window);
    }
    handoff::restore_target_focus(target.as_ref());
    Ok(())
}

#[tauri::command]
fn copy_text_to_clipboard(
    app: AppHandle,
    state: State<'_, DesktopState>,
    text: String,
) -> Result<(), String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("nothing to copy".to_string());
    }
    macos_native::copy_text_to_pasteboard(trimmed)?;
    let target = state.target_context.lock().ok().and_then(|g| g.clone());
    record_drop_metric_with_action(&state, "copy", 1);
    if let Some(window) = app.get_webview_window("overlay") {
        macos_native::hide_overlay(&app, &window);
    }
    handoff::restore_target_focus(target.as_ref());
    Ok(())
}

#[tauri::command]
fn copy_extracted_file_text(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
) -> Result<usize, String> {
    let (resolved_path, chunks_text) = if file_id.starts_with("staged:") {
        let staged = resolve_file_path(&state, &file_id)
            .ok_or_else(|| format!("staged file no longer available: {file_id}"))?;
        (staged, String::new())
    } else {
        let db = state
            .read_db
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        let record = db
            .get_file_by_id(&file_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("unknown file id: {file_id}"))?;
        let chunk_joined = db
            .read_file_chunks(&file_id, 0, 40)
            .ok()
            .map(|(_, rows)| {
                rows.into_iter()
                    .map(|(_, t)| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n\n")
            })
            .unwrap_or_default();
        let combined = if !chunk_joined.is_empty() {
            chunk_joined
        } else {
            db.read_spreadsheet_rows(&file_id, None, 50)
                .ok()
                .map(|rows| {
                    rows.into_iter()
                        .map(|(meta, text)| format!("{meta}: {text}"))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default()
        };
        let path = PathBuf::from(record.local_cache_path.unwrap_or(record.uri));
        (path, combined)
    };

    let mut final_text = chunks_text;
    if final_text.trim().is_empty() {
        if let Ok(meta) = std::fs::metadata(&resolved_path) {
            let pdfium_dir = resolve_pdfium_dir(&app);
            if let Ok(parsed) =
                filo_core::parsers::parse_file(&resolved_path, meta.len(), pdfium_dir.as_deref())
            {
                final_text = parsed.chunks.join("\n\n");
            }
        }
    }

    let cleaned: String = final_text.trim().chars().take(64_000).collect();
    if cleaned.is_empty() {
        return Err("no extractable text found in this file".to_string());
    }

    let char_count = cleaned.chars().count();
    macos_native::copy_text_to_pasteboard(&cleaned)?;
    spawn_record_selection_and_learn(&state, vec![file_id]);
    let target = state.target_context.lock().ok().and_then(|g| g.clone());
    record_drop_metric_with_action(&state, "copy_text", 1);
    if let Some(window) = app.get_webview_window("overlay") {
        macos_native::hide_overlay(&app, &window);
    }
    handoff::restore_target_focus(target.as_ref());
    Ok(char_count)
}

#[tauri::command]
fn reveal_file_in_finder(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
) -> Result<(), String> {
    let path =
        resolve_file_path(&state, &file_id).ok_or_else(|| format!("unknown file id: {file_id}"))?;
    if !filo_core::platform::verify_readable(&path) {
        return Err(format!("file is no longer readable: {}", path.display()));
    }
    macos_native::reveal_in_file_manager(&path)?;
    if let Some(window) = app.get_webview_window("overlay") {
        macos_native::hide_overlay(&app, &window);
    }
    Ok(())
}

#[tauri::command]
fn handoff_files(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_ids: Vec<String>,
    mode: Option<String>,
    verify_target: Option<bool>,
) -> Result<HandoffOutcome, String> {
    let mut paths = Vec::with_capacity(file_ids.len());
    for file_id in &file_ids {
        let path = resolve_file_path(&state, file_id)
            .ok_or_else(|| format!("unknown file id: {file_id}"))?;
        if !filo_core::platform::verify_readable(&path) {
            return Err(format!("file is no longer readable: {}", path.display()));
        }
        paths.push(path);
    }
    if paths.is_empty() {
        return Err("no files selected for handoff".to_string());
    }

    macos_native::copy_files_to_pasteboard(&paths)?;
    spawn_record_selection_and_learn(&state, file_ids);

    let target = state.target_context.lock().ok().and_then(|g| g.clone());
    let allow_direct = state
        .settings
        .lock()
        .map(|s| s.direct_handoff_enabled)
        .unwrap_or(false);
    let chime_on = state
        .settings
        .lock()
        .map(|s| s.hands_free_chime_enabled)
        .unwrap_or(true);
    let is_dialog = target.as_ref().is_some_and(|t| t.is_file_dialog);
    let requested_mode = mode.unwrap_or_else(|| {
        if is_dialog {
            "dialog_inject".to_string()
        } else {
            "auto_paste".to_string()
        }
    });

    let staged_target = if requested_mode == "dialog_inject" {
        handoff::resolve_dialog_injection_target(&paths).ok()
    } else {
        None
    };
    let staged_dir = staged_target.as_ref().and_then(|dt| match dt {
        handoff::DialogInjectionTarget::StagedBatch { dir, .. } => {
            Some(dir.to_string_lossy().to_string())
        }
        _ => None,
    });

    let has_ax = handoff::has_accessibility_permission();
    let target_switched = if verify_target.unwrap_or(false) && requested_mode != "copy" {
        handoff::verify_target_unchanged(target.as_ref()).err()
    } else {
        None
    };
    if let Some(ref switched_app) = target_switched {
        record_drop_metric_detailed(&state, "copy", paths.len(), Some(false));
        return Ok(HandoffOutcome {
            action: format!("target_changed:{switched_app}"),
            count: paths.len(),
            target_app: Some(switched_app.clone()),
            is_file_dialog: false,
            staged_dir,
            needs_accessibility: false,
        });
    }
    let needs_ax = requested_mode != "copy" && !has_ax;
    let will_inject = requested_mode != "copy" && allow_direct && has_ax;
    let predicted_action = if !will_inject {
        "copied"
    } else if requested_mode == "dialog_inject" {
        "injected"
    } else {
        "pasted"
    };

    let handoff_action_name = match predicted_action {
        "injected" => "dialog_inject",
        "pasted" => "auto_paste",
        _ => "copy",
    };
    let paste_outcome = if will_inject {
        Some(true)
    } else if requested_mode != "copy" && allow_direct && !has_ax {
        Some(false)
    } else {
        None
    };
    record_drop_metric_detailed(&state, handoff_action_name, paths.len(), paste_outcome);
    emit_onboarding_drop_if_testing(&app, &state, handoff_action_name);
    if let Ok(listener_guard) = state.mcp_listener.lock() {
        if let Some(ref handle) = *listener_guard {
            let staged_browser_files: Vec<StagedBrowserFile> = paths
                .iter()
                .filter_map(|p| {
                    let meta = std::fs::metadata(p).ok()?;
                    let fname = p.file_name()?.to_string_lossy().to_string();
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let mime = match ext.as_str() {
                        "pdf" => "application/pdf",
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "xlsx" => {
                            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                        }
                        "csv" => "text/csv",
                        "md" => "text/markdown",
                        "txt" => "text/plain",
                        _ => "application/octet-stream",
                    };
                    Some(StagedBrowserFile {
                        file_id: fname.clone(),
                        filename: fname,
                        mime_type: mime.to_string(),
                        size_bytes: meta.len(),
                        local_path: p.to_string_lossy().to_string(),
                    })
                })
                .collect();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            handle.stage_handoff_batch(StagedHandoffBatch {
                batch_id: format!("batch-{now}"),
                created_at_ms: now,
                target_app: target.as_ref().and_then(|t| t.app_name.clone()),
                files: staged_browser_files,
            });
        }
    }
    if !needs_ax {
        if let Some(window) = app.get_webview_window("overlay") {
            macos_native::hide_overlay(&app, &window);
        }
    }

    let target_app_name = target.as_ref().and_then(|t| t.app_name.clone());
    if will_inject {
        voice_guard::play_soft_earcon("paste", chime_on);
    }
    let bg_paths = paths.clone();
    let bg_target = target.clone();
    let bg_mode = requested_mode.clone();
    std::thread::spawn(move || {
        let _ = handoff::execute_post_hide_handoff(
            &bg_paths,
            bg_target.as_ref(),
            &bg_mode,
            allow_direct,
            staged_target.as_ref(),
        );
    });

    Ok(HandoffOutcome {
        action: predicted_action.to_string(),
        count: paths.len(),
        target_app: target_app_name,
        is_file_dialog: is_dialog,
        staged_dir,
        needs_accessibility: needs_ax,
    })
}

#[tauri::command]
fn request_accessibility_permission(state: State<'_, DesktopState>) -> PermissionStatus {
    let granted = handoff::request_accessibility_permission();
    let probe = state
        .settings
        .lock()
        .map(|mut s| {
            s.direct_handoff_enabled = true;
            let _ = s.save();
            !s.needs_onboarding() && s.folders_authorized
        })
        .unwrap_or(false);
    let mut perms = macos_native::check_permissions(probe);
    perms.accessibility_granted = perms.accessibility_granted || granted;
    perms
}

#[tauri::command]
fn get_index_status(state: State<'_, DesktopState>) -> IndexStatus {
    state.indexer.status()
}

#[tauri::command]
fn trigger_reindex(state: State<'_, DesktopState>) {
    state.indexer.trigger_rescan();
}

#[tauri::command]
fn get_models_status(state: State<'_, DesktopState>) -> ModelsStatus {
    models_status(&state.models_dir)
}

#[tauri::command]
fn check_permissions(state: State<'_, DesktopState>) -> PermissionStatus {
    let (probe_folders, full_mode, onboarding_pending, custom) = state
        .settings
        .lock()
        .map(|s| {
            let onboarding_pending = s.needs_onboarding();
            let full_mode = s.folder_access_mode == "full_system";
            (
                !onboarding_pending && full_mode && s.folders_authorized,
                full_mode,
                onboarding_pending,
                s.watched_folders.clone(),
            )
        })
        .unwrap_or((false, false, true, Vec::new()));
    let perms = macos_native::check_permissions(probe_folders);
    if !onboarding_pending
        && full_mode
        && perms.full_disk_access
        && !state.fda_scan_started.swap(true, Ordering::Relaxed)
    {
        if let Ok(mut guard) = state.settings.lock() {
            if !guard.folders_authorized {
                guard.folders_authorized = true;
                let _ = guard.save();
            }
        }
        state
            .indexer
            .update_roots(resolve_watch_roots_scoped(true, true, &custom));
    }
    perms
}

#[tauri::command]
fn request_full_disk_access(state: State<'_, DesktopState>) -> Result<PermissionStatus, String> {
    let custom = {
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        settings.folder_access_mode = "full_system".to_string();
        settings.folders_authorized = true;
        settings.save()?;
        settings.watched_folders.clone()
    };

    if macos_native::has_full_disk_access() {
        state.fda_scan_started.store(true, Ordering::Relaxed);
        state
            .indexer
            .update_roots(resolve_watch_roots_scoped(true, true, &custom));
        return Ok(macos_native::check_permissions(true));
    }

    macos_native::open_privacy_settings("full_disk_access")?;
    Ok(macos_native::check_permissions(false))
}

#[tauri::command]
fn allow_and_scan_folders(state: State<'_, DesktopState>) -> Result<PermissionStatus, String> {
    let (mode, custom) = {
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        settings.folder_access_mode = "manual".to_string();
        settings.folders_authorized = true;
        for standard in [
            dirs::desktop_dir(),
            dirs::document_dir(),
            dirs::download_dir(),
        ]
        .into_iter()
        .flatten()
        {
            if standard.exists() {
                let s = standard.to_string_lossy().to_string();
                if !settings.watched_folders.contains(&s) {
                    settings.watched_folders.push(s);
                }
            }
        }
        settings.save()?;
        (
            settings.folder_access_mode.clone(),
            settings.watched_folders.clone(),
        )
    };
    let perms = macos_native::check_permissions(true);
    state
        .indexer
        .update_roots(current_watch_roots(&mode, &custom));
    Ok(perms)
}

#[tauri::command]
fn add_standard_folder(
    state: State<'_, DesktopState>,
    folder: String,
) -> Result<WatchedFoldersPayload, String> {
    let target = match folder.to_ascii_lowercase().as_str() {
        "desktop" => dirs::desktop_dir(),
        "documents" => dirs::document_dir(),
        "downloads" => dirs::download_dir(),
        _ => None,
    }
    .ok_or_else(|| format!("Standard folder '{folder}' not found"))?;

    if !target.exists() {
        return Err(format!("Folder {} does not exist", target.display()));
    }

    let path_str = target.to_string_lossy().to_string();
    {
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        settings.folders_authorized = true;
        if !settings.watched_folders.contains(&path_str) {
            settings.watched_folders.push(path_str);
        }
        settings.save()?;
        state.indexer.update_roots(current_watch_roots(
            &settings.folder_access_mode,
            &settings.watched_folders,
        ));
    }
    Ok(get_watched_folders(state))
}

#[tauri::command]
fn relaunch_app(app: AppHandle) {
    app.restart();
}

#[tauri::command]
async fn request_microphone_permission(
    state: State<'_, DesktopState>,
) -> Result<PermissionStatus, String> {
    let probe = state
        .settings
        .lock()
        .map(|s| s.folders_authorized || !s.needs_onboarding())
        .unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || macos_native::request_microphone_permission(probe))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn request_speech_permission(
    state: State<'_, DesktopState>,
) -> Result<PermissionStatus, String> {
    let probe = state
        .settings
        .lock()
        .map(|s| s.folders_authorized || !s.needs_onboarding())
        .unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || macos_native::request_speech_permission(probe))
        .await
        .map_err(|e| e.to_string())
}

fn register_hotkeys_for_settings(app: &AppHandle, state: &DesktopState) {
    let (search_accel, voice_accel, same) = state
        .settings
        .lock()
        .map(|s| {
            let sa = to_accelerator(&s.hotkey);
            let va = to_accelerator(&s.voice_hotkey);
            let eq = sa == va;
            (sa, va, eq)
        })
        .unwrap_or_else(|_| {
            (
                "Alt+Space".to_string(),
                "Alt+Shift+Space".to_string(),
                false,
            )
        });
    let gs = app.global_shortcut();
    let _ = gs.register(search_accel.as_str());
    if !same {
        let _ = gs.register(voice_accel.as_str());
    }
    state.hotkeys_suspended.store(false, Ordering::SeqCst);
}

#[tauri::command]
fn suspend_hotkeys(app: AppHandle, state: State<'_, DesktopState>) {
    state.hotkeys_suspended.store(true, Ordering::SeqCst);
    let _ = app.global_shortcut().unregister_all();
}

#[tauri::command]
fn resume_hotkeys(app: AppHandle, state: State<'_, DesktopState>) {
    register_hotkeys_for_settings(&app, &state);
}

#[tauri::command]
fn open_privacy_settings(pane: String) -> Result<(), String> {
    macos_native::open_privacy_settings(&pane)
}

#[tauri::command]
fn download_offline_models(app: AppHandle, state: State<'_, DesktopState>) -> Result<(), String> {
    let models_dir = state.models_dir.clone();
    std::thread::Builder::new()
        .name("filo-model-download".to_string())
        .spawn(move || {
            let emit_app = app.clone();
            let result = download_missing_models(&models_dir, |progress| {
                let _ = emit_app.emit("onboarding:download-progress", progress);
            });
            match result {
                Ok(status) => {
                    if let Some(st) = app.try_state::<DesktopState>() {
                        st.indexer.wake_embedder();
                        st.asr.warm_async();
                    }
                    let _ = app.emit("onboarding:download-complete", status);
                }
                Err(err) => {
                    let _ = app.emit("onboarding:download-error", err.to_string());
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_settings(state: State<'_, DesktopState>) -> AppSettings {
    state.settings.lock().map(|s| s.clone()).unwrap_or_default()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, DesktopState>,
    next: AppSettings,
) -> Result<AppSettings, String> {
    let prev = state.settings.lock().map(|s| s.clone()).unwrap_or_default();

    let (search_accel, search_sc) = parse_hotkey_shortcut(&next.hotkey)?;
    let (voice_accel, voice_sc) = parse_hotkey_shortcut(&next.voice_hotkey)?;
    if search_sc == voice_sc {
        return Err("Search and Voice global hotkeys must be different".to_string());
    }

    if prev.hotkey != next.hotkey {
        let gs = app.global_shortcut();
        let old_accel = to_accelerator(&prev.hotkey);
        let _ = gs.unregister(old_accel.as_str());
        if let Err(e) = gs.register(search_accel.as_str()) {
            let _ = gs.register(old_accel.as_str());
            return Err(format!(
                "Failed to register search hotkey '{}': {e}",
                next.hotkey
            ));
        }
        if let Ok(mut guard) = state.search_shortcut.lock() {
            *guard = search_sc;
        }
        if let Ok(items) = state.shortcut_items.lock() {
            for (label, item) in items.iter() {
                let _ = item.set_checked(label == &next.hotkey);
            }
        }
    }

    if prev.voice_hotkey != next.voice_hotkey {
        let gs = app.global_shortcut();
        let old_voice = to_accelerator(&prev.voice_hotkey);
        let _ = gs.unregister(old_voice.as_str());
        if let Err(e) = gs.register(voice_accel.as_str()) {
            let _ = gs.register(old_voice.as_str());
            return Err(format!(
                "Failed to register voice hotkey '{}': {e}",
                next.voice_hotkey
            ));
        }
        if let Ok(mut guard) = state.voice_shortcut.lock() {
            *guard = voice_sc;
        }
    }

    if prev.watched_folders != next.watched_folders
        || prev.folder_access_mode != next.folder_access_mode
    {
        if next.folder_access_mode == "manual" {
            state.fda_scan_started.store(false, Ordering::Relaxed);
        }
        state.indexer.update_roots(current_watch_roots(
            &next.folder_access_mode,
            &next.watched_folders,
        ));
    }

    if prev.deep_doc_reading != next.deep_doc_reading {
        state.indexer.set_deep_parse(next.deep_doc_reading);
        if next.deep_doc_reading {
            state.indexer.trigger_rescan();
        }
    }

    if prev.ocr_enabled != next.ocr_enabled {
        state.indexer.set_ocr_enabled(next.ocr_enabled);
    }

    if prev.semantic_enabled != next.semantic_enabled {
        state.indexer.set_semantic_enabled(next.semantic_enabled);
        if !next.semantic_enabled {
            state.embedder.unload();
        }
    }

    if prev.voice_enabled != next.voice_enabled && !next.voice_enabled {
        state.asr.unload();
    }

    if prev.hands_free_enabled != next.hands_free_enabled
        || prev.hands_free_pause_in_calls != next.hands_free_pause_in_calls
        || prev.hands_free_battery_saver != next.hands_free_battery_saver
        || prev.preferred_mic != next.preferred_mic
        || prev.voice_enabled != next.voice_enabled
    {
        if let Ok(item_guard) = state.hands_free_menu_item.lock() {
            if let Some(ref item) = *item_guard {
                let _ = item.set_checked(next.hands_free_enabled);
            }
        }
        let sync_app = app.clone();
        let next_hf = next.hands_free_enabled;
        std::thread::spawn(move || {
            if next_hf {
                sync_hands_free_state(&sync_app);
            } else if let Some(st) = sync_app.try_state::<DesktopState>() {
                if let Ok(mut hf) = st.hands_free_listener.lock() {
                    *hf = None;
                }
                if let Ok(mut pr) = st.hands_free_pause_reason.lock() {
                    *pr = None;
                }
                let status = build_hands_free_status(&st);
                let _ = sync_app.emit("hands-free:status", status);
            }
        });
    }

    if prev.single_key_trigger != next.single_key_trigger {
        macos_native::set_single_key_trigger_mode(&next.single_key_trigger);
    }

    if prev.mcp_localhost_enabled != next.mcp_localhost_enabled
        || prev.mcp_allowed_folders != next.mcp_allowed_folders
        || prev.mcp_localhost_port != next.mcp_localhost_port
        || prev.sensitive_guardrail_enabled != next.sensitive_guardrail_enabled
        || prev.custom_blocked_terms != next.custom_blocked_terms
    {
        let port_changed = prev.mcp_localhost_port != next.mcp_localhost_port;
        if port_changed && next.mcp_localhost_enabled {
            apply_mcp_listener(&app, false, prev.mcp_localhost_port)?;
        }
        apply_mcp_listener(&app, next.mcp_localhost_enabled, next.mcp_localhost_port)?;
        if let Ok(listener_guard) = state.mcp_listener.lock() {
            if let Some(ref handle) = *listener_guard {
                handle.update_policy(McpPolicy {
                    allowed_folders: next.mcp_allowed_folders.clone(),
                    audit_log_path: Some(AppSettings::app_support_dir().join("mcp_audit.jsonl")),
                    sensitive_guardrail: next.sensitive_guardrail_enabled,
                    custom_blocked_terms: next.custom_blocked_terms.clone(),
                });
            }
        }
    }

    if prev.telemetry_opt_in != next.telemetry_opt_in {
        if let Ok(mut stats) = state.reflex_stats.lock() {
            stats.enabled = next.telemetry_opt_in;
            save_reflex_stats(&stats);
        }
        if !next.telemetry_opt_in {
            telemetry::clear_queue();
        }
    }

    let mut next_saved = next.clone();
    let _ = next_saved.ensure_or_rotate_telemetry_id();

    {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        *guard = next_saved.clone();
        guard.save()?;
    }

    Ok(next_saved)
}

#[tauri::command]
fn complete_onboarding(app: AppHandle, state: State<'_, DesktopState>) -> Result<(), String> {
    let (mode, watched) = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        guard.onboarding_completed = true;
        guard.onboarding_version = CURRENT_ONBOARDING_VERSION;
        guard.save()?;
        (
            guard.folder_access_mode.clone(),
            guard.watched_folders.clone(),
        )
    };
    let roots = current_watch_roots(&mode, &watched);
    if !roots.is_empty() {
        state.indexer.update_roots(roots);
        state.indexer.trigger_rescan();
    }
    if let Some(win) = app.get_webview_window("onboarding") {
        let _ = win.hide();
    }
    restore_accessory_if_idle(&app);
    Ok(())
}

#[tauri::command]
fn get_watched_folders(state: State<'_, DesktopState>) -> WatchedFoldersPayload {
    let (mode, custom) = state
        .settings
        .lock()
        .map(|s| (s.folder_access_mode.clone(), s.watched_folders.clone()))
        .unwrap_or_else(|_| ("manual".to_string(), Vec::new()));
    let has_fda = mode == "full_system" && macos_native::has_full_disk_access();
    let default_roots: Vec<String> = if mode == "full_system" {
        resolve_watch_roots_scoped(has_fda, true, &[])
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect()
    } else {
        Vec::new()
    };
    let active_roots: Vec<String> = current_watch_roots(&mode, &custom)
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    WatchedFoldersPayload {
        default_roots,
        custom_roots: custom,
        active_roots,
    }
}

#[tauri::command]
async fn pick_watched_folder(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<WatchedFoldersPayload, String> {
    let app_clone = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_clone.dialog().file().blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Some(folder) = picked {
        let path_str = folder
            .into_path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        settings.folders_authorized = true;
        if !settings.watched_folders.contains(&path_str) {
            settings.watched_folders.push(path_str);
        }
        settings.save()?;
        state.indexer.update_roots(current_watch_roots(
            &settings.folder_access_mode,
            &settings.watched_folders,
        ));
    }
    Ok(get_watched_folders(state))
}

#[tauri::command]
fn remove_watched_folder(
    state: State<'_, DesktopState>,
    path: String,
) -> Result<WatchedFoldersPayload, String> {
    {
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        settings.watched_folders.retain(|p| p != &path);
        settings.save()?;
        state.indexer.update_roots(current_watch_roots(
            &settings.folder_access_mode,
            &settings.watched_folders,
        ));
    }
    Ok(get_watched_folders(state))
}

#[tauri::command]
fn open_preferences_window(app: AppHandle, tab: Option<String>) {
    open_window_by_label(&app, "preferences");
    if let Some(tab_id) = tab {
        let _ = app.emit("preferences:switch-tab", tab_id);
    }
}

#[tauri::command]
fn open_onboarding_window(app: AppHandle) {
    open_window_by_label(&app, "onboarding");
}

#[tauri::command]
fn get_app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
async fn check_for_updates(app: AppHandle) -> UpdateCheckPayload {
    let current = app.package_info().version.to_string();
    let updater = match app.updater() {
        Ok(u) => u,
        Err(err) => {
            return UpdateCheckPayload {
                available: false,
                current_version: current,
                version: None,
                notes: None,
                error: Some(err.to_string()),
            };
        }
    };

    match updater.check().await {
        Ok(Some(update)) => UpdateCheckPayload {
            available: true,
            current_version: current,
            version: Some(update.version),
            notes: update.body,
            error: None,
        },
        Ok(None) => UpdateCheckPayload {
            available: false,
            current_version: current,
            version: None,
            notes: None,
            error: None,
        },
        Err(err) => UpdateCheckPayload {
            available: false,
            current_version: current,
            version: None,
            notes: None,
            error: Some(err.to_string()),
        },
    }
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("You are already on the latest version".to_string());
    };
    let progress_app = app.clone();
    let mut downloaded = 0usize;
    update
        .download_and_install(
            move |chunk_len, content_len| {
                downloaded += chunk_len;
                let _ = progress_app.emit(
                    "updater:progress",
                    serde_json::json!({ "downloaded": downloaded, "total": content_len }),
                );
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

#[tauri::command]
fn open_external_link(url: String) -> Result<(), String> {
    open_external_url(&url)
}

#[tauri::command]
fn get_entitlements() -> Entitlements {
    Entitlements::default()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticPacket {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub voice_engine: String,
    pub noise_cancellation_mode: String,
    pub semantic_enabled: bool,
    pub ocr_enabled: bool,
    pub deep_doc_reading: bool,
    pub folder_access_mode: String,
    pub watched_folders_count: usize,
    pub indexed_files: u64,
    pub mcp_localhost_enabled: bool,
    pub embeddings_ready: bool,
    pub asr_ready: bool,
    pub microphone_status: String,
    pub accessibility_granted: bool,
    pub full_disk_access: bool,
    pub telemetry_opt_in: bool,
    pub last_wake_us: u64,
    pub avg_wake_us: u64,
    pub drop_count: u64,
    pub last_search_to_drop_ms: u64,
}

fn reflex_stats_path() -> PathBuf {
    AppSettings::app_support_dir().join("reflex_stats.json")
}

fn load_reflex_stats(telemetry_enabled: bool) -> LocalReflexStats {
    if let Ok(raw) = std::fs::read_to_string(reflex_stats_path()) {
        if let Ok(mut parsed) = serde_json::from_str::<LocalReflexStats>(&raw) {
            parsed.enabled = telemetry_enabled;
            return parsed;
        }
    }
    LocalReflexStats {
        enabled: telemetry_enabled,
        ..Default::default()
    }
}

fn save_reflex_stats(stats: &LocalReflexStats) {
    let path = reflex_stats_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(body) = serde_json::to_string_pretty(stats) {
        let _ = std::fs::write(path, body);
    }
}

#[tauri::command]
fn get_diagnostic_packet(app: AppHandle, state: State<'_, DesktopState>) -> DiagnosticPacket {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let idx = state.indexer.status();
    let mods = models_status(&state.models_dir);
    let perms = macos_native::check_permissions(false);
    let stats = state
        .reflex_stats
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    DiagnosticPacket {
        app_version: app.package_info().version.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        voice_engine: if settings.use_system_dictation {
            "system_dictation".to_string()
        } else {
            "offline_neural".to_string()
        },
        noise_cancellation_mode: settings.noise_cancellation_mode,
        semantic_enabled: settings.semantic_enabled,
        ocr_enabled: settings.ocr_enabled,
        deep_doc_reading: settings.deep_doc_reading,
        folder_access_mode: settings.folder_access_mode,
        watched_folders_count: settings.watched_folders.len(),
        indexed_files: idx.indexed_files,
        mcp_localhost_enabled: settings.mcp_localhost_enabled,
        embeddings_ready: mods.embeddings_ready,
        asr_ready: mods.asr_ready,
        microphone_status: perms.microphone_status,
        accessibility_granted: perms.accessibility_granted,
        full_disk_access: perms.full_disk_access,
        telemetry_opt_in: settings.telemetry_opt_in,
        last_wake_us: state.last_wake_us.load(Ordering::Relaxed),
        avg_wake_us: stats.avg_wake_us,
        drop_count: stats.drop_count,
        last_search_to_drop_ms: stats.last_search_to_drop_ms,
    }
}

#[tauri::command]
fn get_local_reflex_stats(state: State<'_, DesktopState>) -> LocalReflexStats {
    state
        .reflex_stats
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn get_reflex_metrics(state: State<'_, DesktopState>) -> ReflexMetrics {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    ReflexMetrics {
        last_wake_us: state.last_wake_us.load(Ordering::Relaxed),
        hotkey: settings.hotkey,
        voice_hotkey: settings.voice_hotkey,
        voice_trigger: settings.voice_trigger,
        single_key_chord_safe: macos_native::is_single_key_hook_safe(),
    }
}

#[tauri::command]
fn set_onboarding_live_test(state: State<'_, DesktopState>, enabled: bool) {
    state.onboarding_live_test.store(enabled, Ordering::Relaxed);
}

#[tauri::command]
async fn submit_feedback_direct(
    app: AppHandle,
    state: State<'_, DesktopState>,
    symptom_id: String,
    category_label: String,
    note: String,
) -> Result<telemetry::DirectFeedbackResult, String> {
    let packet = get_diagnostic_packet(app, state);
    tauri::async_runtime::spawn_blocking(move || {
        telemetry::submit_feedback_direct(&symptom_id, &category_label, &note, &packet)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn sync_telemetry_now(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<usize, String> {
    let (enabled, install_id) = state
        .settings
        .lock()
        .map(|mut s| {
            if s.telemetry_opt_in && s.ensure_or_rotate_telemetry_id() {
                let _ = s.save();
            }
            (s.telemetry_opt_in, s.telemetry_install_id.clone())
        })
        .unwrap_or((false, String::new()));
    let ver = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        telemetry::flush_queue_if_ready(enabled, &install_id, &ver)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct McpClientStatus {
    id: String,
    name: String,
    description: String,
    installed: bool,
    detected: bool,
    config_path: String,
}

fn filo_mcp_executable() -> String {
    #[cfg(target_os = "macos")]
    {
        let apps_bin = std::path::Path::new("/Applications/Filo.app/Contents/MacOS/filo");
        if apps_bin.exists() {
            return apps_bin.to_string_lossy().to_string();
        }
    }
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "filo".to_string())
}

fn mcp_client_targets() -> Vec<(&'static str, &'static str, &'static str, PathBuf)> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    #[cfg(target_os = "macos")]
    let claude_path = home.join("Library/Application Support/Claude/claude_desktop_config.json");
    #[cfg(not(target_os = "macos"))]
    let claude_path = dirs::config_dir()
        .unwrap_or_else(|| home.join(".config"))
        .join("Claude/claude_desktop_config.json");

    vec![
        (
            "claude",
            "Claude Desktop",
            "Let Claude query your indexed files & Excel cells over stdio",
            claude_path,
        ),
        (
            "claude_code",
            "Claude Code",
            "Plug Fi/o read-only file lookup directly into Claude Code CLI",
            home.join(".claude.json"),
        ),
        (
            "cursor",
            "Cursor",
            "Give Cursor instant local read-only file handles via MCP",
            home.join(".cursor/mcp.json"),
        ),
        (
            "windsurf",
            "Windsurf",
            "Register Fi/o as a local file tool inside Windsurf",
            home.join(".codeium/windsurf/mcp_config.json"),
        ),
        (
            "antigravity",
            "Antigravity",
            "Register Fi/o MCP server globally inside Antigravity",
            home.join(".gemini/antigravity/mcp_config.json"),
        ),
        (
            "vscode",
            "VS Code",
            "Configure Fi/o read-only MCP tools inside Visual Studio Code",
            dirs::config_dir()
                .unwrap_or_else(|| home.join(".config"))
                .join("Code/User/mcp.json"),
        ),
    ]
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct McpTestResult {
    ok: bool,
    latency_ms: u64,
    executable: String,
    tools_count: usize,
    sample_hits: usize,
    message: String,
}

fn inspect_mcp_clients() -> Vec<McpClientStatus> {
    mcp_client_targets()
        .into_iter()
        .map(|(id, name, desc, path)| {
            let detected = path.parent().is_some_and(|p| p.exists());
            let section_key = if id == "vscode" {
                "servers"
            } else {
                "mcpServers"
            };
            let installed = std::fs::read_to_string(&path)
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .and_then(|v| v.get(section_key)?.get("filo").cloned())
                .is_some();
            McpClientStatus {
                id: id.to_string(),
                name: name.to_string(),
                description: desc.to_string(),
                installed,
                detected,
                config_path: path.to_string_lossy().to_string(),
            }
        })
        .collect()
}

#[tauri::command]
fn get_mcp_clients_status() -> Vec<McpClientStatus> {
    inspect_mcp_clients()
}

#[tauri::command]
fn install_mcp_client(client_id: String) -> Result<Vec<McpClientStatus>, String> {
    let (_, _, _, path) = mcp_client_targets()
        .into_iter()
        .find(|(id, _, _, _)| *id == client_id)
        .ok_or_else(|| format!("Unknown MCP client: {client_id}"))?;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut root: serde_json::Value = if path.exists() {
        let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if raw.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(&raw)
                .map_err(|e| format!("Existing config {} is invalid JSON: {e}", path.display()))?
        }
    } else {
        serde_json::json!({})
    };

    let section_key = if client_id == "vscode" {
        "servers"
    } else {
        "mcpServers"
    };
    let obj = root
        .as_object_mut()
        .ok_or_else(|| "MCP config root must be a JSON object".to_string())?;
    let servers = obj
        .entry(section_key)
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(|| format!("{section_key} must be a JSON object"))?;

    let entry = if client_id == "vscode" {
        serde_json::json!({
            "type": "stdio",
            "command": filo_mcp_executable(),
            "args": ["--mcp"]
        })
    } else {
        serde_json::json!({
            "command": filo_mcp_executable(),
            "args": ["--mcp"]
        })
    };
    servers.insert("filo".to_string(), entry);

    let formatted = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    std::fs::write(&path, format!("{formatted}\n")).map_err(|e| e.to_string())?;
    Ok(inspect_mcp_clients())
}

#[tauri::command]
fn get_mcp_config_snippet() -> String {
    let exe = filo_mcp_executable();
    serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "filo": {
                "command": exe,
                "args": ["--mcp"]
            }
        }
    }))
    .unwrap_or_default()
}

#[tauri::command]
fn test_mcp_server() -> McpTestResult {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};

    let exe = filo_mcp_executable();
    let started = Instant::now();
    let mut child = match Command::new(&exe)
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return McpTestResult {
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                executable: exe,
                tools_count: 0,
                sample_hits: 0,
                message: format!("Failed to spawn filo --mcp: {e}"),
            };
        }
    };

    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        return McpTestResult {
            ok: false,
            latency_ms: started.elapsed().as_millis() as u64,
            executable: exe,
            tools_count: 0,
            sample_hits: 0,
            message: "MCP stdin unavailable".to_string(),
        };
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        return McpTestResult {
            ok: false,
            latency_ms: started.elapsed().as_millis() as u64,
            executable: exe,
            tools_count: 0,
            sample_hits: 0,
            message: "MCP stdout unavailable".to_string(),
        };
    };

    let write_res = writeln!(
        stdin,
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{{}}}}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{{}}}}\n{{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{{\"name\":\"search_local_files\",\"arguments\":{{\"query\":\"md\",\"mode\":\"exact\",\"limit\":3}}}}}}"
    )
    .and_then(|()| stdin.flush());
    drop(stdin);

    let mut tools_count = 0usize;
    let mut sample_hits = 0usize;
    let mut init_ok = false;

    if write_res.is_ok() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                match v.get("id").and_then(serde_json::Value::as_i64) {
                    Some(1) => {
                        init_ok = v.get("result").is_some();
                    }
                    Some(2) => {
                        tools_count = v
                            .get("result")
                            .and_then(|r| r.get("tools"))
                            .and_then(serde_json::Value::as_array)
                            .map_or(0, Vec::len);
                    }
                    Some(3) => {
                        sample_hits = v
                            .get("result")
                            .and_then(|r| r.get("structuredContent"))
                            .and_then(|s| s.get("results"))
                            .and_then(serde_json::Value::as_array)
                            .map_or(0, Vec::len);
                    }
                    _ => {}
                }
            }
        }
    }
    let _ = child.wait();
    let latency_ms = started.elapsed().as_millis() as u64;
    let ok = init_ok && tools_count >= 2;
    let message = if ok {
        format!("Verified live stdio MCP ({tools_count} tools ready, {sample_hits} sample results) in {latency_ms} ms")
    } else {
        "MCP handshake did not return tools/list cleanly".to_string()
    };

    McpTestResult {
        ok,
        latency_ms,
        executable: exe,
        tools_count,
        sample_hits,
        message,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpBridgeInfo {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
    pub allowed_folders: Vec<String>,
}

#[tauri::command]
fn get_mcp_bridge_info(state: State<'_, DesktopState>) -> McpBridgeInfo {
    state
        .settings
        .lock()
        .map(|s| McpBridgeInfo {
            enabled: s.mcp_localhost_enabled,
            port: s.mcp_localhost_port,
            token: s.mcp_bridge_token.clone(),
            allowed_folders: s.mcp_allowed_folders.clone(),
        })
        .unwrap_or(McpBridgeInfo {
            enabled: false,
            port: 3791,
            token: String::new(),
            allowed_folders: Vec::new(),
        })
}

#[tauri::command]
fn get_mcp_audit_logs(limit: Option<usize>) -> Vec<serde_json::Value> {
    let path = AppSettings::app_support_dir().join("mcp_audit.jsonl");
    read_mcp_audit_logs(&path, limit.unwrap_or(20))
}

#[tauri::command]
fn set_mcp_allowed_folders(
    state: State<'_, DesktopState>,
    folders: Vec<String>,
) -> Result<Vec<String>, String> {
    let updated = {
        let mut settings = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        settings.mcp_allowed_folders = folders;
        settings.save()?;
        settings.mcp_allowed_folders.clone()
    };
    let (guardrail_on, custom_blocked) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.sensitive_guardrail_enabled,
                s.custom_blocked_terms.clone(),
            )
        })
        .unwrap_or((true, Vec::new()));
    if let Ok(listener_guard) = state.mcp_listener.lock() {
        if let Some(ref handle) = *listener_guard {
            handle.update_policy(McpPolicy {
                allowed_folders: updated.clone(),
                audit_log_path: Some(AppSettings::app_support_dir().join("mcp_audit.jsonl")),
                sensitive_guardrail: guardrail_on,
                custom_blocked_terms: custom_blocked,
            });
        }
    }
    Ok(updated)
}

#[tauri::command]
fn get_file_preview_info(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
    active_query: Option<String>,
) -> Result<FilePreviewInfo, String> {
    let (record, aliases, preview_excerpt) = {
        let db = state
            .read_db
            .lock()
            .map_err(|_| "db lock poisoned".to_string())?;
        let record = db
            .get_file_by_id(&file_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("unknown file id: {file_id}"))?;
        let aliases = db.aliases_for_file(&file_id).unwrap_or_default();
        let excerpt = db
            .read_file_chunks(&file_id, 0, 1)
            .ok()
            .and_then(|(_, rows)| rows.into_iter().next().map(|(_, text)| text))
            .map(|t| {
                let compact: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
                compact.chars().take(160).collect::<String>()
            })
            .filter(|s| !s.is_empty())
            .or_else(|| {
                db.read_spreadsheet_rows(&file_id, active_query.as_deref(), 1)
                    .ok()
                    .and_then(|rows| rows.into_iter().next())
                    .map(|(meta, text)| {
                        let line = format!("{meta}: {text}");
                        line.chars().take(160).collect::<String>()
                    })
                    .filter(|s| !s.is_empty())
            });
        (record, aliases, excerpt)
    };
    let path = PathBuf::from(record.local_cache_path.as_ref().unwrap_or(&record.uri));
    let pdfium_dir = resolve_pdfium_dir(&app);
    let media = inspect_file_media_meta(&path, &record.extension, pdfium_dir.as_deref());
    let target_app = state
        .target_context
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|ctx| ctx.app_name.clone()));
    Ok(FilePreviewInfo {
        file_id: record.id,
        filename: record.filename,
        extension: record.extension.clone(),
        uri: record.uri,
        size_bytes: record.size_bytes,
        modified_at: record.modified_at,
        aliases,
        supported_actions: supported_actions_for_extension(
            &record.extension,
            active_query.as_deref(),
        ),
        context_label: context_app_profile_label(target_app.as_deref()).map(ToString::to_string),
        preview_excerpt,
        page_count: media.page_count,
        dimensions: media.dimensions,
        sheet_names: media.sheet_names,
    })
}

#[tauri::command]
fn transform_and_stage_file(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
    action: TransformAction,
) -> Result<TransformOutput, String> {
    let path =
        resolve_file_path(&state, &file_id).ok_or_else(|| format!("unknown file id: {file_id}"))?;
    let pdfium_dir = resolve_pdfium_dir(&app);
    let out = execute_transform_to_cache_with_models(
        &path,
        &action,
        pdfium_dir.as_deref(),
        Some(&state.models_dir),
    )
    .map_err(|e| e.to_string())?;
    spawn_record_selection_and_learn(&state, vec![file_id]);
    Ok(out)
}

#[tauri::command]
fn execute_action_hint_on_file(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
    hint: CommandActionHint,
    active_query: Option<String>,
) -> Result<TransformOutput, String> {
    let path =
        resolve_file_path(&state, &file_id).ok_or_else(|| format!("unknown file id: {file_id}"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let action = resolve_transform_for_file(&hint, &ext, active_query.as_deref().unwrap_or(""))
        .ok_or_else(|| format!("that action is not available for .{ext} files"))?;
    let pdfium_dir = resolve_pdfium_dir(&app);
    let out = execute_transform_to_cache_with_models(
        &path,
        &action,
        pdfium_dir.as_deref(),
        Some(&state.models_dir),
    )
    .map_err(|e| e.to_string())?;
    spawn_record_selection_and_learn(&state, vec![file_id]);
    Ok(out)
}

#[tauri::command]
fn batch_transform_and_stage(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_ids: Vec<String>,
    action: BatchTransformAction,
) -> Result<BatchTransformOutput, String> {
    let mut paths = Vec::with_capacity(file_ids.len());
    for fid in &file_ids {
        let p = resolve_file_path(&state, fid).ok_or_else(|| format!("unknown file id: {fid}"))?;
        paths.push(p);
    }
    let pdfium_dir = resolve_pdfium_dir(&app);
    let out = execute_batch_transform_to_cache(&paths, &action, pdfium_dir.as_deref())
        .map_err(|e| e.to_string())?;
    spawn_record_selection_and_learn(&state, file_ids);
    Ok(out)
}

#[tauri::command]
fn set_file_alias(
    state: State<'_, DesktopState>,
    file_id: String,
    alias: String,
) -> Result<FileAliasRecord, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.set_file_alias(&file_id, &alias)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn rename_file_alias(
    state: State<'_, DesktopState>,
    file_id: String,
    old_alias: String,
    new_alias: String,
) -> Result<FileAliasRecord, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.rename_file_alias(&file_id, &old_alias, &new_alias)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_file_alias(
    state: State<'_, DesktopState>,
    file_id: String,
    alias: String,
) -> Result<bool, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.remove_file_alias(&file_id, &alias)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_file_aliases(state: State<'_, DesktopState>) -> Result<Vec<FileAliasRecord>, String> {
    let db = state
        .read_db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?;
    db.list_file_aliases().map_err(|e| e.to_string())
}

#[tauri::command]
fn search_files_for_alias(
    state: State<'_, DesktopState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchResult>, String> {
    let cap = limit.unwrap_or(6).clamp(1, 15);
    let (guardrail_on, custom_blocked) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.sensitive_guardrail_enabled,
                s.custom_blocked_terms.clone(),
            )
        })
        .unwrap_or((true, Vec::new()));

    let db = state
        .read_db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?;

    let trimmed = query.trim();
    if trimmed.is_empty() {
        let mut recent = db
            .list_recent_files(cap * 2, None, None)
            .map_err(|e| e.to_string())?;
        if guardrail_on {
            recent.retain(|r| !is_sensitive_path(&r.uri, &r.filename, &custom_blocked));
        }
        return Ok(recent
            .into_iter()
            .take(cap)
            .map(|r| SearchResult {
                file_id: r.id,
                filename: r.filename,
                extension: r.extension,
                snippet: short_parent_hint(&r.uri),
                uri: r.uri,
                source_type: r.source_type,
                match_type: MatchType::Filename,
                modified_at: r.modified_at,
                score: 1.0,
                matched_alias: None,
            })
            .collect());
    }

    let opts = SearchOptions {
        sensitive_guardrail: guardrail_on,
        custom_blocked_terms: custom_blocked,
        ..Default::default()
    };
    search_fts_with_options(db.conn(), trimmed, cap, &opts).map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_alias_file(
    app: AppHandle,
    state: State<'_, DesktopState>,
) -> Result<Option<SearchResult>, String> {
    let app_clone = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_clone.dialog().file().blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_resp) = picked else {
        return Ok(None);
    };
    let path = file_resp.into_path().map_err(|e| e.to_string())?;
    let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let uri = canonical.to_string_lossy().to_string();

    let filename = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    let extension = canonical
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let meta = std::fs::metadata(&canonical).map_err(|e| e.to_string())?;
    let size_bytes = meta.len();
    let modified_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    if let Some(existing) = db.get_file_by_uri(&uri).map_err(|e| e.to_string())? {
        return Ok(Some(SearchResult {
            file_id: existing.id,
            filename: existing.filename,
            extension: existing.extension,
            snippet: short_parent_hint(&existing.uri),
            uri: existing.uri,
            source_type: existing.source_type,
            match_type: MatchType::Filename,
            modified_at: existing.modified_at,
            score: 1.0,
            matched_alias: None,
        }));
    }

    let entry = FileMetadata {
        source_type: SourceType::Local,
        external_id: None,
        uri: uri.clone(),
        filename,
        extension,
        size_bytes,
        modified_at,
        content_hash: None,
        local_cache_path: None,
    };
    db.upsert_filename_batch(&[entry])
        .map_err(|e| e.to_string())?;
    let saved = db
        .get_file_by_uri(&uri)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "could not register selected file".to_string())?;
    Ok(Some(SearchResult {
        file_id: saved.id,
        filename: saved.filename,
        extension: saved.extension,
        snippet: short_parent_hint(&saved.uri),
        uri: saved.uri,
        source_type: saved.source_type,
        match_type: MatchType::Filename,
        modified_at: saved.modified_at,
        score: 1.0,
        matched_alias: None,
    }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PillLandedPayload {
    pub file_id: String,
    pub filename: String,
    pub uri: String,
    pub extension: String,
    pub thumbnail_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JustLandedFile {
    #[serde(flatten)]
    pub result: SearchResult,
    pub thumbnail_data_url: Option<String>,
}

fn is_desktop_or_downloads_uri(uri: &str) -> bool {
    let p = PathBuf::from(uri);
    let in_desktop = dirs::desktop_dir().is_some_and(|d| p.starts_with(&d));
    let in_downloads = dirs::download_dir().is_some_and(|d| p.starts_with(&d));
    if in_desktop || in_downloads {
        return true;
    }
    let lower = uri.to_ascii_lowercase();
    lower.contains("/desktop/")
        || lower.contains("\\desktop\\")
        || lower.contains("/downloads/")
        || lower.contains("\\downloads\\")
}

#[tauri::command]
fn get_just_landed_files(
    app: AppHandle,
    state: State<'_, DesktopState>,
    limit: Option<usize>,
) -> Result<Vec<JustLandedFile>, String> {
    let cap = limit.unwrap_or(4).clamp(1, 10);
    let pdfium_dir = resolve_pdfium_dir(&app);
    let (guardrail_on, custom_blocked) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.sensitive_guardrail_enabled,
                s.custom_blocked_terms.clone(),
            )
        })
        .unwrap_or((true, Vec::new()));

    let db = state
        .read_db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?;
    let recent = db
        .list_recent_files(40, None, None)
        .map_err(|e| e.to_string())?;

    let mut landed = Vec::new();
    let mut fallback = Vec::new();
    for r in recent {
        if r.filename.starts_with('.') {
            continue;
        }
        if guardrail_on && is_sensitive_path(&r.uri, &r.filename, &custom_blocked) {
            continue;
        }
        let thumbnail_data_url = filo_core::transforms::generate_micro_thumbnail_with_pdfium(
            Path::new(&r.uri),
            pdfium_dir.as_deref(),
        );
        let item = JustLandedFile {
            result: SearchResult {
                file_id: r.id,
                filename: r.filename,
                extension: r.extension,
                snippet: short_parent_hint(&r.uri),
                uri: r.uri.clone(),
                source_type: r.source_type,
                match_type: MatchType::Filename,
                modified_at: r.modified_at,
                score: 1.0,
                matched_alias: None,
            },
            thumbnail_data_url,
        };
        if is_desktop_or_downloads_uri(&r.uri) {
            landed.push(item);
        } else if fallback.len() < cap {
            fallback.push(item);
        }
        if landed.len() >= cap {
            break;
        }
    }
    if landed.is_empty() {
        return Ok(fallback);
    }
    Ok(landed)
}

#[tauri::command]
fn run_quick_hotkey_transform(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
    preset: String,
) -> Result<TransformOutput, String> {
    let path =
        resolve_file_path(&state, &file_id).ok_or_else(|| format!("unknown file id: {file_id}"))?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let action = match preset.as_str() {
        "1" | "compress" => match ext.as_str() {
            "pdf" => TransformAction::PdfCompress,
            "png" | "jpg" | "jpeg" | "webp" => TransformAction::ImageResize {
                max_dimension: 1280,
            },
            _ => TransformAction::DocToPdf,
        },
        "2" | "pdf" => match ext.as_str() {
            "pdf" => TransformAction::PdfSplit {
                page_range: "1-2".to_string(),
            },
            "xlsx" | "xls" | "ods" | "csv" | "tsv" => TransformAction::SpreadsheetToPdf {
                filter_query: String::new(),
                max_rows: 100,
            },
            "png" | "jpg" | "jpeg" | "webp" => TransformAction::ImageToPdf,
            _ => TransformAction::DocToPdf,
        },
        "3" | "portable" => match ext.as_str() {
            "pdf" => TransformAction::PdfToDocx,
            "png" | "jpg" | "jpeg" | "webp" => TransformAction::ImageConvert {
                format: filo_core::transforms::ImageOutputFormat::Webp,
                quality: 86,
            },
            "docx" => TransformAction::DocToText,
            "txt" | "md" | "markdown" => TransformAction::TextToDocx,
            "xlsx" | "xls" | "ods" | "csv" | "tsv" => TransformAction::SpreadsheetSlice {
                filter_query: String::new(),
                max_rows: 100,
            },
            _ => TransformAction::DocToPdf,
        },
        _ => return Err("unknown quick hotkey transform preset".to_string()),
    };
    let pdfium_dir = resolve_pdfium_dir(&app);
    let out = execute_transform_to_cache_with_models(
        &path,
        &action,
        pdfium_dir.as_deref(),
        Some(&state.models_dir),
    )
    .map_err(|e| e.to_string())?;
    spawn_record_selection_and_learn(&state, vec![file_id]);
    Ok(out)
}

fn format_git_aware_at_path(abs: &Path) -> String {
    let mut cur = abs.parent();
    for _ in 0..8 {
        let Some(dir) = cur else {
            break;
        };
        if dir.join(".git").exists() {
            if let Ok(rel) = abs.strip_prefix(dir) {
                let rel_slash = rel.to_string_lossy().replace('\\', "/");
                return format!("@{rel_slash}");
            }
        }
        cur = dir.parent();
    }
    format!("@{}", abs.to_string_lossy())
}

#[tauri::command]
fn copy_ide_at_path(
    app: AppHandle,
    state: State<'_, DesktopState>,
    file_id: String,
) -> Result<String, String> {
    let path =
        resolve_file_path(&state, &file_id).ok_or_else(|| format!("unknown file id: {file_id}"))?;
    if !filo_core::platform::verify_readable(&path) {
        return Err(format!("file is no longer readable: {}", path.display()));
    }
    let abs = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let formatted = format_git_aware_at_path(&abs);
    macos_native::copy_text_to_pasteboard(&formatted)?;
    spawn_record_selection_and_learn(&state, vec![file_id]);
    let target = state.target_context.lock().ok().and_then(|g| g.clone());
    let direct_handoff_on = state
        .settings
        .lock()
        .map(|s| s.direct_handoff_enabled)
        .unwrap_or(false);
    record_drop_metric_detailed(
        &state,
        "ide_at_path",
        1,
        if direct_handoff_on {
            Some(handoff::has_accessibility_permission())
        } else {
            None
        },
    );
    if let Some(window) = app.get_webview_window("overlay") {
        macos_native::hide_overlay(&app, &window);
    }
    let _ =
        handoff::execute_post_hide_handoff(&[], target.as_ref(), "paste", direct_handoff_on, None);
    Ok(formatted)
}

#[tauri::command]
fn dismiss_ambient_pill(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("pill") {
        macos_native::hide_ambient_pill(&win);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceCorrectionRecord {
    pub heard_norm: String,
    pub target_term: String,
    pub confirm_count: i64,
}

#[tauri::command]
fn list_voice_corrections(
    state: State<'_, DesktopState>,
) -> Result<Vec<VoiceCorrectionRecord>, String> {
    let db = state
        .read_db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?;
    let rows = db.list_voice_corrections().map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(
            |(heard_norm, target_term, confirm_count)| VoiceCorrectionRecord {
                heard_norm,
                target_term,
                confirm_count,
            },
        )
        .collect())
}

#[tauri::command]
fn remove_voice_correction(
    state: State<'_, DesktopState>,
    heard_norm: String,
    target_term: String,
) -> Result<bool, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.remove_voice_correction(&heard_norm, &target_term)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_voice_corrections(state: State<'_, DesktopState>) -> Result<usize, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.clear_voice_corrections().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_learned_aliases(
    state: State<'_, DesktopState>,
) -> Result<Vec<filo_core::db::LearnedQueryAliasRecord>, String> {
    let db = state
        .read_db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?;
    db.list_learned_aliases().map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_learned_alias(
    state: State<'_, DesktopState>,
    query_norm: String,
    file_id: String,
) -> Result<bool, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.remove_learned_alias(&query_norm, &file_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn promote_learned_alias(
    state: State<'_, DesktopState>,
    query_norm: String,
    file_id: String,
) -> Result<Vec<FileAliasRecord>, String> {
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    let _ = db
        .set_file_alias(&file_id, &query_norm)
        .map_err(|e| e.to_string())?;
    let _ = db.remove_learned_alias(&query_norm, &file_id);
    db.list_file_aliases().map_err(|e| e.to_string())
}

#[tauri::command]
fn export_team_alias_pack_json(
    state: State<'_, DesktopState>,
    pack_name: String,
) -> Result<String, String> {
    let custom_blocked = state
        .settings
        .lock()
        .map(|s| s.custom_blocked_terms.clone())
        .unwrap_or_default();
    let db = state
        .read_db
        .lock()
        .map_err(|_| "db lock poisoned".to_string())?;
    let pack = db
        .export_team_alias_pack(&pack_name, &custom_blocked)
        .map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&pack).map_err(|e| e.to_string())
}

#[tauri::command]
fn import_team_alias_pack_json(
    state: State<'_, DesktopState>,
    json_text: String,
) -> Result<filo_core::db::TeamAliasImportReport, String> {
    let pack: filo_core::db::TeamAliasPack = serde_json::from_str(&json_text)
        .map_err(|e| format!("Invalid .filo-aliases.json pack: {e}"))?;
    let custom_blocked = state
        .settings
        .lock()
        .map(|s| s.custom_blocked_terms.clone())
        .unwrap_or_default();
    let db = Database::open(&state.db_path).map_err(|e| e.to_string())?;
    db.import_team_alias_pack(&pack, &custom_blocked)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_impact_summary(state: State<'_, DesktopState>) -> filo_core::entitlements::ImpactSummary {
    let now = filo_core::entitlements::now_unix_secs();
    if let Ok(mut stats) = state.reflex_stats.lock() {
        let rotated = filo_core::entitlements::sync_week_window(&mut stats, now);
        if rotated {
            save_reflex_stats(&stats);
        }
        return filo_core::entitlements::compute_impact_summary(&stats, now);
    }
    filo_core::entitlements::compute_impact_summary(&LocalReflexStats::default(), now)
}

#[tauri::command]
async fn save_text_file(
    app: AppHandle,
    default_filename: String,
    content: String,
) -> Result<bool, String> {
    let app_clone = app.clone();
    let name_clone = default_filename.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_clone
            .dialog()
            .file()
            .set_file_name(&name_clone)
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Some(target) = picked {
        let dest = target.into_path().map_err(|e| e.to_string())?;
        std::fs::write(&dest, content.as_bytes()).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalBenchmarkMetric {
    pub area: String,
    pub measured: String,
    pub target: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalBenchmarkReport {
    pub schema_version: String,
    pub platform: String,
    pub os: String,
    pub cpu: String,
    pub ram_gb: u64,
    pub timestamp_utc: String,
    pub metrics: Vec<LocalBenchmarkMetric>,
}

fn percentile_sorted_ms(samples_ns: &[u128], pct: f64) -> f64 {
    if samples_ns.is_empty() {
        return 0.0;
    }
    let mut sorted = samples_ns.to_vec();
    sorted.sort_unstable();
    let idx = (((sorted.len() - 1) as f64) * pct).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64 / 1_000_000.0
}

#[tauri::command]
async fn run_local_benchmark_suite() -> Result<LocalBenchmarkReport, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let bench_dir = std::env::temp_dir().join(format!(
            "filo-local-bench-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        ));
        std::fs::create_dir_all(&bench_dir).map_err(|e| e.to_string())?;
        let db_path = bench_dir.join("bench.db");
        let mut db = Database::open(&db_path).map_err(|e| e.to_string())?;

        // Populate 200 synthetic docs + 4,000 spreadsheet cells cleanly inside temp DB.
        for i in 0..200usize {
            let name = match i {
                0 => "Q4_Vendor_Ledger.xlsx".to_string(),
                1 => "acme_design_review_v2.md".to_string(),
                _ => format!("project_note_{i:03}.md"),
            };
            let ext = if i == 0 { "xlsx" } else { "md" };
            let uri = bench_dir.join(&name).to_string_lossy().to_string();
            let tabular_cells = if i == 0 {
                (1..=4_000usize)
                    .map(|r| TabularCell {
                        sheet_name: "Ledger".to_string(),
                        row_index: r,
                        col_header: "Reference".to_string(),
                        cell_value: format!("INV-{} | Vendor Alpha | ${}.00", 10_000 + r, r * 12),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let parsed = ParsedDocument {
                chunks: vec![format!("Document summary and notes for {name}")],
                tabular_cells,
                warnings: Vec::new(),
            };
            db.upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri,
                    filename: name.clone(),
                    extension: ext.to_string(),
                    size_bytes: 2048,
                    modified_at: 1_797_700_000 + i as i64,
                    content_hash: None,
                    local_cache_path: None,
                },
                &parsed,
            )
            .map_err(|e| e.to_string())?;
        }

        let opts = SearchOptions::default();
        let mut fts_ns = Vec::with_capacity(30);
        for k in 0..30usize {
            let q = if k % 2 == 0 {
                "INV-11250"
            } else {
                "design review"
            };
            let t0 = Instant::now();
            let _ = search_fts_with_options(db.conn(), q, 6, &opts);
            fts_ns.push(t0.elapsed().as_nanos());
        }

        let mut fuzzy_ns = Vec::with_capacity(20);
        for _ in 0..20usize {
            let t0 = Instant::now();
            let _ = search_fts_with_options(db.conn(), "proejct note", 6, &opts);
            fuzzy_ns.push(t0.elapsed().as_nanos());
        }

        let mut meta_ns = Vec::with_capacity(20);
        for _ in 0..20usize {
            let t0 = Instant::now();
            let _ = search_fts_with_options(db.conn(), "spreadsheet from today", 6, &opts);
            meta_ns.push(t0.elapsed().as_nanos());
        }

        drop(db);
        let _ = std::fs::remove_dir_all(&bench_dir);

        let fts_p50 = percentile_sorted_ms(&fts_ns, 0.50);
        let fts_p95 = percentile_sorted_ms(&fts_ns, 0.95);
        let fuzzy_p50 = percentile_sorted_ms(&fuzzy_ns, 0.50);
        let fuzzy_p95 = percentile_sorted_ms(&fuzzy_ns, 0.95);
        let meta_p50 = percentile_sorted_ms(&meta_ns, 0.50);
        let meta_p95 = percentile_sorted_ms(&meta_ns, 0.95);

        let cores = std::thread::available_parallelism()
            .map(std::num::NonZeroUsize::get)
            .unwrap_or(4);
        let platform = match std::env::consts::OS {
            "macos" => "macos",
            "windows" => "windows",
            _ => "linux",
        }
        .to_string();
        let os_label = match std::env::consts::OS {
            "macos" => format!("macOS ({})", std::env::consts::ARCH),
            "windows" => format!("Windows ({})", std::env::consts::ARCH),
            other => format!("{other} ({})", std::env::consts::ARCH),
        };

        Ok(LocalBenchmarkReport {
            schema_version: "1.0".to_string(),
            platform,
            os: os_label,
            cpu: format!("{cores}-core {}", std::env::consts::ARCH),
            ram_gb: 0,
            timestamp_utc: telemetry::current_ts_utc(),
            metrics: vec![
                LocalBenchmarkMetric {
                    area: "Keyword & spreadsheet search (4k sample)".to_string(),
                    measured: format!("{fts_p50:.2} ms p50 · {fts_p95:.2} ms p95"),
                    target: "Under 5 ms".to_string(),
                    status: if fts_p95 < 5.0 {
                        "Beats Goal"
                    } else {
                        "Measured"
                    }
                    .to_string(),
                },
                LocalBenchmarkMetric {
                    area: "Typo forgiveness (local SQLite)".to_string(),
                    measured: format!("{fuzzy_p50:.2} ms p50 · {fuzzy_p95:.2} ms p95"),
                    target: "Under 8 ms".to_string(),
                    status: if fuzzy_p95 < 8.0 {
                        "Beats Goal"
                    } else {
                        "Measured"
                    }
                    .to_string(),
                },
                LocalBenchmarkMetric {
                    area: "Natural date & type queries".to_string(),
                    measured: format!("{meta_p50:.2} ms p50 · {meta_p95:.2} ms p95"),
                    target: "Under 5 ms".to_string(),
                    status: if meta_p95 < 5.0 {
                        "Beats Goal"
                    } else {
                        "Measured"
                    }
                    .to_string(),
                },
            ],
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn dismiss_overlay(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), String> {
    if let Some(st) = app.try_state::<DesktopState>() {
        if !st.overlay_had_drop.swap(false, Ordering::Relaxed) {
            let has_query = st
                .active_query
                .lock()
                .ok()
                .is_some_and(|q| !q.trim().is_empty());
            let search_us = st.last_search_us.load(Ordering::Relaxed);
            if has_query || search_us > 0 {
                let (telemetry_on, mic_pref, noise_mode) = st
                    .settings
                    .lock()
                    .map(|s| {
                        (
                            s.telemetry_opt_in,
                            s.preferred_mic.clone(),
                            s.noise_cancellation_mode.clone(),
                        )
                    })
                    .unwrap_or((false, "auto".to_string(), "auto".to_string()));
                if telemetry_on {
                    let count = st.last_results_count.load(Ordering::Relaxed) as usize;
                    let elapsed_ms = st
                        .wake_started
                        .lock()
                        .ok()
                        .and_then(|mut g| g.take())
                        .map_or(0, |t| t.elapsed().as_millis() as u64);
                    let wake_us = st.last_wake_us.load(Ordering::Relaxed);
                    let from_voice = st.active_query_is_voice.load(Ordering::Relaxed);
                    telemetry::enqueue_event(
                        true,
                        telemetry::SafeTelemetryEvent {
                            ts_hour: telemetry::current_ts_hour_utc(),
                            kind: "search_session".to_string(),
                            trigger: if from_voice {
                                "tab_voice".to_string()
                            } else {
                                "hotkey_search".to_string()
                            },
                            mic_kind: telemetry::classify_mic_kind(&mic_pref).to_string(),
                            noise_mode,
                            wake_bucket: telemetry::bucket_wake_us(wake_us).to_string(),
                            search_bucket: telemetry::bucket_search_us(search_us).to_string(),
                            voice_bucket: "na".to_string(),
                            duration_bucket: telemetry::bucket_duration_ms(elapsed_ms).to_string(),
                            result_bucket: telemetry::bucket_results(count).to_string(),
                            selected_rank: 0,
                            exit_action: if count == 0 {
                                "no_results".to_string()
                            } else {
                                "esc_abandon".to_string()
                            },
                            staged_count: 0,
                            had_ocr_hit: false,
                            had_cell_hit: false,
                            voice_outcome: "na".to_string(),
                            mcp_connected_count: 0,
                            mcp_calls_count: 0,
                        },
                    );
                }
            }
        }
    }
    macos_native::hide_overlay(&app, &window);
    Ok(())
}

fn apply_mcp_listener(app: &AppHandle, enabled: bool, port: u16) -> Result<(), String> {
    let Some(state) = app.try_state::<DesktopState>() else {
        return Ok(());
    };
    let (policy, bridge_token) = state
        .settings
        .lock()
        .map(|s| {
            (
                McpPolicy {
                    allowed_folders: s.mcp_allowed_folders.clone(),
                    audit_log_path: Some(AppSettings::app_support_dir().join("mcp_audit.jsonl")),
                    sensitive_guardrail: s.sensitive_guardrail_enabled,
                    custom_blocked_terms: s.custom_blocked_terms.clone(),
                },
                s.mcp_bridge_token.clone(),
            )
        })
        .unwrap_or_default();
    let mut guard = state
        .mcp_listener
        .lock()
        .map_err(|_| "mcp listener mutex poisoned".to_string())?;
    if enabled {
        if guard.is_none() {
            let handle = McpHttpHandle::start_with_policy(
                state.db_path.clone(),
                state.models_dir.clone(),
                port,
                policy,
                bridge_token,
            )
            .map_err(|e| e.to_string())?;
            *guard = Some(handle);
        }
    } else {
        *guard = None;
    }

    if let Ok(menu_guard) = state.mcp_menu_item.lock() {
        if let Some(ref item) = *menu_guard {
            let _ = item.set_checked(enabled);
        }
    }
    Ok(())
}

fn apply_hotkey_change(app: &AppHandle, new_hotkey: &str) {
    let Some(state) = app.try_state::<DesktopState>() else {
        return;
    };

    let (old_accel, new_sc) = {
        let mut settings = state.settings.lock().expect("settings lock");
        let prev = to_accelerator(&settings.hotkey);
        let Ok((_, parsed)) = parse_hotkey_shortcut(new_hotkey) else {
            return;
        };
        settings.hotkey = new_hotkey.to_string();
        let _ = settings.save();
        (prev, parsed)
    };

    let gs = app.global_shortcut();
    let _ = gs.unregister(old_accel.as_str());
    let _ = gs.register(to_accelerator(new_hotkey).as_str());
    if let Ok(mut sc_guard) = state.search_shortcut.lock() {
        *sc_guard = new_sc;
    }

    if let Ok(items) = state.shortcut_items.lock() {
        for (label, item) in items.iter() {
            let _ = item.set_checked(label == new_hotkey);
        }
    };
}

fn setup_tray(app: &AppHandle, settings: &AppSettings) -> tauri::Result<()> {
    let stats_text = app
        .try_state::<DesktopState>()
        .and_then(|st| st.reflex_stats.lock().ok().map(|s| tray_stats_label(&s)))
        .unwrap_or_else(|| "Grabs this week: 0  ·  100% Local".to_string());
    let stats_item = MenuItem::with_id(app, "stats_summary", stats_text, false, None::<&str>)?;
    let stats_sep = PredefinedMenuItem::separator(app)?;
    let show_item = MenuItem::with_id(app, "show_overlay", "Show Fi/o", true, None::<&str>)?;
    let prefs_item = MenuItem::with_id(app, "open_prefs", "Command Center...", true, None::<&str>)?;
    let setup_item = MenuItem::with_id(app, "open_setup", "Setup Wizard...", true, None::<&str>)?;
    let reindex_item = MenuItem::with_id(app, "reindex", "Re-index Folders", true, None::<&str>)?;
    let feedback_item = MenuItem::with_id(
        app,
        "open_feedback",
        "Report Bug / Feedback...",
        true,
        None::<&str>,
    )?;

    #[cfg(target_os = "macos")]
    let shortcuts = [
        "Option+Space",
        "Option+Shift+Space",
        "Command+Shift+Space",
        "Control+Space",
    ];
    #[cfg(not(target_os = "macos"))]
    let shortcuts = [
        "Alt+Space",
        "Alt+Shift+Space",
        "Control+Shift+Space",
        "Control+Space",
    ];
    let mut shortcut_menu_items = Vec::new();
    for s in shortcuts {
        let item = CheckMenuItem::with_id(
            app,
            format!("hotkey:{s}"),
            s,
            true,
            settings.hotkey == s,
            None::<&str>,
        )?;
        shortcut_menu_items.push((s.to_string(), item));
    }
    let shortcut_refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = shortcut_menu_items
        .iter()
        .map(|(_, item)| item as &dyn tauri::menu::IsMenuItem<tauri::Wry>)
        .collect();
    let shortcut_submenu = Submenu::with_items(app, "Global Hotkey", true, &shortcut_refs)?;

    let hands_free_toggle = CheckMenuItem::with_id(
        app,
        "toggle_hands_free",
        "Hands-Free Mode (Hey Fi/o)",
        true,
        settings.hands_free_enabled,
        None::<&str>,
    )?;
    let mcp_toggle = CheckMenuItem::with_id(
        app,
        "toggle_mcp",
        "Enable Local MCP Listener (127.0.0.1)",
        true,
        settings.mcp_localhost_enabled,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Fi/o", true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &stats_item,
            &stats_sep,
            &show_item,
            &prefs_item,
            &setup_item,
            &reindex_item,
            &sep1,
            &shortcut_submenu,
            &hands_free_toggle,
            &mcp_toggle,
            &feedback_item,
            &sep2,
            &quit_item,
        ],
    )?;

    if let Some(state) = app.try_state::<DesktopState>() {
        if let Ok(mut guard) = state.tray_stats_item.lock() {
            *guard = Some(stats_item);
        }
        if let Ok(mut guard) = state.shortcut_items.lock() {
            *guard = shortcut_menu_items;
        }
        if let Ok(mut guard) = state.hands_free_menu_item.lock() {
            *guard = Some(hands_free_toggle);
        }
        if let Ok(mut guard) = state.mcp_menu_item.lock() {
            *guard = Some(mcp_toggle);
        }
    }

    #[cfg(target_os = "macos")]
    let builder = {
        let tray_icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
        TrayIconBuilder::new()
            .icon_templated(tray_icon)
            .menu(&menu)
            .tooltip("Fi/o — Local File Search")
    };

    #[cfg(not(target_os = "macos"))]
    let builder = {
        let tray_icon = Image::from_bytes(include_bytes!("../icons/tray-windows.png"))?;
        TrayIconBuilder::new()
            .icon(tray_icon)
            .menu(&menu)
            .show_menu_on_left_click(false)
            .tooltip("Fi/o — Local File Search")
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let app = tray.app_handle();
                    let onboarding_pending = app
                        .try_state::<DesktopState>()
                        .and_then(|st| st.settings.lock().ok().map(|s| s.needs_onboarding()))
                        .unwrap_or(false);
                    if onboarding_pending {
                        open_window_by_label(app, "onboarding");
                    } else {
                        toggle_overlay(app);
                    }
                }
            })
    };

    builder
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            if id == "show_overlay" {
                toggle_overlay(app);
            } else if id == "open_prefs" {
                open_window_by_label(app, "preferences");
            } else if id == "open_feedback" {
                open_window_by_label(app, "preferences");
                let _ = app.emit("preferences:switch-tab", "feedback");
            } else if id == "open_setup" {
                open_window_by_label(app, "onboarding");
            } else if id == "reindex" {
                if let Some(state) = app.try_state::<DesktopState>() {
                    state.indexer.trigger_rescan();
                }
            } else if let Some(hotkey) = id.strip_prefix("hotkey:") {
                apply_hotkey_change(app, hotkey);
            } else if id == "toggle_hands_free" {
                if let Some(state) = app.try_state::<DesktopState>() {
                    let next_hf = {
                        let mut settings = state.settings.lock().expect("settings lock");
                        settings.hands_free_enabled = !settings.hands_free_enabled;
                        let _ = settings.save();
                        settings.hands_free_enabled
                    };
                    if let Ok(item_guard) = state.hands_free_menu_item.lock() {
                        if let Some(ref item) = *item_guard {
                            let _ = item.set_checked(next_hf);
                        }
                    }
                    let sync_app = app.clone();
                    std::thread::spawn(move || sync_hands_free_state(&sync_app));
                }
            } else if id == "toggle_mcp" {
                if let Some(state) = app.try_state::<DesktopState>() {
                    let (next_enabled, port) = {
                        let mut settings = state.settings.lock().expect("settings lock");
                        settings.mcp_localhost_enabled = !settings.mcp_localhost_enabled;
                        let _ = settings.save();
                        (settings.mcp_localhost_enabled, settings.mcp_localhost_port)
                    };
                    let _ = apply_mcp_listener(app, next_enabled, port);
                }
            } else if id == "quit" {
                app.exit(0);
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg(target_os = "windows")]
mod win_single_instance {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tauri::{AppHandle, Manager};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        INFINITE,
    };

    static MUTEX_HANDLE: AtomicUsize = AtomicUsize::new(0);

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Acquire the named Windows instance mutex. If Fi/o is already running in the tray,
    /// signal its wake event so the existing instance opens cleanly, and return `true` to exit.
    pub fn try_acquire_or_wake_existing() -> bool {
        let mutex_name = to_wide("Local\\ComFiloAppSingleInstance");
        let wake_name = to_wide("Local\\ComFiloAppWakeEvent");
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr());
            if handle.is_null() {
                return false;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                let ev = OpenEventW(EVENT_MODIFY_STATE, 0, wake_name.as_ptr());
                if !ev.is_null() {
                    let _ = SetEvent(ev);
                    let _ = CloseHandle(ev);
                }
                return true;
            }
            MUTEX_HANDLE.store(handle as usize, Ordering::Relaxed);
            false
        }
    }

    pub fn spawn_wake_listener(app: AppHandle) {
        let wake_name = to_wide("Local\\ComFiloAppWakeEvent");
        let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, wake_name.as_ptr()) };
        if ev.is_null() {
            return;
        }
        let ev_raw = ev as usize;
        let _ = std::thread::Builder::new()
            .name("filo-win-single-instance".to_string())
            .spawn(move || loop {
                let wait = unsafe { WaitForSingleObject(ev_raw as HANDLE, INFINITE) };
                if wait != 0 {
                    break;
                }
                let wake_app = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let onboarding_pending = wake_app
                        .try_state::<crate::DesktopState>()
                        .and_then(|st| st.settings.lock().ok().map(|s| s.needs_onboarding()))
                        .unwrap_or(false);
                    if onboarding_pending {
                        crate::open_window_by_label(&wake_app, "onboarding");
                    } else {
                        crate::wake_overlay(&wake_app, "search", false);
                    }
                });
            });
    }
}

#[cfg(target_os = "linux")]
mod linux_single_instance {
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use tauri::{AppHandle, Manager};

    fn socket_path() -> PathBuf {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("com.filo.app.sock")
    }

    pub fn try_acquire_or_wake_existing() -> Option<UnixListener> {
        let sock = socket_path();
        if let Ok(mut conn) = UnixStream::connect(&sock) {
            let _ = conn.write_all(b"wake");
            return None;
        }
        let _ = std::fs::remove_file(&sock);
        UnixListener::bind(&sock).ok()
    }

    pub fn spawn_wake_listener(listener: Option<UnixListener>, app: AppHandle) {
        let Some(listener) = listener else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("filo-linux-single-instance".to_string())
            .spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let mut buf = [0u8; 8];
                    let _ = stream.read(&mut buf);
                    let wake_app = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let onboarding_pending = wake_app
                            .try_state::<crate::DesktopState>()
                            .and_then(|st| st.settings.lock().ok().map(|s| s.needs_onboarding()))
                            .unwrap_or(false);
                        if onboarding_pending {
                            crate::open_window_by_label(&wake_app, "onboarding");
                        } else {
                            crate::wake_overlay(&wake_app, "search", false);
                        }
                    });
                }
            });
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    if win_single_instance::try_acquire_or_wake_existing() {
        return;
    }
    #[cfg(target_os = "linux")]
    let linux_instance_listener = match linux_single_instance::try_acquire_or_wake_existing() {
        Some(l) => Some(l),
        None => return,
    };

    let initial_settings = AppSettings::load();
    let (initial_search_accel, initial_search_sc) = parse_hotkey_shortcut(&initial_settings.hotkey)
        .unwrap_or_else(|_| {
            parse_hotkey_shortcut(&default_search_hotkey()).expect("default search shortcut")
        });
    let (initial_voice_accel, initial_voice_sc) =
        parse_hotkey_shortcut(&initial_settings.voice_hotkey).unwrap_or_else(|_| {
            parse_hotkey_shortcut(&default_voice_hotkey()).expect("default voice shortcut")
        });
    let drag_icon_path = ensure_drag_icon_path();
    let app_dir = AppSettings::app_support_dir();
    let db_path = app_dir.join(DB_FILENAME);
    let models_dir = app_dir.join("models");

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_drag::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let Some(state) = app.try_state::<DesktopState>() else {
                        return;
                    };
                    let is_search = state
                        .search_shortcut
                        .lock()
                        .map(|s| *s == *shortcut)
                        .unwrap_or(false);
                    let is_voice = state
                        .voice_shortcut
                        .lock()
                        .map(|s| *s == *shortcut)
                        .unwrap_or(false);

                    if is_search && event.state == ShortcutState::Pressed {
                        toggle_overlay(app);
                    } else if is_voice {
                        match event.state {
                            ShortcutState::Pressed => {
                                let already_listening = is_voice_active(app);
                                if already_listening {
                                    if let Ok(mut ts) = state.voice_hotkey_down_at.lock() {
                                        *ts = None;
                                    }
                                    finish_active_voice(app);
                                } else {
                                    if let Ok(mut ts) = state.voice_hotkey_down_at.lock() {
                                        *ts = Some(Instant::now());
                                    }
                                    wake_overlay(app, "voice", false);
                                }
                            }
                            ShortcutState::Released => {
                                let held_ms = state
                                    .voice_hotkey_down_at
                                    .lock()
                                    .ok()
                                    .and_then(|mut g| g.take())
                                    .map_or(0, |t| t.elapsed().as_millis());
                                // True Push-to-Talk when holding the global voice hotkey >= 250ms.
                                if held_ms >= 250 {
                                    finish_active_voice(app);
                                }
                            }
                        }
                    }
                })
                .build(),
        );

    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let is_dragging = Arc::new(AtomicBool::new(false));
            if let Some(overlay_win) = app.get_webview_window("overlay") {
                macos_native::configure_overlay_window(
                    app.handle(),
                    &overlay_win,
                    Arc::clone(&is_dragging),
                );
            }

            let show_onboarding = initial_settings.needs_onboarding();
            let full_mode = initial_settings.folder_access_mode == "full_system";
            let has_fda = full_mode && macos_native::has_full_disk_access();
            let start_scan_now = !show_onboarding
                && (has_fda
                    || (initial_settings.folders_authorized
                        && (!initial_settings.watched_folders.is_empty() || full_mode)));
            let initial_roots = if start_scan_now {
                resolve_watch_roots_scoped(has_fda, full_mode, &initial_settings.watched_folders)
            } else {
                Vec::new()
            };

            let read_db =
                Database::open(&db_path).map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let _ = read_db.configure_read_only();
            let (embedder, asr) = match std::env::current_exe() {
                Ok(exe) => (
                    Arc::new(EmbeddingEngine::with_worker(&models_dir, &exe)),
                    Arc::new(MoonshineAsrEngine::with_worker(&models_dir, &exe)),
                ),
                Err(_) => (
                    Arc::new(EmbeddingEngine::new(&models_dir)),
                    Arc::new(MoonshineAsrEngine::new(&models_dir)),
                ),
            };
            let pdfium_dir = resolve_pdfium_dir(app.handle());
            let status_app = app.handle().clone();
            let landed_app = app.handle().clone();
            let recent_landed_guard: Arc<Mutex<std::collections::HashMap<String, Instant>>> =
                Arc::new(Mutex::new(std::collections::HashMap::new()));
            let landed_cb: filo_core::indexer::LandedCallback = Arc::new(move |events| {
                let Some(ev) = events.into_iter().rev().find(|ev| {
                    if ev.filename.starts_with('.') {
                        return false;
                    }
                    let lower_name = ev.filename.to_ascii_lowercase();
                    if lower_name.ends_with(".tmp")
                        || lower_name.ends_with(".crdownload")
                        || lower_name.ends_with(".download")
                        || lower_name.ends_with(".part")
                    {
                        return false;
                    }
                    is_desktop_or_downloads_uri(&ev.uri)
                }) else {
                    return;
                };
                if let Ok(mut seen) = recent_landed_guard.lock() {
                    if let Some(prev) = seen.get(&ev.uri) {
                        if prev.elapsed() < Duration::from_secs(4) {
                            return;
                        }
                    }
                    if seen.len() > 200 {
                        seen.clear();
                    }
                    seen.insert(ev.uri.clone(), Instant::now());
                }
                let Some(st) = landed_app.try_state::<DesktopState>() else {
                    return;
                };
                let (pill_on, onboarding_pending, guardrail_on, blocked_terms) = st
                    .settings
                    .lock()
                    .map(|s| {
                        (
                            s.ambient_pill_enabled,
                            s.needs_onboarding(),
                            s.sensitive_guardrail_enabled,
                            s.custom_blocked_terms.clone(),
                        )
                    })
                    .unwrap_or((false, true, true, Vec::new()));
                if !pill_on || onboarding_pending {
                    return;
                }
                if landed_app
                    .get_webview_window("overlay")
                    .is_some_and(|ov| macos_native::is_overlay_visible(&landed_app, &ov))
                {
                    return;
                }
                if guardrail_on && is_sensitive_path(&ev.uri, &ev.filename, &blocked_terms) {
                    return;
                }
                let resolved_id = st
                    .read_db
                    .lock()
                    .ok()
                    .and_then(|db| db.get_file_by_uri(&ev.uri).ok().flatten().map(|r| r.id));
                let Some(file_id) = resolved_id else {
                    return;
                };
                let pill_pdfium = resolve_pdfium_dir(&landed_app);
                let thumbnail_data_url =
                    filo_core::transforms::generate_micro_thumbnail_with_pdfium(
                        Path::new(&ev.uri),
                        pill_pdfium.as_deref(),
                    );
                let payload = PillLandedPayload {
                    file_id,
                    filename: ev.filename,
                    uri: ev.uri,
                    extension: ev.extension,
                    thumbnail_data_url,
                };
                let _ = landed_app.emit("pill:landed", payload);
                let show_app = landed_app.clone();
                let _ = landed_app.run_on_main_thread(move || {
                    if let Some(pill_win) = show_app.get_webview_window("pill") {
                        macos_native::show_ambient_pill(&pill_win);
                    }
                });
            });
            {
                let clip_app = app.handle().clone();
                let clip_db_path = db_path.clone();
                let clip_pdfium = pdfium_dir.clone();
                let _ = std::thread::Builder::new()
                    .name("filo-clipboard-pill".to_string())
                    .spawn(move || {
                        let mut last_change: isize = -1;
                        let mut idle_ticks: u32 = 0;
                        let clip_dir = filo_core::default_cache_dir().join("clipboard");
                        let prune_clipboard_dir = |dir: &std::path::Path| {
                            if let Ok(entries) = std::fs::read_dir(dir) {
                                let now = std::time::SystemTime::now();
                                for entry in entries.flatten() {
                                    let p = entry.path();
                                    if let Ok(meta) = entry.metadata() {
                                        if let Ok(mod_t) = meta.modified() {
                                            if now.duration_since(mod_t).unwrap_or_default()
                                                > Duration::from_secs(24 * 3600)
                                            {
                                                let _ = std::fs::remove_file(p);
                                            }
                                        }
                                    }
                                }
                            }
                        };
                        prune_clipboard_dir(&clip_dir);
                        let _ = macos_native::read_clipboard_image_if_changed(&mut last_change);
                        let mut loop_tick: u32 = 0;
                        loop {
                            let sleep_ms = if idle_ticks > 40 { 1800 } else { 750 };
                            std::thread::sleep(Duration::from_millis(sleep_ms));
                            loop_tick = loop_tick.wrapping_add(1);
                            if loop_tick.is_multiple_of(120) {
                                prune_clipboard_dir(&clip_dir);
                            }
                            let Some(st) = clip_app.try_state::<DesktopState>() else {
                                idle_ticks = idle_ticks.saturating_add(1);
                                continue;
                            };
                            let (pill_on, clip_ocr_on, onboarding_pending, ocr_on, blocked_apps) =
                                st.settings
                                    .lock()
                                    .map(|s| {
                                        (
                                            s.ambient_pill_enabled,
                                            s.clipboard_ocr_capture,
                                            s.needs_onboarding(),
                                            s.ocr_enabled,
                                            s.screen_context_blocked_apps.clone(),
                                        )
                                    })
                                    .unwrap_or((false, false, true, true, Vec::new()));
                            if !pill_on || !clip_ocr_on || onboarding_pending {
                                idle_ticks = 60;
                                continue;
                            }
                            let Some(png_bytes) =
                                macos_native::read_clipboard_image_if_changed(&mut last_change)
                            else {
                                idle_ticks = idle_ticks.saturating_add(1);
                                continue;
                            };
                            idle_ticks = 0;
                            if clip_app
                                .get_webview_window("overlay")
                                .is_some_and(|ov| macos_native::is_overlay_visible(&clip_app, &ov))
                            {
                                continue;
                            }
                            // Never capture clipboard images while password managers or private windows are active.
                            if let Some(target) = handoff::capture_frontmost_target() {
                                if filo_core::guardrails::is_sensitive_screen_context(
                                    target.app_name.as_deref(),
                                    target.bundle_id.as_deref(),
                                    target.dialog_title.as_deref(),
                                    &blocked_apps,
                                ) {
                                    continue;
                                }
                            }
                            let _ = std::fs::create_dir_all(&clip_dir);
                            let now_secs = filo_core::entitlements::now_unix_secs();
                            let filename = format!("screenshot-{now_secs}.png");
                            let out_path = clip_dir.join(&filename);
                            if std::fs::write(&out_path, &png_bytes).is_err() {
                                continue;
                            }
                            let uri = out_path.to_string_lossy().to_string();
                            let meta = FileMetadata {
                                source_type: SourceType::Local,
                                external_id: None,
                                uri: uri.clone(),
                                filename: filename.clone(),
                                extension: "png".to_string(),
                                size_bytes: png_bytes.len() as u64,
                                modified_at: now_secs,
                                content_hash: None,
                                local_cache_path: None,
                            };
                            let parsed = if ocr_on {
                                filo_core::parsers::parse_file(
                                    &out_path,
                                    meta.size_bytes,
                                    clip_pdfium.as_deref(),
                                )
                                .unwrap_or_default()
                            } else {
                                ParsedDocument::default()
                            };
                            let Ok(mut db) = Database::open(&clip_db_path) else {
                                continue;
                            };
                            let Ok(file_id) = db.upsert_indexed_file(&meta, &parsed) else {
                                continue;
                            };
                            let thumbnail_data_url =
                                filo_core::transforms::generate_micro_thumbnail_data_url(&out_path);
                            let payload = PillLandedPayload {
                                file_id,
                                filename,
                                uri,
                                extension: "png".to_string(),
                                thumbnail_data_url,
                            };
                            let _ = clip_app.emit("pill:landed", payload);
                            let show_clip_app = clip_app.clone();
                            let _ = clip_app.run_on_main_thread(move || {
                                if let Some(pill_win) = show_clip_app.get_webview_window("pill") {
                                    macos_native::show_ambient_pill(&pill_win);
                                }
                            });
                        }
                    });
            }
            let indexer = IndexerHandle::start_with_events(
                db_path.clone(),
                initial_roots,
                pdfium_dir,
                Some(Arc::clone(&embedder)),
                Some(Arc::new(move |st| {
                    let _ = status_app.emit("index:status", st);
                })),
                Some(landed_cb),
                IndexerOptions {
                    initial_scan: start_scan_now,
                    deep_parse: initial_settings.deep_doc_reading,
                    semantic_enabled: initial_settings.semantic_enabled,
                    ocr_enabled: initial_settings.ocr_enabled,
                },
            )
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

            let active_results_meta: ActiveResultsMetaMap =
                Arc::new(Mutex::new(std::collections::HashMap::new()));
            let search_seq = Arc::new(AtomicU64::new(0));
            let (search_tx, search_rx) = mpsc::channel::<SearchRequest>();
            {
                let refiner_app = app.handle().clone();
                let refiner_db_path = db_path.clone();
                let refiner_embedder = Arc::clone(&embedder);
                let refiner_seq = Arc::clone(&search_seq);
                let refiner_meta = Arc::clone(&active_results_meta);
                std::thread::Builder::new()
                    .name("filo-search-refiner".to_string())
                    .spawn(move || {
                        let Ok(db) = Database::open(&refiner_db_path) else {
                            return;
                        };
                        let _ = db.configure_read_only();
                        while let Ok(mut req) = search_rx.recv() {
                            // Brief debounce so fast typing coalesces while conceptual & voice queries refine briskly.
                            let deadline = Instant::now() + Duration::from_millis(45);
                            while let Some(rem) = deadline.checked_duration_since(Instant::now()) {
                                match search_rx.recv_timeout(rem) {
                                    Ok(newer) => req = newer,
                                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                                }
                            }
                            if refiner_seq.load(Ordering::Relaxed) != req.seq {
                                refiner_embedder.set_search_active(false);
                                continue;
                            }
                            let hybrid_res = search_hybrid_with_options(
                                db.conn(),
                                &req.query,
                                req.mode,
                                Some(&refiner_embedder),
                                req.limit,
                                &req.options,
                            );
                            refiner_embedder.set_search_active(false);
                            let Ok(hybrid) = hybrid_res else {
                                continue;
                            };
                            if refiner_seq.load(Ordering::Relaxed) != req.seq {
                                continue;
                            }
                            let hybrid_ids: Vec<String> =
                                hybrid.iter().map(|r| r.file_id.clone()).collect();
                            if let Ok(mut meta_map) = refiner_meta.lock() {
                                meta_map.clear();
                                for (idx, item) in hybrid.iter().enumerate() {
                                    let mkind = if item.snippet.contains("(OCR)") {
                                        "ocr".to_string()
                                    } else if matches!(item.match_type, MatchType::Semantic) {
                                        "semantic".to_string()
                                    } else if matches!(item.match_type, MatchType::Cell) {
                                        "cell".to_string()
                                    } else {
                                        "filename".to_string()
                                    };
                                    meta_map.insert(
                                        item.file_id.clone(),
                                        (idx, mkind, item.extension.to_ascii_lowercase()),
                                    );
                                }
                            }
                            if hybrid_ids != req.fts_ids {
                                let _ = refiner_app.emit(
                                    "search:refined",
                                    RefinedSearchPayload {
                                        query: req.raw_query,
                                        results: hybrid,
                                    },
                                );
                            }
                        }
                    })?;
            }

            let initial_mcp = if initial_settings.mcp_localhost_enabled {
                McpHttpHandle::start_with_policy(
                    db_path.clone(),
                    models_dir.clone(),
                    initial_settings.mcp_localhost_port,
                    McpPolicy {
                        allowed_folders: initial_settings.mcp_allowed_folders.clone(),
                        audit_log_path: Some(
                            AppSettings::app_support_dir().join("mcp_audit.jsonl"),
                        ),
                        sensitive_guardrail: initial_settings.sensitive_guardrail_enabled,
                        custom_blocked_terms: initial_settings.custom_blocked_terms.clone(),
                    },
                    initial_settings.mcp_bridge_token.clone(),
                )
                .ok()
            } else {
                None
            };

            let reaper_embedder = Arc::clone(&embedder);
            let reaper_asr = Arc::clone(&asr);
            std::thread::Builder::new()
                .name("filo-onnx-reaper".to_string())
                .spawn(move || loop {
                    std::thread::sleep(Duration::from_secs(30));
                    reaper_embedder.maybe_unload_idle();
                    reaper_asr.maybe_unload_idle();
                    maybe_unload_idle_matting();
                })?;

            app.manage(DesktopState {
                settings: Mutex::new(initial_settings.clone()),
                read_db: Mutex::new(read_db),
                embedder,
                asr,
                voice_session: Mutex::new(None),
                hands_free_listener: Mutex::new(None),
                pending_wake_preroll: Mutex::new(None),
                hands_free_menu_item: Mutex::new(None),
                hands_free_pause_reason: Mutex::new(None),
                calibration_capture: Mutex::new(None),
                mcp_listener: Mutex::new(initial_mcp),
                mcp_menu_item: Mutex::new(None),
                indexer,
                fda_scan_started: AtomicBool::new(start_scan_now && has_fda),
                is_dragging,
                search_seq,
                search_tx,
                search_shortcut: Mutex::new(initial_search_sc),
                voice_shortcut: Mutex::new(initial_voice_sc),
                hotkeys_suspended: AtomicBool::new(false),
                voice_hotkey_down_at: Mutex::new(None),
                voice_started_at: Mutex::new(None),
                voice_target_window: Mutex::new("overlay".to_string()),
                last_wake_us: AtomicU64::new(0),
                last_search_us: AtomicU64::new(0),
                last_results_count: AtomicU64::new(0),
                overlay_had_drop: AtomicBool::new(false),
                wake_started: Mutex::new(None),
                target_context: Mutex::new(None),
                screen_context: Mutex::new(None),
                reflex_stats: Mutex::new(load_reflex_stats(initial_settings.telemetry_opt_in)),
                active_query: Mutex::new(String::new()),
                active_query_is_voice: AtomicBool::new(false),
                onboarding_live_test: AtomicBool::new(false),
                active_results_meta,
                last_picked_file_ids: Mutex::new(Vec::new()),
                tray_stats_item: Mutex::new(None),
                drag_icon_path,
                db_path,
                models_dir,
                shortcut_items: Mutex::new(Vec::new()),
            });

            if let Some(pill_win) = app.get_webview_window("pill") {
                macos_native::configure_pill_window(&pill_win);
            }

            {
                let tap_app = app.handle().clone();
                let hold_app = app.handle().clone();
                let release_app = app.handle().clone();
                macos_native::start_single_key_monitor(
                    &initial_settings.single_key_trigger,
                    move || {
                        let (onboarding_pending, onboarding_live) = tap_app
                            .try_state::<DesktopState>()
                            .map(|st| {
                                let pending = st
                                    .settings
                                    .lock()
                                    .ok()
                                    .is_some_and(|s| s.needs_onboarding());
                                (pending, st.onboarding_live_test.load(Ordering::Relaxed))
                            })
                            .unwrap_or((false, false));
                        if onboarding_pending && !onboarding_live {
                            open_window_by_label(&tap_app, "onboarding");
                        } else {
                            wake_overlay(&tap_app, "search", true);
                        }
                    },
                    move || {
                        let (onboarding_pending, onboarding_live) = hold_app
                            .try_state::<DesktopState>()
                            .map(|st| {
                                let pending = st
                                    .settings
                                    .lock()
                                    .ok()
                                    .is_some_and(|s| s.needs_onboarding());
                                (pending, st.onboarding_live_test.load(Ordering::Relaxed))
                            })
                            .unwrap_or((false, false));
                        if !onboarding_pending || onboarding_live {
                            wake_overlay(&hold_app, "voice", false);
                        }
                    },
                    move || {
                        if is_voice_active(&release_app) {
                            finish_active_voice(&release_app);
                        }
                    },
                );
            }

            if let Err(err) = app
                .global_shortcut()
                .register(initial_search_accel.as_str())
            {
                eprintln!("Fi/o: failed to register search hotkey {initial_search_accel}: {err}");
            }
            if initial_voice_sc != initial_search_sc {
                if let Err(err) = app.global_shortcut().register(initial_voice_accel.as_str()) {
                    eprintln!("Fi/o: failed to register voice hotkey {initial_voice_accel}: {err}");
                }
            }

            let sync_app = app.handle().clone();
            std::thread::Builder::new()
                .name("filo-telemetry-sync".to_string())
                .spawn(move || {
                    std::thread::sleep(Duration::from_secs(30));
                    loop {
                        if let Some(st) = sync_app.try_state::<DesktopState>() {
                            let (on, id) = st
                                .settings
                                .lock()
                                .map(|mut s| {
                                    if s.telemetry_opt_in && s.ensure_or_rotate_telemetry_id() {
                                        let _ = s.save();
                                    }
                                    (s.telemetry_opt_in, s.telemetry_install_id.clone())
                                })
                                .unwrap_or((false, String::new()));
                            if on && !id.is_empty() {
                                let ver = sync_app.package_info().version.to_string();
                                let _ = telemetry::flush_queue_if_ready(on, &id, &ver);
                            }
                        }
                        std::thread::sleep(Duration::from_secs(6 * 3600));
                    }
                })?;

            setup_tray(app.handle(), &initial_settings)?;
            let hf_watch_app = app.handle().clone();
            std::thread::Builder::new()
                .name("filo-handsfree-watch".to_string())
                .spawn(move || loop {
                    let enabled = hf_watch_app
                        .try_state::<DesktopState>()
                        .and_then(|st| st.settings.lock().ok().map(|s| s.hands_free_enabled))
                        .unwrap_or(false);
                    if enabled {
                        sync_hands_free_state(&hf_watch_app);
                        std::thread::sleep(Duration::from_millis(1500));
                    } else {
                        if let Some(st) = hf_watch_app.try_state::<DesktopState>() {
                            detach_hands_free_listener(&st);
                        }
                        std::thread::sleep(Duration::from_secs(5));
                    }
                })?;
            #[cfg(target_os = "windows")]
            win_single_instance::spawn_wake_listener(app.handle().clone());
            #[cfg(target_os = "linux")]
            linux_single_instance::spawn_wake_listener(
                linux_instance_listener,
                app.handle().clone(),
            );

            if show_onboarding {
                open_window_by_label(app.handle(), "onboarding");
            }
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            ("overlay", WindowEvent::Focused(false)) => {
                if macos_native::overlay_recently_shown() {
                    return;
                }
                let is_dragging = window
                    .app_handle()
                    .try_state::<DesktopState>()
                    .is_some_and(|s| s.is_dragging.load(Ordering::Relaxed));
                if !is_dragging {
                    if let Some(wv) = window.app_handle().get_webview_window("overlay") {
                        macos_native::hide_overlay(window.app_handle(), &wv);
                    }
                }
            }
            ("onboarding" | "preferences", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                if let Some(st) = window.app_handle().try_state::<DesktopState>() {
                    if st.hotkeys_suspended.load(Ordering::Acquire) {
                        register_hotkeys_for_settings(window.app_handle(), &st);
                    }
                }
                let _ = window.hide();
                restore_accessory_if_idle(window.app_handle());
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            search_files,
            resize_overlay,
            get_drag_icon_path,
            set_dragging,
            start_voice_capture,
            stop_voice_capture,
            cancel_voice_capture,
            list_audio_input_devices,
            start_drag_out,
            finish_drag_out,
            copy_file_to_clipboard,
            copy_files_to_clipboard,
            copy_text_to_clipboard,
            copy_extracted_file_text,
            reveal_file_in_finder,
            handoff_files,
            get_index_status,
            trigger_reindex,
            get_models_status,
            check_permissions,
            request_full_disk_access,
            allow_and_scan_folders,
            add_standard_folder,
            relaunch_app,
            request_microphone_permission,
            request_speech_permission,
            request_accessibility_permission,
            suspend_hotkeys,
            resume_hotkeys,
            open_privacy_settings,
            download_offline_models,
            get_settings,
            update_settings,
            complete_onboarding,
            get_watched_folders,
            pick_watched_folder,
            remove_watched_folder,
            open_preferences_window,
            open_onboarding_window,
            get_app_version,
            check_for_updates,
            install_update,
            open_external_link,
            get_entitlements,
            get_local_reflex_stats,
            get_reflex_metrics,
            set_onboarding_live_test,
            get_diagnostic_packet,
            submit_feedback_direct,
            sync_telemetry_now,
            get_mcp_clients_status,
            install_mcp_client,
            get_mcp_config_snippet,
            test_mcp_server,
            get_mcp_bridge_info,
            get_mcp_audit_logs,
            set_mcp_allowed_folders,
            get_file_preview_info,
            transform_and_stage_file,
            execute_action_hint_on_file,
            batch_transform_and_stage,
            parse_search_command,
            parse_overlay_voice_command_ipc,
            strip_wake_prefix_ipc,
            clear_active_screen_context,
            block_screen_context_app,
            get_hands_free_status,
            capture_wake_calibration_sample,
            clear_wake_calibration,
            check_guardrail_hidden_count,
            set_file_alias,
            rename_file_alias,
            remove_file_alias,
            list_file_aliases,
            search_files_for_alias,
            pick_alias_file,
            get_just_landed_files,
            run_quick_hotkey_transform,
            copy_ide_at_path,
            dismiss_ambient_pill,
            list_learned_aliases,
            remove_learned_alias,
            promote_learned_alias,
            list_voice_corrections,
            remove_voice_correction,
            clear_voice_corrections,
            export_team_alias_pack_json,
            import_team_alias_pack_json,
            get_impact_summary,
            save_text_file,
            run_local_benchmark_suite,
            dismiss_overlay,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Fi/o desktop shell")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                let onboarding_pending = app
                    .try_state::<DesktopState>()
                    .and_then(|st| st.settings.lock().ok().map(|s| s.needs_onboarding()))
                    .unwrap_or(false);
                if onboarding_pending {
                    open_window_by_label(app, "onboarding");
                } else {
                    toggle_overlay(app);
                }
            }
            let _ = (app, event);
        });
}
