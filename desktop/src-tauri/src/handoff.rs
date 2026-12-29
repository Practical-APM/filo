//! Phase 3 native OS & browser handoff engine (Track A + Track B).
//!
//! Track A: Zero-permission OS pasteboard + calling-window focus restoration, plus opt-in `Cmd+V` /
//! `Ctrl+V` auto-paste under explicit Accessibility consent.
//! Track B: Active Open/Upload dialog detection (`AXUIElement` on macOS, `#32770` on Windows)
//! plus strictly read-only multi-folder staging inside `/tmp/filo-cache/`.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetAppContext {
    pub pid: i32,
    pub window_handle: isize,
    pub app_name: Option<String>,
    pub bundle_id: Option<String>,
    pub is_file_dialog: bool,
    pub dialog_title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffOutcome {
    pub action: String,
    pub count: usize,
    pub target_app: Option<String>,
    pub is_file_dialog: bool,
    pub staged_dir: Option<String>,
    pub needs_accessibility: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogInjectionTarget {
    SingleFile(PathBuf),
    StagedBatch { dir: PathBuf, count: usize },
}

/// Heuristic check for localized / standard Open & Upload modal titles.
pub fn looks_like_file_dialog_title(title: &str) -> bool {
    let lower = title.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    exact_matches_or_prefixes(&lower)
}

fn exact_matches_or_prefixes(lower: &str) -> bool {
    if matches!(
        lower,
        "open"
            | "open file"
            | "open files"
            | "choose"
            | "choose file"
            | "choose files"
            | "upload"
            | "attach"
            | "select file"
            | "select files"
    ) {
        return true;
    }
    let keywords = [
        "choose file",
        "choose a file",
        "select file",
        "select a file",
        "select files",
        "file upload",
        "upload file",
        "attach file",
        "open file",
    ];
    keywords.iter().any(|kw| lower.contains(kw))
}

fn prune_stale_batch_dirs(cache_root: &Path) {
    let Ok(entries) = fs::read_dir(cache_root) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("batch-") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if let Ok(modified) = meta.modified() {
            if now.duration_since(modified).unwrap_or_default() > Duration::from_secs(3600) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Stage read-only copies/hardlinks of files coming from distinct folders inside `/tmp/filo-cache/`
/// so multi-folder selections can be chosen in a single file picker dialog without touching originals.
pub fn stage_multi_folder_batch_in(
    cache_root: &Path,
    paths: &[PathBuf],
) -> Result<PathBuf, String> {
    if paths.is_empty() {
        return Err("no files selected to stage".to_string());
    }
    fs::create_dir_all(cache_root).map_err(|e| e.to_string())?;
    prune_stale_batch_dirs(cache_root);

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let batch_dir = cache_root.join(format!("batch-{ts}"));
    fs::create_dir_all(&batch_dir).map_err(|e| e.to_string())?;

    let mut used_names = BTreeSet::new();
    for src in paths {
        if !src.exists() {
            return Err(format!("file does not exist: {}", src.display()));
        }
        let base_name = src
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let mut candidate = base_name.clone();
        let mut suffix = 2usize;
        while !used_names.insert(candidate.clone()) {
            candidate = match Path::new(&base_name).file_stem().and_then(|s| s.to_str()) {
                Some(stem) => match Path::new(&base_name).extension().and_then(|e| e.to_str()) {
                    Some(ext) => format!("{stem}_{suffix}.{ext}"),
                    None => format!("{stem}_{suffix}"),
                },
                None => format!("{base_name}_{suffix}"),
            };
            suffix += 1;
        }
        let dst = batch_dir.join(candidate);
        // Strictly read-only handling: try hard link first, else read via File::open copy.
        if fs::hard_link(src, &dst).is_err() {
            let mut reader = File::open(src).map_err(|e| e.to_string())?;
            let mut writer = File::create(&dst).map_err(|e| e.to_string())?;
            std::io::copy(&mut reader, &mut writer).map_err(|e| e.to_string())?;
        }
    }

    Ok(batch_dir)
}

pub fn resolve_dialog_injection_target(paths: &[PathBuf]) -> Result<DialogInjectionTarget, String> {
    if paths.is_empty() {
        return Err("no files selected".to_string());
    }
    if paths.len() == 1 {
        let abs = fs::canonicalize(&paths[0]).unwrap_or_else(|_| paths[0].clone());
        return Ok(DialogInjectionTarget::SingleFile(abs));
    }

    // Always isolate multi-file selections in an exclusive batch directory so Cmd+A / Ctrl+A
    // never selects unrelated sibling files inside shared folders like Downloads or Desktop.
    let batch_dir = stage_multi_folder_batch_in(&filo_core::default_cache_dir(), paths)?;
    Ok(DialogInjectionTarget::StagedBatch {
        dir: batch_dir,
        count: paths.len(),
    })
}

#[cfg(target_os = "macos")]
mod macos_handoff {
    use super::*;
    use crate::macos_native::{copy_files_to_pasteboard, open_privacy_settings};
    use std::ffi::c_void;
    use std::thread;

    use objc2_app_kit::{
        NSApplicationActivationOptions, NSPasteboard, NSRunningApplication, NSWorkspace,
    };
    use objc2_foundation::NSString;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
        fn AXUIElementCreateApplication(pid: i32) -> *mut c_void;
        fn AXUIElementCopyAttributeValue(
            element: *mut c_void,
            attribute: *const c_void,
            value: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFBooleanTrue: *const c_void;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        fn CFRelease(cf: *const c_void);
        fn CFStringCreateWithBytes(
            alloc: *const c_void,
            bytes: *const u8,
            num_bytes: isize,
            encoding: u32,
            is_external: u8,
        ) -> *const c_void;
        fn CFStringGetCString(
            the_string: *const c_void,
            buffer: *mut i8,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceCreate(state_id: u32) -> *mut c_void;
        fn CGEventCreateKeyboardEvent(
            source: *mut c_void,
            virtual_key: u16,
            key_down: bool,
        ) -> *mut c_void;
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CGEventPost(tap: u32, event: *mut c_void);
    }

    const KCF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const KCG_HID_EVENT_TAP: u32 = 0;
    const KCG_EVENT_SOURCE_HID_SYSTEM_STATE: u32 = 1;
    const KCG_EVENT_FLAG_COMMAND: u64 = 1 << 20;
    const KCG_EVENT_FLAG_SHIFT: u64 = 1 << 17;

    const KVK_ANSI_A: u16 = 0x00;
    const KVK_ANSI_G: u16 = 0x05;
    const KVK_ANSI_V: u16 = 0x09;
    const KVK_RETURN: u16 = 0x24;

    unsafe fn cf_string(s: &str) -> *const c_void {
        CFStringCreateWithBytes(
            std::ptr::null(),
            s.as_ptr(),
            s.len() as isize,
            KCF_STRING_ENCODING_UTF8,
            0,
        )
    }

    unsafe fn read_ax_string(elem: *mut c_void, attr_name: &str) -> Option<String> {
        let attr = cf_string(attr_name);
        if attr.is_null() {
            return None;
        }
        let mut val: *mut c_void = std::ptr::null_mut();
        let err = AXUIElementCopyAttributeValue(elem, attr, &mut val);
        CFRelease(attr);
        if err != 0 || val.is_null() {
            return None;
        }
        let mut buf = vec![0i8; 512];
        let ok = CFStringGetCString(
            val,
            buf.as_mut_ptr(),
            buf.len() as isize,
            KCF_STRING_ENCODING_UTF8,
        );
        CFRelease(val);
        if ok == 0 {
            return None;
        }
        let cstr = std::ffi::CStr::from_ptr(buf.as_ptr());
        Some(cstr.to_string_lossy().into_owned())
    }

    pub fn has_accessibility_permission() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    pub fn request_accessibility_permission() -> bool {
        unsafe {
            if AXIsProcessTrusted() {
                return true;
            }
            let key = cf_string("AXTrustedCheckOptionPrompt");
            if !key.is_null() {
                let keys = [key];
                let values = [kCFBooleanTrue];
                let dict = CFDictionaryCreate(
                    std::ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    1,
                    &kCFTypeDictionaryKeyCallBacks as *const _,
                    &kCFTypeDictionaryValueCallBacks as *const _,
                );
                if !dict.is_null() {
                    let trusted = AXIsProcessTrustedWithOptions(dict);
                    CFRelease(dict);
                    CFRelease(key);
                    if trusted {
                        return true;
                    }
                } else {
                    CFRelease(key);
                }
            }
            let _ = open_privacy_settings("accessibility");
            AXIsProcessTrusted()
        }
    }

    fn inspect_ax_dialog(pid: i32) -> (bool, Option<String>) {
        if !has_accessibility_permission() || pid <= 0 {
            return (false, None);
        }
        unsafe {
            let app_elem = AXUIElementCreateApplication(pid);
            if app_elem.is_null() {
                return (false, None);
            }
            let win_attr = cf_string("AXFocusedWindow");
            if win_attr.is_null() {
                CFRelease(app_elem);
                return (false, None);
            }
            let mut win_val: *mut c_void = std::ptr::null_mut();
            let err = AXUIElementCopyAttributeValue(app_elem, win_attr, &mut win_val);
            CFRelease(win_attr);
            CFRelease(app_elem);
            if err != 0 || win_val.is_null() {
                return (false, None);
            }

            let role = read_ax_string(win_val, "AXRole").unwrap_or_default();
            let subrole = read_ax_string(win_val, "AXSubrole").unwrap_or_default();
            let title = read_ax_string(win_val, "AXTitle");
            CFRelease(win_val);

            let title_str = title.as_deref().unwrap_or("");
            let is_modal_container =
                role == "AXSheet" || subrole == "AXDialog" || subrole == "AXSystemDialog";
            let is_dialog = looks_like_file_dialog_title(title_str)
                || (is_modal_container && looks_like_file_dialog_title(title_str));
            (is_dialog, title)
        }
    }

    pub fn capture_frontmost_target() -> Option<TargetAppContext> {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication()?;
        let pid = app.processIdentifier();
        if pid <= 0 || pid == std::process::id() as i32 {
            return None;
        }
        let app_name = app.localizedName().map(|s| s.to_string());
        let bundle_id = app.bundleIdentifier().map(|s| s.to_string());
        let (is_file_dialog, dialog_title) = inspect_ax_dialog(pid);
        Some(TargetAppContext {
            pid,
            window_handle: 0,
            app_name,
            bundle_id,
            is_file_dialog,
            dialog_title,
        })
    }

    pub fn restore_target_focus(ctx: Option<&TargetAppContext>) {
        let Some(target) = ctx else {
            return;
        };
        if target.pid <= 0 || target.pid == std::process::id() as i32 {
            return;
        }
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(target.pid)
        {
            #[allow(deprecated)]
            let _ =
                app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
        }
    }

    fn send_key(virtual_key: u16, flags: u64) {
        unsafe {
            let source = CGEventSourceCreate(KCG_EVENT_SOURCE_HID_SYSTEM_STATE);
            let down = CGEventCreateKeyboardEvent(source, virtual_key, true);
            if !down.is_null() {
                if flags != 0 {
                    CGEventSetFlags(down, flags);
                }
                CGEventPost(KCG_HID_EVENT_TAP, down);
                CFRelease(down);
            }
            let up = CGEventCreateKeyboardEvent(source, virtual_key, false);
            if !up.is_null() {
                if flags != 0 {
                    CGEventSetFlags(up, flags);
                }
                CGEventPost(KCG_HID_EVENT_TAP, up);
                CFRelease(up);
            }
            if !source.is_null() {
                CFRelease(source);
            }
        }
    }

    fn copy_plain_text_to_pasteboard(text: &str) -> Result<(), String> {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        let ns = NSString::from_str(text);
        let ok = pb.setString_forType(&ns, &NSString::from_str("public.utf8-plain-text"));
        if !ok {
            return Err("failed to write text path to pasteboard".to_string());
        }
        Ok(())
    }

    pub fn dispatch_handoff_keys(
        paths: &[PathBuf],
        target: Option<&TargetAppContext>,
        mode: &str,
        staged_target: Option<&DialogInjectionTarget>,
    ) -> Result<&'static str, String> {
        restore_target_focus(target);
        thread::sleep(Duration::from_millis(75));

        if mode == "dialog_inject" {
            if let Some(dt) = staged_target {
                let (goto_path, select_all_after) = match dt {
                    DialogInjectionTarget::SingleFile(p) => {
                        (p.to_string_lossy().to_string(), false)
                    }
                    DialogInjectionTarget::StagedBatch { dir, .. } => {
                        (dir.to_string_lossy().to_string(), true)
                    }
                };
                if copy_plain_text_to_pasteboard(&goto_path).is_ok() {
                    send_key(KVK_ANSI_G, KCG_EVENT_FLAG_COMMAND | KCG_EVENT_FLAG_SHIFT);
                    thread::sleep(Duration::from_millis(130));
                    send_key(KVK_ANSI_V, KCG_EVENT_FLAG_COMMAND);
                    thread::sleep(Duration::from_millis(55));
                    send_key(KVK_RETURN, 0);
                    thread::sleep(Duration::from_millis(110));
                    if select_all_after {
                        send_key(KVK_ANSI_A, KCG_EVENT_FLAG_COMMAND);
                        thread::sleep(Duration::from_millis(45));
                    }
                    // Restore actual file URLs onto generalPasteboard so Cmd+V keeps working too.
                    let _ = copy_files_to_pasteboard(paths);
                    return Ok("injected");
                }
            }
        }

        send_key(KVK_ANSI_V, KCG_EVENT_FLAG_COMMAND);
        Ok("pasted")
    }
}

#[cfg(target_os = "windows")]
mod windows_handoff {
    use super::*;
    use std::thread;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL,
        VK_RETURN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, EnumChildWindows, FindWindowExW, GetClassNameW,
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, SendMessageW,
        SetForegroundWindow, ASFW_ANY, WM_SETTEXT,
    };

    pub fn has_accessibility_permission() -> bool {
        true
    }

    pub fn request_accessibility_permission() -> bool {
        true
    }

    pub fn capture_frontmost_target() -> Option<TargetAppContext> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 || pid == std::process::id() {
                return None;
            }
            let mut cls_buf = [0u16; 128];
            let cls_len = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
            let cls_name = String::from_utf16_lossy(&cls_buf[..cls_len.max(0) as usize]);

            let mut title_buf = [0u16; 256];
            let title_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
            let title = String::from_utf16_lossy(&title_buf[..title_len.max(0) as usize]);

            let is_file_dialog =
                cls_name == "#32770" && (title.is_empty() || looks_like_file_dialog_title(&title));

            let proc_app = crate::screen_context::windows_process_name(pid);
            Some(TargetAppContext {
                pid: pid as i32,
                window_handle: hwnd as isize,
                app_name: proc_app.or_else(|| {
                    if title.is_empty() {
                        None
                    } else {
                        Some(title.clone())
                    }
                }),
                bundle_id: None,
                is_file_dialog,
                dialog_title: if title.is_empty() { None } else { Some(title) },
            })
        }
    }

    pub fn restore_target_focus(ctx: Option<&TargetAppContext>) {
        let Some(target) = ctx else {
            return;
        };
        if target.window_handle != 0 {
            unsafe {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetForegroundWindow(target.window_handle as HWND);
            }
        }
    }

    fn send_key_combo(ctrl: bool, vk: u16) {
        let mut inputs: Vec<INPUT> = Vec::with_capacity(4);
        let mk = |key: u16, flags: u32| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        if ctrl {
            inputs.push(mk(VK_CONTROL, 0));
        }
        inputs.push(mk(vk, 0));
        inputs.push(mk(vk, KEYEVENTF_KEYUP));
        if ctrl {
            inputs.push(mk(VK_CONTROL, KEYEVENTF_KEYUP));
        }
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe extern "system" fn enum_edit_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut cls = [0u16; 32];
        let len = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
        if len > 0 && String::from_utf16_lossy(&cls[..len as usize]) == "Edit" {
            let slot = &mut *(lparam as *mut HWND);
            *slot = hwnd;
            return 0;
        }
        1
    }

    pub fn dispatch_handoff_keys(
        paths: &[PathBuf],
        target: Option<&TargetAppContext>,
        mode: &str,
        staged_target: Option<&DialogInjectionTarget>,
    ) -> Result<&'static str, String> {
        restore_target_focus(target);
        thread::sleep(Duration::from_millis(75));

        if mode == "dialog_inject" {
            if let Some(t) = target {
                if t.window_handle != 0 {
                    let dlg = t.window_handle as HWND;
                    unsafe {
                        let combo_ex = FindWindowExW(
                            dlg,
                            std::ptr::null_mut(),
                            to_wide("ComboBoxEx32").as_ptr(),
                            std::ptr::null(),
                        );
                        let combo = if !combo_ex.is_null() {
                            FindWindowExW(
                                combo_ex,
                                std::ptr::null_mut(),
                                to_wide("ComboBox").as_ptr(),
                                std::ptr::null(),
                            )
                        } else {
                            std::ptr::null_mut()
                        };
                        let edit = if !combo.is_null() {
                            FindWindowExW(
                                combo,
                                std::ptr::null_mut(),
                                to_wide("Edit").as_ptr(),
                                std::ptr::null(),
                            )
                        } else {
                            FindWindowExW(
                                dlg,
                                std::ptr::null_mut(),
                                to_wide("Edit").as_ptr(),
                                std::ptr::null(),
                            )
                        };
                        let edit = if !edit.is_null() {
                            edit
                        } else {
                            let mut nested: HWND = std::ptr::null_mut();
                            EnumChildWindows(
                                dlg,
                                Some(enum_edit_proc),
                                &mut nested as *mut HWND as LPARAM,
                            );
                            nested
                        };
                        if !edit.is_null() {
                            let joined = match staged_target {
                                Some(DialogInjectionTarget::StagedBatch { dir, .. }) => {
                                    fs::canonicalize(dir)
                                        .unwrap_or_else(|_| dir.clone())
                                        .to_string_lossy()
                                        .into_owned()
                                }
                                Some(DialogInjectionTarget::SingleFile(p)) => fs::canonicalize(p)
                                    .unwrap_or_else(|_| p.clone())
                                    .to_string_lossy()
                                    .into_owned(),
                                None if paths.len() == 1 => fs::canonicalize(&paths[0])
                                    .unwrap_or_else(|_| paths[0].clone())
                                    .to_string_lossy()
                                    .into_owned(),
                                None => paths
                                    .iter()
                                    .map(|p| {
                                        let s = fs::canonicalize(p)
                                            .unwrap_or_else(|_| p.clone())
                                            .to_string_lossy()
                                            .into_owned();
                                        format!("\"{}\"", s.strip_prefix(r"\\?\").unwrap_or(&s))
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" "),
                            };
                            let cleaned = joined.strip_prefix(r"\\?\").unwrap_or(&joined);
                            let wide = to_wide(cleaned);
                            SendMessageW(edit, WM_SETTEXT, 0, wide.as_ptr() as isize);
                            thread::sleep(Duration::from_millis(50));
                            send_key_combo(false, VK_RETURN);
                            return Ok("injected");
                        }
                    }
                }
            }
        }

        send_key_combo(true, b'V' as u16);
        Ok("pasted")
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod linux_handoff {
    use super::*;
    use crate::macos_native::copy_files_to_pasteboard;
    use std::process::Command;

    fn command_exists(bin: &str) -> bool {
        if let Some(paths) = std::env::var_os("PATH") {
            return std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file());
        }
        false
    }

    pub fn has_accessibility_permission() -> bool {
        let has_x11 = std::env::var_os("DISPLAY").is_some();
        let on_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        has_x11 && !on_wayland && command_exists("xdotool")
    }

    pub fn request_accessibility_permission() -> bool {
        has_accessibility_permission()
    }

    pub fn capture_frontmost_target() -> Option<TargetAppContext> {
        let wid_out = Command::new("xdotool")
            .arg("getactivewindow")
            .output()
            .ok()?;
        if !wid_out.status.success() {
            return None;
        }
        let wid_str = String::from_utf8_lossy(&wid_out.stdout).trim().to_string();
        let window_handle = wid_str.parse::<isize>().unwrap_or(0);
        let name_out = Command::new("xdotool")
            .args(["getwindowname", &wid_str])
            .output()
            .ok();
        let title = name_out
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        let is_file_dialog = looks_like_file_dialog_title(&title);
        Some(TargetAppContext {
            pid: 0,
            window_handle,
            app_name: if title.is_empty() {
                None
            } else {
                Some(title.clone())
            },
            bundle_id: None,
            is_file_dialog,
            dialog_title: if title.is_empty() { None } else { Some(title) },
        })
    }

    pub fn restore_target_focus(ctx: Option<&TargetAppContext>) {
        let Some(target) = ctx else {
            return;
        };
        if target.window_handle > 0 {
            let wid = target.window_handle.to_string();
            let _ = Command::new("xdotool")
                .args(["windowactivate", "--sync", &wid])
                .output();
        }
    }

    fn copy_plain_text_linux(text: &str) -> bool {
        use std::io::Write;
        use std::process::Stdio;
        if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return true;
            }
        }
        if let Ok(mut child) = Command::new("xclip")
            .args(["-selection", "clipboard"])
            .stdin(Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().is_ok_and(|s| s.success()) {
                return true;
            }
        }
        false
    }

    pub fn dispatch_handoff_keys(
        paths: &[PathBuf],
        _target: Option<&TargetAppContext>,
        mode: &str,
        staged_target: Option<&DialogInjectionTarget>,
    ) -> Result<&'static str, String> {
        use std::thread;
        if mode == "dialog_inject" {
            if let Some(dt) = staged_target {
                let (goto_path, select_all_after) = match dt {
                    DialogInjectionTarget::SingleFile(p) => {
                        (p.to_string_lossy().to_string(), false)
                    }
                    DialogInjectionTarget::StagedBatch { dir, .. } => {
                        (dir.to_string_lossy().to_string(), true)
                    }
                };
                if copy_plain_text_linux(&goto_path) {
                    let _ = Command::new("xdotool").args(["key", "ctrl+l"]).status();
                    thread::sleep(Duration::from_millis(110));
                    let _ = Command::new("xdotool").args(["key", "ctrl+v"]).status();
                    thread::sleep(Duration::from_millis(55));
                    let _ = Command::new("xdotool").args(["key", "Return"]).status();
                    thread::sleep(Duration::from_millis(100));
                    if select_all_after {
                        let _ = Command::new("xdotool").args(["key", "ctrl+a"]).status();
                        thread::sleep(Duration::from_millis(45));
                    }
                    let _ = copy_files_to_pasteboard(paths);
                    return Ok("injected");
                }
            }
        }

        if Command::new("xdotool")
            .args(["key", "ctrl+v"])
            .status()
            .is_ok_and(|s| s.success())
        {
            return Ok("pasted");
        }
        if Command::new("wtype")
            .args(["-M", "ctrl", "v", "-m", "ctrl"])
            .status()
            .is_ok_and(|s| s.success())
        {
            return Ok("pasted");
        }
        Ok("copied")
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use linux_handoff as imp;
#[cfg(target_os = "macos")]
use macos_handoff as imp;
#[cfg(target_os = "windows")]
use windows_handoff as imp;

pub fn has_accessibility_permission() -> bool {
    imp::has_accessibility_permission()
}

pub fn request_accessibility_permission() -> bool {
    imp::request_accessibility_permission()
}

pub fn capture_frontmost_target() -> Option<TargetAppContext> {
    imp::capture_frontmost_target()
}

pub fn restore_target_focus(ctx: Option<&TargetAppContext>) {
    imp::restore_target_focus(ctx)
}

/// Verify the user's active target window did not silently switch since wake time
/// before dispatching automated `Cmd+V` / `Ctrl+V` handoff.
pub fn verify_target_unchanged(expected: Option<&TargetAppContext>) -> Result<(), String> {
    let Some(exp) = expected else {
        return Ok(());
    };
    let Some(current) = capture_frontmost_target() else {
        return Ok(());
    };
    let same_pid = current.pid == exp.pid;
    let same_hwnd = exp.window_handle == 0
        || current.window_handle == 0
        || current.window_handle == exp.window_handle;
    if !same_pid || !same_hwnd {
        let switched = current
            .app_name
            .unwrap_or_else(|| "another window".to_string());
        return Err(switched);
    }
    Ok(())
}

/// Execute Track A focus-restore & optional key injection after overlay dismissal (non-blocking).
pub fn execute_post_hide_handoff(
    paths: &[PathBuf],
    target: Option<&TargetAppContext>,
    requested_mode: &str,
    allow_key_injection: bool,
    staged_target: Option<&DialogInjectionTarget>,
) -> Result<String, String> {
    if requested_mode == "copy" || !allow_key_injection || !has_accessibility_permission() {
        restore_target_focus(target);
        return Ok("copied".to_string());
    }
    let action = imp::dispatch_handoff_keys(paths, target, requested_mode, staged_target)?;
    Ok(action.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_standard_open_and_upload_dialog_titles() {
        assert!(looks_like_file_dialog_title("Open"));
        assert!(looks_like_file_dialog_title("Choose File to Upload"));
        assert!(looks_like_file_dialog_title("Select Files"));
        assert!(!looks_like_file_dialog_title("Inbox — Gmail"));
        assert!(!looks_like_file_dialog_title("Filo Preferences"));
    }

    #[test]
    fn stages_multi_folder_selection_read_only_without_mutating_originals() {
        let base = std::env::temp_dir().join(format!(
            "filo-phase3-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let dir_a = base.join("a");
        let dir_b = base.join("b");
        let cache = base.join("cache");
        fs::create_dir_all(&dir_a).unwrap();
        fs::create_dir_all(&dir_b).unwrap();

        let f1 = dir_a.join("invoice.pdf");
        let f2 = dir_b.join("invoice.pdf");
        fs::write(&f1, b"alpha invoice").unwrap();
        fs::write(&f2, b"beta invoice").unwrap();

        let staged = stage_multi_folder_batch_in(&cache, &[f1.clone(), f2.clone()]).unwrap();
        assert!(staged.exists());
        assert_eq!(
            fs::read(staged.join("invoice.pdf")).unwrap(),
            b"alpha invoice"
        );
        assert_eq!(
            fs::read(staged.join("invoice_2.pdf")).unwrap(),
            b"beta invoice"
        );
        assert_eq!(fs::read(&f1).unwrap(), b"alpha invoice");
        assert_eq!(fs::read(&f2).unwrap(), b"beta invoice");

        // Same-folder multi-file picks with sibling secrets must also stage exclusively (never SameFolder).
        let picked_1 = dir_a.join("pick1.pdf");
        let picked_2 = dir_a.join("pick2.pdf");
        let sibling_secret = dir_a.join("private_passwords.pdf");
        fs::write(&picked_1, b"p1").unwrap();
        fs::write(&picked_2, b"p2").unwrap();
        fs::write(&sibling_secret, b"secret").unwrap();
        let target = resolve_dialog_injection_target(&[picked_1, picked_2]).unwrap();
        match target {
            DialogInjectionTarget::StagedBatch { dir, count } => {
                assert_eq!(count, 2);
                assert!(dir.join("pick1.pdf").exists());
                assert!(dir.join("pick2.pdf").exists());
                assert!(!dir.join("private_passwords.pdf").exists());
                let _ = fs::remove_dir_all(&dir);
            }
            DialogInjectionTarget::SingleFile(_) => panic!("expected isolated StagedBatch"),
        }

        let _ = fs::remove_dir_all(&base);
    }
}
