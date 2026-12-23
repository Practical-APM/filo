use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde::Serialize;
use tauri::Emitter;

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
    use std::sync::atomic::Ordering;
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

#[cfg(not(target_os = "macos"))]
pub fn configure_overlay_window(
    _app: &tauri::AppHandle,
    _window: &tauri::WebviewWindow,
    _is_dragging: Arc<AtomicBool>,
) {
}

pub fn show_overlay(app: &tauri::AppHandle, window: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        if macos_panel::show_panel(app) {
            return;
        }
    }
    let _ = app;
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

    let mut mic_status = "granted";
    let subkey: Vec<u16> =
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
    let value_name: Vec<u16> = "Value".encode_utf16().chain(std::iter::once(0)).collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
            let mut buf = [0u16; 64];
            let mut len = (buf.len() * 2) as u32;
            if RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut u8,
                &mut len,
            ) == 0
            {
                let words = (len as usize / 2).saturating_sub(1);
                let val = String::from_utf16_lossy(&buf[..words]).to_ascii_lowercase();
                if val.contains("deny") {
                    mic_status = "denied";
                }
            }
            RegCloseKey(hkey);
        }
    }

    PermissionStatus {
        full_disk_access: true,
        folders_granted: probe_folders,
        microphone_status: mic_status.to_string(),
        speech_status: "granted".to_string(),
        accessibility_granted: true,
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn check_permissions(probe_folders: bool) -> PermissionStatus {
    PermissionStatus {
        full_disk_access: true,
        folders_granted: probe_folders,
        microphone_status: "granted".to_string(),
        speech_status: "granted".to_string(),
        accessibility_granted: true,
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
        pub fn start_with_mode<L, P, Pr, F, E>(
            auto_stop: bool,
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

            let mut native_resampler: Option<StreamingResampler> = None;
            let stream = AudioCaptureStream::start_dual_with_mode(
                auto_stop,
                move |native_mono, src_rate, _mono_16k, vad_step| {
                    if audio_stopping.load(Ordering::Relaxed) {
                        return;
                    }
                    if !native_mono.is_empty() {
                        if let Ok(guard) = audio_handles.lock() {
                            if let Some(ref h) = *guard {
                                let dst_rate = h.target_rate.round().max(16_000.0) as u32;
                                let samples = native_resampler
                                    .get_or_insert_with(|| {
                                        StreamingResampler::new(src_rate, dst_rate)
                                    })
                                    .push_mono(native_mono);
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
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("OpenClipboard failed".to_string());
        }
        let hmem = GlobalAlloc(GHND, total_bytes);
        if hmem.is_null() {
            CloseClipboard();
            return Err("GlobalAlloc failed".to_string());
        }
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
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
        if OpenClipboard(std::ptr::null_mut()) == 0 {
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
