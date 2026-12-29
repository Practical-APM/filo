use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::Emitter;

static LAST_OVERLAY_SHOWN_MS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn overlay_recently_shown() -> bool {
    let ts = LAST_OVERLAY_SHOWN_MS.load(Ordering::Relaxed);
    ts != 0 && now_epoch_ms().saturating_sub(ts) < 220
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    pub full_disk_access: bool,
    pub folders_granted: bool,
    pub microphone_status: String,
    pub speech_status: String,
    pub accessibility_granted: bool,
}

#[cfg(target_os = "macos")]
#[allow(clippy::unused_unit)]
mod macos_panel {
    use super::*;
    use objc2_app_kit::NSColor;
    use tauri_nspanel::{
        objc2_app_kit::{NSWindowCollectionBehavior, NSWindowStyleMask},
        tauri_panel, ManagerExt, PanelLevel, WebviewWindowExt,
    };

    tauri_panel! {
        panel!(FiloOverlayPanel {
            config: {
                can_become_key_window: true,
                can_become_main_window: false,
                is_floating_panel: true
            }
        })

        panel_event!(FiloOverlayEventHandler {
            window_did_resign_key(notification: &NSNotification) -> ()
        })
    }

    pub fn init_overlay_panel(
        app: &tauri::AppHandle,
        window: &tauri::WebviewWindow,
        is_dragging: Arc<AtomicBool>,
    ) {
        let Ok(panel) = window.to_panel::<FiloOverlayPanel>() else {
            return;
        };

        let _ = panel.add_style_mask(NSWindowStyleMask::NonactivatingPanel);
        panel.set_floating_panel(true);
        panel.set_hides_on_deactivate(false);
        panel.set_becomes_key_only_if_needed(false);
        panel.set_opaque(false);
        let ns_panel = panel.as_panel();
        ns_panel.setBackgroundColor(Some(&NSColor::clearColor()));
        ns_panel.setHasShadow(true);
        ns_panel.invalidateShadow();
        panel.set_level(PanelLevel::Status.value());
        panel.set_collection_behavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );

        let handler = FiloOverlayEventHandler::new();
        let app_handle = app.clone();
        handler.window_did_resign_key(move |_notification| {
            if !is_dragging.load(Ordering::Relaxed) {
                if let Ok(p) = app_handle.get_webview_panel("overlay") {
                    p.hide();
                }
                let _ = app_handle.emit("overlay:hidden", ());
                crate::abort_active_voice(&app_handle);
            }
        });
        panel.set_event_handler(Some(handler.as_ref()));
    }

    pub fn show_panel(app: &tauri::AppHandle) -> bool {
        if let Ok(panel) = app.get_webview_panel("overlay") {
            panel.show_and_make_key();
            return true;
        }
        false
    }

    pub fn hide_panel(app: &tauri::AppHandle) -> bool {
        if let Ok(panel) = app.get_webview_panel("overlay") {
            panel.hide();
            return true;
        }
        false
    }

    pub fn is_panel_visible(app: &tauri::AppHandle) -> Option<bool> {
        app.get_webview_panel("overlay")
            .ok()
            .map(|p| p.is_visible())
    }
}

/// Convert the overlay window into a macOS non-activating `NSPanel` that floats
/// above fullscreen Chrome/Slack/VS Code Spaces without switching Desktops.
#[cfg(target_os = "macos")]
pub fn configure_overlay_window(
    app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    is_dragging: Arc<AtomicBool>,
) {
    macos_panel::init_overlay_panel(app, window, is_dragging);
}

#[cfg(target_os = "windows")]
pub fn configure_overlay_window(
    _app: &tauri::AppHandle,
    window: &tauri::WebviewWindow,
    _is_dragging: Arc<AtomicBool>,
) {
    use tauri::window::RawWindowHandle;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    if let Ok(wh) = window.window_handle() {
        if let RawWindowHandle::Win32(h) = wh.as_raw() {
            let hwnd = h.hwnd.get() as HWND;
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | (WS_EX_TOOLWINDOW as isize));
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn configure_overlay_window(
    _app: &tauri::AppHandle,
    _window: &tauri::WebviewWindow,
    _is_dragging: Arc<AtomicBool>,
) {
}

pub fn show_overlay(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    LAST_OVERLAY_SHOWN_MS.store(now_epoch_ms(), Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    {
        if macos_panel::show_panel(app) {
            return;
        }
    }
    let _ = app;
    let _ = window.set_always_on_top(true);
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn hide_overlay(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    crate::abort_active_voice(app);
    let _ = app.emit("overlay:hidden", ());
    #[cfg(target_os = "macos")]
    {
        if macos_panel::hide_panel(app) {
            return;
        }
    }
    let _ = window.hide();
}

pub fn is_overlay_visible(app: &tauri::AppHandle, window: &tauri::WebviewWindow) -> bool {
    #[cfg(target_os = "macos")]
    {
        if let Some(vis) = macos_panel::is_panel_visible(app) {
            return vis;
        }
    }
    let _ = app;
    window.is_visible().unwrap_or(false)
}

/// Probe non-intrusively whether macOS Full Disk Access has been granted (zero popups).
#[cfg(target_os = "macos")]
pub fn has_full_disk_access() -> bool {
    let mut candidates = Vec::new();
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join("Library/Application Support/com.apple.TCC/TCC.db"));
    }
    candidates.push(std::path::PathBuf::from(
        "/Library/Application Support/com.apple.TCC/TCC.db",
    ));
    candidates
        .into_iter()
        .any(|path| path.exists() && std::fs::File::open(path).is_ok())
}

#[cfg(not(target_os = "macos"))]
pub fn has_full_disk_access() -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn bring_app_to_foreground(app: &tauri::AppHandle) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    let _ = app.show();
    if let Some(mtm) = MainThreadMarker::new() {
        let ns_app = NSApplication::sharedApplication(mtm);
        ns_app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        #[allow(deprecated)]
        ns_app.activateIgnoringOtherApps(true);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn bring_app_to_foreground(_app: &tauri::AppHandle) {}

#[cfg(target_os = "macos")]
pub fn restore_accessory_mode(app: &tauri::AppHandle) {
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

#[cfg(not(target_os = "macos"))]
pub fn restore_accessory_mode(_app: &tauri::AppHandle) {}

/// Inspect macOS Full Disk Access, folder access, Microphone, and Speech TCC status.
#[cfg(target_os = "macos")]
pub fn check_permissions(probe_folders: bool) -> PermissionStatus {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    use objc2_speech::{SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus};

    let full_disk_access = has_full_disk_access();
    let folders_ok = if full_disk_access {
        true
    } else if probe_folders {
        let folder_roots = [
            dirs::desktop_dir(),
            dirs::document_dir(),
            dirs::download_dir(),
        ];
        let mut ok = false;
        for dir in folder_roots.into_iter().flatten() {
            if dir.exists() && std::fs::read_dir(&dir).is_ok() {
                ok = true;
                break;
            }
        }
        ok
    } else {
        false
    };

    let mic_status = unsafe {
        if let Some(media_type) = AVMediaTypeAudio {
            let status = AVCaptureDevice::authorizationStatusForMediaType(media_type);
            if status == AVAuthorizationStatus::Authorized {
                "granted"
            } else if status == AVAuthorizationStatus::Denied {
                "denied"
            } else if status == AVAuthorizationStatus::Restricted {
                "restricted"
            } else {
                "not_determined"
            }
        } else {
            "not_determined"
        }
    };

    let speech_status = unsafe {
        let st = SFSpeechRecognizer::authorizationStatus();
        if st == SFSpeechRecognizerAuthorizationStatus::Authorized {
            "granted"
        } else if st == SFSpeechRecognizerAuthorizationStatus::Denied {
            "denied"
        } else if st == SFSpeechRecognizerAuthorizationStatus::Restricted {
            "restricted"
        } else {
            "not_determined"
        }
    };

    PermissionStatus {
        full_disk_access,
        folders_granted: folders_ok,
        microphone_status: mic_status.to_string(),
        speech_status: speech_status.to_string(),
        accessibility_granted: crate::handoff::has_accessibility_permission(),
    }
}

#[cfg(target_os = "windows")]
pub fn check_permissions(probe_folders: bool) -> PermissionStatus {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    fn query_consent_denied(subkey_str: &str) -> bool {
        let subkey: Vec<u16> = subkey_str
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let value_name: Vec<u16> = "Value".encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
                let mut buf = [0u16; 64];
                let mut len = (buf.len() * 2) as u32;
                let ok = RegQueryValueExW(
                    hkey,
                    value_name.as_ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    buf.as_mut_ptr() as *mut u8,
                    &mut len,
                ) == 0;
                RegCloseKey(hkey);
                if ok {
                    let words = (len as usize / 2).saturating_sub(1);
                    let val = String::from_utf16_lossy(&buf[..words]).to_ascii_lowercase();
                    return val.contains("deny");
                }
            }
        }
        false
    }

    let mut mic_denied = query_consent_denied(
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone",
    );
    if !mic_denied {
        if let Ok(exe) = std::env::current_exe() {
            let clean = exe.to_string_lossy().replace('\\', "#");
            let non_packaged = format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged\\{clean}"
            );
            mic_denied = query_consent_denied(&non_packaged);
        }
    }
    let folders_ok = if probe_folders {
        [
            dirs::desktop_dir(),
            dirs::document_dir(),
            dirs::download_dir(),
        ]
        .into_iter()
        .flatten()
        .any(|dir| dir.exists() && std::fs::read_dir(&dir).is_ok())
    } else {
        false
    };

    PermissionStatus {
        full_disk_access: true,
        folders_granted: folders_ok,
        microphone_status: if mic_denied { "denied" } else { "granted" }.to_string(),
        speech_status: "local".to_string(),
        accessibility_granted: true,
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn check_permissions(probe_folders: bool) -> PermissionStatus {
    let folders_ok = if probe_folders {
        [
            dirs::desktop_dir(),
            dirs::document_dir(),
            dirs::download_dir(),
        ]
        .into_iter()
        .flatten()
        .any(|dir| dir.exists() && std::fs::read_dir(&dir).is_ok())
    } else {
        false
    };
    let mic_ok = !filo_core::voice::list_audio_input_devices().is_empty();
    PermissionStatus {
        full_disk_access: true,
        folders_granted: folders_ok,
        microphone_status: if mic_ok { "granted" } else { "not_determined" }.to_string(),
        speech_status: "local".to_string(),
        accessibility_granted: crate::handoff::has_accessibility_permission(),
    }
}

/// Request macOS microphone permission (awaits OS prompt or opens Privacy Settings if denied).
#[cfg(target_os = "macos")]
pub fn request_microphone_permission(probe_folders: bool) -> PermissionStatus {
    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

    unsafe {
        if let Some(media_type) = AVMediaTypeAudio {
            let current = AVCaptureDevice::authorizationStatusForMediaType(media_type);
            if current == AVAuthorizationStatus::Denied
                || current == AVAuthorizationStatus::Restricted
            {
                let _ = open_privacy_settings("microphone");
                return check_permissions(probe_folders);
            }
            if current == AVAuthorizationStatus::NotDetermined {
                let (tx, rx) = std::sync::mpsc::sync_channel::<bool>(1);
                let handler = RcBlock::new(move |granted: Bool| {
                    let _ = tx.send(granted.as_bool());
                });
                AVCaptureDevice::requestAccessForMediaType_completionHandler(media_type, &handler);
                let _ = rx.recv_timeout(std::time::Duration::from_secs(20));
            }
        }
    }
    check_permissions(probe_folders)
}

#[cfg(not(target_os = "macos"))]
pub fn request_microphone_permission(probe_folders: bool) -> PermissionStatus {
    check_permissions(probe_folders)
}

/// Request macOS Speech Recognition permission (awaits OS prompt or opens Privacy Settings if denied).
#[cfg(target_os = "macos")]
pub fn request_speech_permission(probe_folders: bool) -> PermissionStatus {
    use block2::RcBlock;
    use objc2_speech::{SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus};

    unsafe {
        let current = SFSpeechRecognizer::authorizationStatus();
        if current == SFSpeechRecognizerAuthorizationStatus::Denied
            || current == SFSpeechRecognizerAuthorizationStatus::Restricted
        {
            let _ = open_privacy_settings("speech");
            return check_permissions(probe_folders);
        }
        if current == SFSpeechRecognizerAuthorizationStatus::NotDetermined {
            let (tx, rx) = std::sync::mpsc::sync_channel::<()>(1);
            let handler = RcBlock::new(move |_status: SFSpeechRecognizerAuthorizationStatus| {
                let _ = tx.send(());
            });
            SFSpeechRecognizer::requestAuthorization(&handler);
            let _ = rx.recv_timeout(std::time::Duration::from_secs(20));
        }
    }
    check_permissions(probe_folders)
}

#[cfg(not(target_os = "macos"))]
pub fn request_speech_permission(probe_folders: bool) -> PermissionStatus {
    check_permissions(probe_folders)
}

/// Open the relevant macOS Privacy & Security System Settings pane.
#[cfg(target_os = "macos")]
pub fn open_privacy_settings(pane: &str) -> Result<(), String> {
    let url = match pane {
        "full_disk_access" | "all_files" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"
        }
        "microphone" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        "speech" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_SpeechRecognition"
        }
        "accessibility" => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        _ => "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders",
    };
    std::process::Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
pub fn open_privacy_settings(pane: &str) -> Result<(), String> {
    let uri = match pane {
        "microphone" => "ms-settings:privacy-microphone",
        "speech" => "ms-settings:privacy-speech",
        _ => "ms-settings:privacy-broadfilesystemaccess",
    };
    std::process::Command::new("cmd")
        .args(["/C", "start", "", uri])
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn open_privacy_settings(_pane: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "macos")]
pub mod apple_speech {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use block2::RcBlock;
    use filo_core::voice::{AudioCaptureStream, StreamingResampler};
    use objc2::rc::Retained;
    use objc2::AnyThread;
    use objc2_avf_audio::{AVAudioFormat, AVAudioPCMBuffer};
    use objc2_foundation::{NSArray, NSError, NSString};
    use objc2_speech::{
        SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
        SFSpeechRecognitionTaskHint, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
    };

    struct AppleSpeechHandles {
        request: Retained<SFSpeechAudioBufferRecognitionRequest>,
        task: Retained<SFSpeechRecognitionTask>,
        _recognizer: Retained<SFSpeechRecognizer>,
        format: Retained<AVAudioFormat>,
        target_rate: f64,
        target_channels: usize,
    }

    // Objective-C speech request/task instances are synchronized behind `Mutex`.
    unsafe impl Send for AppleSpeechHandles {}

    pub fn is_apple_speech_ready() -> bool {
        unsafe {
            if SFSpeechRecognizer::authorizationStatus()
                != SFSpeechRecognizerAuthorizationStatus::Authorized
            {
                return false;
            }
            let recognizer = SFSpeechRecognizer::new();
            recognizer.isAvailable() && recognizer.supportsOnDeviceRecognition()
        }
    }

    type TextCallback = Arc<Mutex<Box<dyn FnMut(String) + Send>>>;
    type ProcCallback = Arc<Mutex<Box<dyn FnMut() + Send>>>;

    pub struct AppleVoiceSession {
        capture: Arc<Mutex<Option<AudioCaptureStream>>>,
        handles: Arc<Mutex<Option<AppleSpeechHandles>>>,
        latest_text: Arc<Mutex<String>>,
        stopping: Arc<AtomicBool>,
        final_sent: Arc<AtomicBool>,
        on_final: TextCallback,
        on_processing: ProcCallback,
    }

    impl AppleVoiceSession {
        #[allow(clippy::too_many_arguments)]
        pub fn start_with_mode<L, P, Pr, F, E>(
            auto_stop: bool,
            noise_mode: &str,
            contextual_hints: Vec<String>,
            on_level: L,
            on_partial: P,
            on_processing: Pr,
            on_final: F,
            on_error: E,
        ) -> Result<Self, String>
        where
            L: FnMut(f32) + Send + 'static,
            P: FnMut(String) + Send + 'static,
            Pr: FnMut() + Send + 'static,
            F: FnMut(String) + Send + 'static,
            E: FnMut(String) + Send + 'static,
        {
            if !is_apple_speech_ready() {
                return Err("Apple on-device speech recognition is unavailable".to_string());
            }

            let (recognizer, request, format, target_rate, target_channels) = unsafe {
                let recognizer = SFSpeechRecognizer::new();
                let request = SFSpeechAudioBufferRecognitionRequest::new();
                request.setRequiresOnDeviceRecognition(true);
                request.setShouldReportPartialResults(true);
                request.setTaskHint(SFSpeechRecognitionTaskHint::Search);
                request.setAddsPunctuation(false);
                if !contextual_hints.is_empty() {
                    let ns_strings: Vec<Retained<NSString>> = contextual_hints
                        .iter()
                        .take(100)
                        .map(|s| NSString::from_str(s))
                        .collect();
                    let ns_refs: Vec<&NSString> = ns_strings.iter().map(|s| &**s).collect();
                    let arr = NSArray::from_slice(&ns_refs);
                    request.setContextualStrings(&arr);
                }
                let format = request.nativeAudioFormat();
                let rate = format.sampleRate().max(16_000.0);
                let chans = (format.channelCount() as usize).max(1);
                (recognizer, request, format, rate, chans)
            };

            let latest_text = Arc::new(Mutex::new(String::new()));
            let stopping = Arc::new(AtomicBool::new(false));
            let final_sent = Arc::new(AtomicBool::new(false));
            let on_partial = Arc::new(Mutex::new(
                Box::new(on_partial) as Box<dyn FnMut(String) + Send>
            ));
            let on_processing = Arc::new(Mutex::new(
                Box::new(on_processing) as Box<dyn FnMut() + Send>
            ));
            let on_final = Arc::new(Mutex::new(
                Box::new(on_final) as Box<dyn FnMut(String) + Send>
            ));
            let on_error = Arc::new(Mutex::new(
                Box::new(on_error) as Box<dyn FnMut(String) + Send>
            ));

            let capture_cell: Arc<Mutex<Option<AudioCaptureStream>>> = Arc::new(Mutex::new(None));

            let cb_latest = Arc::clone(&latest_text);
            let cb_sent = Arc::clone(&final_sent);
            let cb_stopping = Arc::clone(&stopping);
            let cb_capture = Arc::clone(&capture_cell);
            let cb_partial = Arc::clone(&on_partial);
            let cb_final = Arc::clone(&on_final);
            let cb_error = Arc::clone(&on_error);

            let handler = RcBlock::new(
                move |result: *mut SFSpeechRecognitionResult, err: *mut NSError| {
                    if !result.is_null() {
                        let (text, is_final) = unsafe {
                            let r = &*result;
                            (
                                r.bestTranscription().formattedString().to_string(),
                                r.isFinal(),
                            )
                        };
                        let trimmed = text.trim().to_string();
                        if let Ok(mut g) = cb_latest.lock() {
                            *g = trimmed.clone();
                        }
                        if !trimmed.is_empty() && !cb_sent.load(Ordering::Relaxed) {
                            if let Ok(mut cb) = cb_partial.lock() {
                                cb(trimmed.clone());
                            }
                        }
                        if is_final && !cb_sent.swap(true, Ordering::SeqCst) {
                            cb_stopping.store(true, Ordering::Relaxed);
                            if let Ok(mut cap) = cb_capture.lock() {
                                drop(cap.take());
                            }
                            if let Ok(mut cb) = cb_final.lock() {
                                cb(trimmed);
                            }
                        }
                    } else if !err.is_null() && !cb_sent.swap(true, Ordering::SeqCst) {
                        cb_stopping.store(true, Ordering::Relaxed);
                        if let Ok(mut cap) = cb_capture.lock() {
                            drop(cap.take());
                        }
                        let fallback = cb_latest.lock().map(|g| g.clone()).unwrap_or_default();
                        if !fallback.trim().is_empty() {
                            if let Ok(mut cb) = cb_final.lock() {
                                cb(fallback);
                            }
                        } else {
                            let desc = unsafe { (&*err).localizedDescription() }.to_string();
                            if let Ok(mut cb) = cb_error.lock() {
                                cb(desc);
                            }
                        }
                    }
                },
            );

            let task =
                unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };

            let handles = Arc::new(Mutex::new(Some(AppleSpeechHandles {
                request,
                task,
                _recognizer: recognizer,
                format,
                target_rate,
                target_channels,
            })));

            let audio_handles = Arc::clone(&handles);
            let audio_stopping = Arc::clone(&stopping);
            let audio_capture_ref = Arc::clone(&capture_cell);
            let audio_latest = Arc::clone(&latest_text);
            let audio_sent = Arc::clone(&final_sent);
            let audio_proc = Arc::clone(&on_processing);
            let audio_final = Arc::clone(&on_final);
            let mut on_level = on_level;

            let noise_mode_owned = noise_mode.to_string();
            let mut whisper_agc = filo_core::voice::StreamingWhisperAgc::new();
            let mut agc_buf: Vec<f32> = Vec::with_capacity(2048);
            let mut clean_resampler: Option<StreamingResampler> = None;
            let mut fallback_resampler: Option<StreamingResampler> = None;
            let stream = AudioCaptureStream::start_dual_with_mode(
                auto_stop,
                move |native_mono, src_rate, mono_16k, vad_step| {
                    if audio_stopping.load(Ordering::Relaxed) {
                        return;
                    }
                    if !mono_16k.is_empty() || !native_mono.is_empty() {
                        if let Ok(guard) = audio_handles.lock() {
                            if let Some(ref h) = *guard {
                                let dst_rate = h.target_rate.round().max(16_000.0) as u32;
                                let samples = if !mono_16k.is_empty() {
                                    whisper_agc.process_into(
                                        mono_16k,
                                        &noise_mode_owned,
                                        &mut agc_buf,
                                    );
                                    clean_resampler
                                        .get_or_insert_with(|| {
                                            StreamingResampler::new(16_000, dst_rate)
                                        })
                                        .push_mono(&agc_buf)
                                } else {
                                    fallback_resampler
                                        .get_or_insert_with(|| {
                                            StreamingResampler::new(src_rate, dst_rate)
                                        })
                                        .push_mono(native_mono)
                                };
                                if !samples.is_empty() {
                                    unsafe {
                                        if let Some(pcm) =
                                            AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(
                                                AVAudioPCMBuffer::alloc(),
                                                &h.format,
                                                samples.len() as u32,
                                            )
                                        {
                                            pcm.setFrameLength(samples.len() as u32);
                                            let chan = pcm.floatChannelData();
                                            if !chan.is_null() {
                                                let chan_ptrs = std::slice::from_raw_parts(
                                                    chan,
                                                    h.target_channels,
                                                );
                                                for ptr in chan_ptrs {
                                                    std::ptr::copy_nonoverlapping(
                                                        samples.as_ptr(),
                                                        ptr.as_ptr(),
                                                        samples.len(),
                                                    );
                                                }
                                                h.request.appendAudioPCMBuffer(&pcm);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    on_level(vad_step.level);
                    if vad_step.end_of_utterance && !audio_stopping.swap(true, Ordering::SeqCst) {
                        spawn_finisher(
                            Arc::clone(&audio_capture_ref),
                            Arc::clone(&audio_handles),
                            Arc::clone(&audio_latest),
                            Arc::clone(&audio_sent),
                            Arc::clone(&audio_proc),
                            Arc::clone(&audio_final),
                        );
                    }
                },
            )
            .map_err(|e| e.to_string())?;

            if let Ok(mut g) = capture_cell.lock() {
                *g = Some(stream);
            }

            Ok(Self {
                capture: capture_cell,
                handles,
                latest_text,
                stopping,
                final_sent,
                on_final,
                on_processing,
            })
        }

        pub fn set_auto_stop(&self, auto_stop: bool) {
            if let Ok(cap) = self.capture.lock() {
                if let Some(ref stream) = *cap {
                    stream.set_auto_stop(auto_stop);
                }
            }
        }

        pub fn finish(&self) {
            if !self.stopping.swap(true, Ordering::SeqCst) {
                spawn_finisher(
                    Arc::clone(&self.capture),
                    Arc::clone(&self.handles),
                    Arc::clone(&self.latest_text),
                    Arc::clone(&self.final_sent),
                    Arc::clone(&self.on_processing),
                    Arc::clone(&self.on_final),
                );
            }
        }
    }

    impl Drop for AppleVoiceSession {
        fn drop(&mut self) {
            self.stopping.store(true, Ordering::Relaxed);
            if let Ok(mut cap) = self.capture.lock() {
                drop(cap.take());
            }
            if !self.final_sent.load(Ordering::Relaxed) {
                if let Ok(mut h) = self.handles.lock() {
                    if let Some(handles) = h.take() {
                        unsafe {
                            handles.request.endAudio();
                            handles.task.cancel();
                        }
                    }
                }
            }
        }
    }

    fn spawn_finisher(
        capture: Arc<Mutex<Option<AudioCaptureStream>>>,
        handles: Arc<Mutex<Option<AppleSpeechHandles>>>,
        latest_text: Arc<Mutex<String>>,
        final_sent: Arc<AtomicBool>,
        on_processing: ProcCallback,
        on_final: TextCallback,
    ) {
        std::thread::spawn(move || {
            if let Ok(mut cb) = on_processing.lock() {
                cb();
            }
            if let Ok(mut cap) = capture.lock() {
                if let Some(mut stream) = cap.take() {
                    stream.stop();
                }
            }
            std::thread::sleep(Duration::from_millis(20));
            if let Ok(guard) = handles.lock() {
                if let Some(ref h) = *guard {
                    unsafe {
                        h.request.endAudio();
                        h.task.finish();
                    }
                }
            }
            // Guarantee delivery even if Apple's recognizer produces zero tokens on quiet audio.
            for _ in 0..18 {
                if final_sent.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            if !final_sent.swap(true, Ordering::SeqCst) {
                let text = latest_text.lock().map(|g| g.clone()).unwrap_or_default();
                if let Ok(mut cb) = on_final.lock() {
                    cb(text);
                }
            }
            if let Ok(mut g) = handles.lock() {
                drop(g.take());
            }
        });
    }
}

/// Copy one or more real local file handles onto the OS pasteboard so Chrome, Slack, Gmail,
/// Finder, Explorer, and Claude Desktop accept `Cmd+V` / `Ctrl+V` as attached file(s).
#[cfg(target_os = "macos")]
pub fn copy_files_to_pasteboard(paths: &[std::path::PathBuf]) -> Result<(), String> {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString, NSURL};

    if paths.is_empty() {
        return Err("no files selected to copy".to_string());
    }

    let mut urls: Vec<Retained<NSURL>> = Vec::with_capacity(paths.len());
    for path in paths {
        if !path.exists() {
            return Err(format!("file does not exist: {}", path.display()));
        }
        let abs = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        let abs_str = abs
            .to_str()
            .ok_or_else(|| "file path is not valid UTF-8".to_string())?;
        let ns_path = NSString::from_str(abs_str);
        urls.push(NSURL::fileURLWithPath(&ns_path));
    }

    let refs: Vec<&ProtocolObject<dyn NSPasteboardWriting>> = urls
        .iter()
        .map(|u| ProtocolObject::from_ref(&**u))
        .collect();
    let objects = NSArray::from_slice(&refs);

    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    let ok = pasteboard.writeObjects(&objects);
    if !ok {
        return Err("NSPasteboard::writeObjects returned false".to_string());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn copy_files_to_pasteboard(paths: &[std::path::PathBuf]) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GHND};
    use windows_sys::Win32::UI::Shell::DROPFILES;

    if paths.is_empty() {
        return Err("no files selected to copy".to_string());
    }

    let mut utf16_paths: Vec<u16> = Vec::new();
    for path in paths {
        if !path.exists() {
            return Err(format!("file does not exist: {}", path.display()));
        }
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        let cleaned = abs.to_string_lossy();
        let trimmed = cleaned.strip_prefix(r"\\?\").unwrap_or(&cleaned);
        utf16_paths.extend(trimmed.encode_utf16());
        utf16_paths.push(0);
    }
    utf16_paths.push(0); // double null terminator

    let header_bytes = std::mem::size_of::<DROPFILES>();
    let total_bytes = header_bytes + utf16_paths.len() * 2;
    const CF_HDROP_FORMAT: u32 = 15;

    unsafe {
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if !opened {
            return Err("OpenClipboard failed".to_string());
        }
        let hmem = GlobalAlloc(GHND, total_bytes);
        if hmem.is_null() {
            CloseClipboard();
            return Err("GlobalAlloc failed".to_string());
        }
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = windows_sys::Win32::Foundation::GlobalFree(hmem);
            CloseClipboard();
            return Err("GlobalLock failed".to_string());
        }
        let dropfiles = ptr as *mut DROPFILES;
        (*dropfiles).pFiles = header_bytes as u32;
        (*dropfiles).fWide = 1;
        std::ptr::copy_nonoverlapping(
            utf16_paths.as_ptr() as *const u8,
            ptr.add(header_bytes),
            utf16_paths.len() * 2,
        );
        GlobalUnlock(hmem);
        EmptyClipboard();
        let set_res = SetClipboardData(CF_HDROP_FORMAT, hmem);
        CloseClipboard();
        if set_res.is_null() {
            let _ = windows_sys::Win32::Foundation::GlobalFree(hmem);
            return Err("SetClipboardData(CF_HDROP) failed".to_string());
        }
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn copy_files_to_pasteboard(paths: &[std::path::PathBuf]) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    if paths.is_empty() {
        return Err("no files selected to copy".to_string());
    }
    let mut uri_lines = Vec::with_capacity(paths.len());
    for path in paths {
        if !path.exists() {
            return Err(format!("file does not exist: {}", path.display()));
        }
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        let encoded = abs.to_string_lossy().replace(' ', "%20");
        uri_lines.push(format!("file://{encoded}"));
    }
    let payload = format!("{}\n", uri_lines.join("\n"));

    if let Ok(mut child) = Command::new("wl-copy")
        .args(["--type", "text/uri-list"])
        .stdin(Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload.as_bytes());
        }
        if child.wait().is_ok_and(|s| s.success()) {
            return Ok(());
        }
    }
    if let Ok(mut child) = Command::new("xclip")
        .args(["-selection", "clipboard", "-t", "text/uri-list"])
        .stdin(Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload.as_bytes());
        }
        if child.wait().is_ok_and(|s| s.success()) {
            return Ok(());
        }
    }
    Err("Install wl-copy (Wayland) or xclip (X11) to paste file handles on Linux".to_string())
}

/// Copy plain UTF-8 snippet/cell text to the OS clipboard without mutating user files.
#[cfg(target_os = "macos")]
pub fn copy_text_to_pasteboard(text: &str) -> Result<(), String> {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{NSPasteboard, NSPasteboardWriting};
    use objc2_foundation::{NSArray, NSString};

    let ns_text = NSString::from_str(text);
    let obj: &ProtocolObject<dyn NSPasteboardWriting> = ProtocolObject::from_ref(&*ns_text);
    let objects = NSArray::from_slice(&[obj]);
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    if !pasteboard.writeObjects(&objects) {
        return Err("NSPasteboard::writeObjects returned false for text".to_string());
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn copy_text_to_pasteboard(text: &str) -> Result<(), String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GHND};

    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    let total_bytes = utf16.len() * 2;
    const CF_UNICODETEXT_FORMAT: u32 = 13;

    unsafe {
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if !opened {
            return Err("OpenClipboard failed".to_string());
        }
        let hmem = GlobalAlloc(GHND, total_bytes);
        if hmem.is_null() {
            CloseClipboard();
            return Err("GlobalAlloc failed".to_string());
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            CloseClipboard();
            return Err("GlobalLock failed".to_string());
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
        GlobalUnlock(hmem);
        EmptyClipboard();
        let set_res = SetClipboardData(CF_UNICODETEXT_FORMAT, hmem);
        CloseClipboard();
        if set_res.is_null() {
            return Err("SetClipboardData(CF_UNICODETEXT) failed".to_string());
        }
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn copy_text_to_pasteboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    for (cmd, args) in [
        ("wl-copy", &[][..]),
        ("xclip", &["-selection", "clipboard"][..]),
    ] {
        if let Ok(mut child) = Command::new(cmd).args(args).stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return Ok(());
            }
        }
    }
    Err("Install wl-copy (Wayland) or xclip (X11) to copy text on Linux".to_string())
}

/// Reveal an indexed file in Finder / Explorer / system file manager strictly read-only.
#[cfg(target_os = "macos")]
pub fn reveal_in_file_manager(path: &std::path::Path) -> Result<(), String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    std::process::Command::new("open")
        .arg("-R")
        .arg(&abs)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn reveal_in_file_manager(path: &std::path::Path) -> Result<(), String> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = abs.to_string_lossy();
    let clean = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    std::process::Command::new("explorer")
        .arg(format!("/select,{clean}"))
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn reveal_in_file_manager(path: &std::path::Path) -> Result<(), String> {
    let target = path.parent().unwrap_or(path);
    std::process::Command::new("xdg-open")
        .arg(target)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

static SINGLE_KEY_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

fn encode_single_key_mode(mode: &str) -> u8 {
    match mode.trim().to_ascii_lowercase().as_str() {
        "right_option" => 1,
        "left_option" => 2,
        "right_command" => 3,
        _ => 0,
    }
}

pub fn set_single_key_trigger_mode(mode: &str) {
    let encoded = encode_single_key_mode(mode);
    SINGLE_KEY_MODE.store(encoded, std::sync::atomic::Ordering::Relaxed);
    #[cfg(target_os = "windows")]
    win_single_key::sync_hook_lifecycle(encoded);
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceCounterForEventType(state_id: u32, event_type: u32) -> u32;
}

#[cfg(target_os = "macos")]
fn snapshot_hid_counters() -> (u32, u32, u32) {
    // kCGEventSourceStateCombinedSessionState = 1
    // kCGEventKeyDown = 10, kCGEventLeftMouseDown = 1, kCGEventRightMouseDown = 3
    // CoreGraphics reports session-wide counters without reading keys or needing Accessibility consent.
    unsafe {
        (
            CGEventSourceCounterForEventType(1, 10),
            CGEventSourceCounterForEventType(1, 1),
            CGEventSourceCounterForEventType(1, 3),
        )
    }
}

/// Single-key chord detection works safely without blocking OS shortcuts on macOS and Windows.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn is_single_key_hook_safe() -> bool {
    true
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn is_single_key_hook_safe() -> bool {
    false
}

/// Read raw PNG screenshot bytes from the clipboard if the pasteboard change count bumped cleanly.
#[cfg(target_os = "macos")]
pub fn read_clipboard_image_if_changed(last_change: &mut isize) -> Option<Vec<u8>> {
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::NSString;

    let pb = NSPasteboard::generalPasteboard();
    let count = pb.changeCount();
    if count == *last_change {
        return None;
    }
    *last_change = count;
    // Ignore concealed / transient / auto-generated password manager pasteboard entries.
    if let Some(types) = pb.types() {
        for i in 0..types.count() {
            let s = types.objectAtIndex(i).to_string();
            if s == "org.nspasteboard.ConcealedType"
                || s == "org.nspasteboard.TransientType"
                || s == "org.nspasteboard.AutoGeneratedType"
                || s.starts_with("com.agilebits.onepassword")
            {
                return None;
            }
        }
    }
    // Ignore file-URL copies (including our own drag/Cmd+C copies) so only raw image/screenshot captures land.
    if pb
        .stringForType(&NSString::from_str("public.file-url"))
        .is_some()
    {
        return None;
    }
    let data = pb.dataForType(&NSString::from_str("public.png"))?;
    let bytes = data.to_vec();
    if bytes.is_empty() || bytes.len() > 20 * 1024 * 1024 {
        return None;
    }
    Some(bytes)
}

#[cfg(target_os = "windows")]
pub fn read_clipboard_image_if_changed(last_change: &mut isize) -> Option<Vec<u8>> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    unsafe {
        let seq = GetClipboardSequenceNumber() as isize;
        if seq == 0 || seq == *last_change {
            return None;
        }
        *last_change = seq;
        if IsClipboardFormatAvailable(15) != 0 {
            return None;
        }
        let fmt_name: Vec<u16> = "PNG".encode_utf16().chain(std::iter::once(0)).collect();
        let png_fmt = RegisterClipboardFormatW(fmt_name.as_ptr());
        if png_fmt == 0 || IsClipboardFormatAvailable(png_fmt) == 0 {
            return None;
        }
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(std::ptr::null_mut()) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if !opened {
            return None;
        }
        let handle = GetClipboardData(png_fmt);
        let bytes = if handle.is_null() {
            None
        } else {
            let size = GlobalSize(handle);
            let ptr = GlobalLock(handle) as *const u8;
            let out = if !ptr.is_null() && size > 8 && size <= 20 * 1024 * 1024 {
                Some(std::slice::from_raw_parts(ptr, size).to_vec())
            } else {
                None
            };
            let _ = GlobalUnlock(handle);
            out
        };
        CloseClipboard();
        bytes
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn read_clipboard_image_if_changed(last_change: &mut isize) -> Option<Vec<u8>> {
    use sha2::{Digest, Sha256};
    use std::process::Command;

    let (types, img_cmd, img_args): (Vec<u8>, &str, &[&str]) =
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let out = Command::new("wl-paste").arg("--list-types").output().ok()?;
            if !out.status.success() {
                return None;
            }
            (
                out.stdout,
                "wl-paste",
                &["--no-newline", "--type", "image/png"],
            )
        } else {
            let out = Command::new("xclip")
                .args(["-selection", "clipboard", "-t", "TARGETS", "-o"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            (
                out.stdout,
                "xclip",
                &["-selection", "clipboard", "-t", "image/png", "-o"],
            )
        };
    let types_str = String::from_utf8_lossy(&types);
    if types_str.contains("text/uri-list") || !types_str.contains("image/png") {
        return None;
    }
    let img_out = Command::new(img_cmd).args(img_args).output().ok()?;
    if !img_out.status.success()
        || img_out.stdout.len() < 8
        || img_out.stdout.len() > 20 * 1024 * 1024
    {
        return None;
    }
    let digest = Sha256::digest(&img_out.stdout);
    let mut head = [0u8; 8];
    head.copy_from_slice(&digest[..8]);
    let tag = i64::from_le_bytes(head) as isize;
    if tag == *last_change {
        return None;
    }
    *last_change = tag;
    Some(img_out.stdout)
}

#[cfg(target_os = "macos")]
pub fn start_single_key_monitor<F1, F2, F3>(
    initial_mode: &str,
    on_quick_tap: F1,
    on_hold_start: F2,
    on_hold_end: F3,
) where
    F1: Fn() + Send + Sync + 'static,
    F2: Fn() + Send + Sync + 'static,
    F3: Fn() + Send + Sync + 'static,
{
    use block2::RcBlock;
    use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType};
    use std::ptr::NonNull;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    set_single_key_trigger_mode(initial_mode);

    #[derive(Default)]
    struct Tracker {
        down_at: Option<Instant>,
        start_counters: (u32, u32, u32),
        chord_dirty: bool,
        voice_started: bool,
        seq: u64,
    }

    let tracker = Arc::new(Mutex::new(Tracker::default()));
    let on_quick_tap = Arc::new(on_quick_tap);
    let on_hold_start = Arc::new(on_hold_start);
    let on_hold_end = Arc::new(on_hold_end);

    let handle_event = {
        let tracker = Arc::clone(&tracker);
        let on_quick_tap = Arc::clone(&on_quick_tap);
        let on_hold_start = Arc::clone(&on_hold_start);
        let on_hold_end = Arc::clone(&on_hold_end);
        move |event_ptr: NonNull<NSEvent>| {
            let mode = SINGLE_KEY_MODE.load(std::sync::atomic::Ordering::Relaxed);
            if mode == 0 {
                if let Ok(mut g) = tracker.lock() {
                    g.down_at = None;
                    g.chord_dirty = false;
                    g.voice_started = false;
                }
                return;
            }
            let (target_keycode, target_flag) = match mode {
                1 => (61u16, NSEventModifierFlags::Option),
                2 => (58u16, NSEventModifierFlags::Option),
                3 => (54u16, NSEventModifierFlags::Command),
                _ => return,
            };

            let ev = unsafe { event_ptr.as_ref() };
            let ev_type = ev.r#type();
            if matches!(
                ev_type,
                NSEventType::KeyDown | NSEventType::LeftMouseDown | NSEventType::RightMouseDown
            ) {
                if let Ok(mut g) = tracker.lock() {
                    if g.down_at.is_some() {
                        g.chord_dirty = true;
                    }
                }
                return;
            }
            if ev_type != NSEventType::FlagsChanged {
                return;
            }

            let key_code = ev.keyCode();
            let flags = ev.modifierFlags();
            let relevant = flags
                & (NSEventModifierFlags::Control
                    | NSEventModifierFlags::Shift
                    | NSEventModifierFlags::Option
                    | NSEventModifierFlags::Command
                    | NSEventModifierFlags::CapsLock
                    | NSEventModifierFlags::Function);

            let mut action: Option<u8> = None; // 1 = quick tap, 2 = hold end
            {
                let Ok(mut g) = tracker.lock() else {
                    return;
                };
                if key_code == target_keycode
                    && flags.contains(target_flag)
                    && relevant == target_flag
                {
                    if g.down_at.is_none() {
                        g.down_at = Some(Instant::now());
                        g.start_counters = snapshot_hid_counters();
                        g.chord_dirty = false;
                        g.voice_started = false;
                        g.seq = g.seq.wrapping_add(1);
                        let seq = g.seq;
                        let tracker_timer = Arc::clone(&tracker);
                        let on_hold_start_timer = Arc::clone(&on_hold_start);
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(220));
                            let current_counters = snapshot_hid_counters();
                            let fire = {
                                let Ok(mut tg) = tracker_timer.lock() else {
                                    return;
                                };
                                if current_counters != tg.start_counters {
                                    tg.chord_dirty = true;
                                }
                                if tg.seq == seq
                                    && tg.down_at.is_some()
                                    && !tg.chord_dirty
                                    && !tg.voice_started
                                    && SINGLE_KEY_MODE.load(std::sync::atomic::Ordering::Relaxed)
                                        != 0
                                {
                                    tg.voice_started = true;
                                    true
                                } else {
                                    false
                                }
                            };
                            if fire {
                                on_hold_start_timer();
                            }
                        });
                    }
                } else if g.down_at.is_some() {
                    if snapshot_hid_counters() != g.start_counters {
                        g.chord_dirty = true;
                    }
                    if key_code == target_keycode && !flags.contains(target_flag) {
                        let started = g.down_at.take();
                        let was_voice = g.voice_started;
                        let dirty = g.chord_dirty;
                        g.voice_started = false;
                        g.chord_dirty = false;
                        g.seq = g.seq.wrapping_add(1);
                        if !dirty {
                            if was_voice {
                                action = Some(2);
                            } else if started
                                .is_some_and(|t| t.elapsed() < Duration::from_millis(280))
                            {
                                action = Some(1);
                            }
                        }
                    } else if !relevant.is_empty() && relevant != target_flag {
                        g.chord_dirty = true;
                    }
                }
            }

            match action {
                Some(1) => on_quick_tap(),
                Some(2) => on_hold_end(),
                _ => {}
            }
        }
    };

    let mask = NSEventMask::FlagsChanged
        | NSEventMask::KeyDown
        | NSEventMask::LeftMouseDown
        | NSEventMask::RightMouseDown;
    let global_handler = handle_event.clone();
    let global_block = RcBlock::new(move |ev: NonNull<NSEvent>| {
        global_handler(ev);
    });
    if let Some(mon) = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global_block) {
        std::mem::forget(mon);
    }
    std::mem::forget(global_block);

    let local_handler = handle_event;
    let local_block = RcBlock::new(move |ev: NonNull<NSEvent>| -> *mut NSEvent {
        local_handler(ev);
        ev.as_ptr()
    });
    if let Some(mon) =
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local_block) }
    {
        std::mem::forget(mon);
    }
    std::mem::forget(local_block);
}

#[cfg(target_os = "windows")]
mod win_single_key {
    use super::SINGLE_KEY_MODE;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::mpsc::{sync_channel, RecvTimeoutError, SyncSender};
    use std::sync::{Arc, OnceLock};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LMENU, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RWIN,
        VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
        KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
        WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    #[derive(Clone, Copy)]
    enum WinHookEvent {
        TargetDown,
        TargetUp,
        ChordDirty,
    }

    static HOOK_TX: OnceLock<SyncSender<WinHookEvent>> = OnceLock::new();
    static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
    static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
    static LAST_LCTRL_DOWN_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    unsafe extern "system" fn ll_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            if let Some(tx) = HOOK_TX.get() {
                let mode = SINGLE_KEY_MODE.load(Ordering::Relaxed);
                if mode != 0 {
                    let target_vk: u32 = match mode {
                        1 => VK_RMENU as u32,
                        2 => VK_LMENU as u32,
                        3 => VK_RCONTROL as u32,
                        _ => 0,
                    };
                    if target_vk != 0 {
                        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
                        if (kb.flags & LLKHF_INJECTED) != 0 {
                            return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
                        }
                        let msg = wparam as u32;
                        let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                        let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
                        if kb.vkCode == VK_LCONTROL as u32 && is_down {
                            LAST_LCTRL_DOWN_MS
                                .store(super::super::now_epoch_ms(), Ordering::Relaxed);
                        }
                        if kb.vkCode != target_vk {
                            let is_altgr_lctrl =
                                kb.vkCode == VK_LCONTROL as u32 && target_vk == VK_RMENU as u32;
                            if is_down && !is_altgr_lctrl {
                                let _ = tx.try_send(WinHookEvent::ChordDirty);
                            }
                        } else if is_down {
                            let rctrl_down =
                                GetAsyncKeyState(VK_RCONTROL as i32) as u16 & 0x8000 != 0;
                            let lctrl_down =
                                GetAsyncKeyState(VK_LCONTROL as i32) as u16 & 0x8000 != 0;
                            let lctrl_is_altgr_prefix = target_vk == VK_RMENU as u32
                                && lctrl_down
                                && !rctrl_down
                                && super::super::now_epoch_ms()
                                    .saturating_sub(LAST_LCTRL_DOWN_MS.load(Ordering::Relaxed))
                                    <= 15;
                            let ctrl_other = (rctrl_down && target_vk != VK_RCONTROL as u32)
                                || (lctrl_down && !lctrl_is_altgr_prefix);
                            let other_mods = ctrl_other
                                || (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000 != 0)
                                || (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000 != 0
                                    && target_vk != VK_RMENU as u32
                                    && target_vk != VK_LMENU as u32)
                                || (GetAsyncKeyState(VK_LWIN as i32) as u16 & 0x8000 != 0)
                                || (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000 != 0);
                            let _ = tx.try_send(if other_mods {
                                WinHookEvent::ChordDirty
                            } else {
                                WinHookEvent::TargetDown
                            });
                        } else if is_up {
                            let _ = tx.try_send(WinHookEvent::TargetUp);
                        }
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    pub fn spawn_hook_thread_if_needed() {
        if HOOK_ACTIVE.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(move || unsafe {
            let tid = GetCurrentThreadId();
            HOOK_THREAD_ID.store(tid, Ordering::SeqCst);
            let hook =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_hook_proc), std::ptr::null_mut(), 0);
            if hook.is_null() {
                HOOK_THREAD_ID.store(0, Ordering::SeqCst);
                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            let _ = UnhookWindowsHookEx(hook);
            HOOK_THREAD_ID.store(0, Ordering::SeqCst);
            HOOK_ACTIVE.store(false, Ordering::SeqCst);
        });
    }

    pub fn sync_hook_lifecycle(mode: u8) {
        if HOOK_TX.get().is_none() {
            return;
        }
        if mode == 0 {
            let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
            if tid != 0 {
                unsafe {
                    let _ = PostThreadMessageW(tid, WM_QUIT, 0, 0);
                }
            }
        } else {
            spawn_hook_thread_if_needed();
        }
    }

    pub fn start<F1, F2, F3>(
        initial_mode: &str,
        on_quick_tap: F1,
        on_hold_start: F2,
        on_hold_end: F3,
    ) where
        F1: Fn() + Send + Sync + 'static,
        F2: Fn() + Send + Sync + 'static,
        F3: Fn() + Send + Sync + 'static,
    {
        let (tx, rx) = sync_channel::<WinHookEvent>(64);
        let _ = HOOK_TX.set(tx);
        let mode = super::encode_single_key_mode(initial_mode);
        SINGLE_KEY_MODE.store(mode, Ordering::Relaxed);

        let cb_tap = Arc::new(on_quick_tap);
        let cb_hold = Arc::new(on_hold_start);
        let cb_end = Arc::new(on_hold_end);

        std::thread::spawn(move || {
            let mut down_at: Option<Instant> = None;
            let mut chord_dirty = false;
            let mut voice_started = false;
            loop {
                let wait = if down_at.is_some() && !voice_started && !chord_dirty {
                    Duration::from_millis(20)
                } else {
                    Duration::from_millis(250)
                };
                match rx.recv_timeout(wait) {
                    Ok(WinHookEvent::ChordDirty) => {
                        if down_at.is_some() {
                            chord_dirty = true;
                        }
                    }
                    Ok(WinHookEvent::TargetDown) => {
                        if SINGLE_KEY_MODE.load(Ordering::Relaxed) != 0 && down_at.is_none() {
                            down_at = Some(Instant::now());
                            chord_dirty = false;
                            voice_started = false;
                        }
                    }
                    Ok(WinHookEvent::TargetUp) => {
                        if let Some(started) = down_at.take() {
                            let was_voice = voice_started;
                            let dirty = chord_dirty;
                            voice_started = false;
                            chord_dirty = false;
                            if !dirty && SINGLE_KEY_MODE.load(Ordering::Relaxed) != 0 {
                                if was_voice {
                                    let f = Arc::clone(&cb_end);
                                    std::thread::spawn(move || f());
                                } else if started.elapsed() < Duration::from_millis(280) {
                                    let f = Arc::clone(&cb_tap);
                                    std::thread::spawn(move || f());
                                }
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some(started) = down_at {
                            if !chord_dirty
                                && !voice_started
                                && SINGLE_KEY_MODE.load(Ordering::Relaxed) != 0
                                && started.elapsed() >= Duration::from_millis(220)
                            {
                                voice_started = true;
                                let f = Arc::clone(&cb_hold);
                                std::thread::spawn(move || f());
                            }
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        if mode != 0 {
            spawn_hook_thread_if_needed();
        }
    }
}

#[cfg(target_os = "windows")]
pub fn start_single_key_monitor<F1, F2, F3>(
    initial_mode: &str,
    on_quick_tap: F1,
    on_hold_start: F2,
    on_hold_end: F3,
) where
    F1: Fn() + Send + Sync + 'static,
    F2: Fn() + Send + Sync + 'static,
    F3: Fn() + Send + Sync + 'static,
{
    win_single_key::start(initial_mode, on_quick_tap, on_hold_start, on_hold_end);
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn start_single_key_monitor<F1, F2, F3>(
    initial_mode: &str,
    _on_quick_tap: F1,
    _on_hold_start: F2,
    _on_hold_end: F3,
) where
    F1: Fn() + Send + Sync + 'static,
    F2: Fn() + Send + Sync + 'static,
    F3: Fn() + Send + Sync + 'static,
{
    set_single_key_trigger_mode(initial_mode);
}

#[cfg(target_os = "macos")]
tauri_nspanel::tauri_panel! {
    panel!(PillPanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

#[cfg(target_os = "macos")]
pub fn configure_pill_window(win: &tauri::WebviewWindow) {
    use objc2_app_kit::{NSWindowCollectionBehavior, NSWindowStyleMask};
    use tauri_nspanel::{PanelLevel, WebviewWindowExt};

    if let Ok(panel) = win.to_panel::<PillPanel>() {
        panel.set_level(PanelLevel::Floating.value());
        panel.set_hides_on_deactivate(false);
        panel.set_floating_panel(true);
        let _ = panel.add_style_mask(NSWindowStyleMask::NonactivatingPanel);
        panel.set_collection_behavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
    }
}

#[cfg(target_os = "windows")]
pub fn configure_pill_window(win: &tauri::WebviewWindow) {
    use tauri::window::RawWindowHandle;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    if let Ok(wh) = win.window_handle() {
        if let RawWindowHandle::Win32(h) = wh.as_raw() {
            let hwnd = h.hwnd.get() as HWND;
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let _ = SetWindowLongPtrW(
                    hwnd,
                    GWL_EXSTYLE,
                    style | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOOLWINDOW as isize),
                );
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn configure_pill_window(_win: &tauri::WebviewWindow) {}

fn position_pill_top_right(win: &tauri::WebviewWindow) {
    if let Ok(Some(monitor)) = win.primary_monitor() {
        let scale = monitor.scale_factor();
        let size = monitor.size().to_logical::<f64>(scale);
        let pos = monitor.position().to_logical::<f64>(scale);
        let x = pos.x + (size.width - 380.0).max(16.0);
        let y = pos.y + 42.0;
        let _ = win.set_position(tauri::LogicalPosition::new(x, y));
    }
}

#[cfg(target_os = "macos")]
pub fn show_ambient_pill(win: &tauri::WebviewWindow) {
    use tauri::Manager;
    use tauri_nspanel::ManagerExt;
    position_pill_top_right(win);
    if let Ok(panel) = win.app_handle().get_webview_panel("pill") {
        panel.order_front_regardless();
    } else {
        let _ = win.show();
    }
}

#[cfg(not(target_os = "macos"))]
pub fn show_ambient_pill(win: &tauri::WebviewWindow) {
    position_pill_top_right(win);
    let _ = win.show();
}

#[cfg(target_os = "macos")]
pub fn hide_ambient_pill(win: &tauri::WebviewWindow) {
    use tauri::Manager;
    use tauri_nspanel::ManagerExt;
    if let Ok(panel) = win.app_handle().get_webview_panel("pill") {
        panel.hide();
    } else {
        let _ = win.hide();
    }
}

#[cfg(not(target_os = "macos"))]
pub fn hide_ambient_pill(win: &tauri::WebviewWindow) {
    let _ = win.hide();
}
