//! Zero-bloat, strictly ephemeral in-RAM screen context reader across macOS & Windows.
//!
//! Reads Levels 1–2 (`Window Title + App/Process + AXDocument + Focused Field / Selected Text`)
//! using native Accessibility/Win32 APIs without capturing screenshots or persisting any screen
//! text to disk, and short-circuits immediately on sensitive apps or private/incognito windows.

use filo_core::search::context::{build_screen_context_snapshot, ScreenContextSnapshot};

use crate::handoff::TargetAppContext;

/// Capture a bounded, privacy-filtered snapshot of what is on the active foreground window.
pub fn capture_screen_context(
    target: Option<&TargetAppContext>,
    enabled: bool,
    blocked_apps: &[String],
) -> Option<ScreenContextSnapshot> {
    if !enabled {
        return None;
    }
    let snap = imp::capture_raw(target, blocked_apps);
    if snap.app_name.is_none()
        && snap.window_title.is_none()
        && snap.document_hint.is_none()
        && snap.focused_excerpt.is_none()
        && snap.suppressed_reason.is_none()
    {
        return None;
    }
    Some(snap)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::ffi::c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn AXIsProcessTrusted() -> bool;
        fn AXUIElementCreateApplication(pid: i32) -> *mut c_void;
        fn AXUIElementCopyAttributeValue(
            element: *mut c_void,
            attribute: *const c_void,
            value: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFGetTypeID(cf: *const c_void) -> usize;
        fn CFStringGetTypeID() -> usize;
        fn CFArrayGetTypeID() -> usize;
        fn CFArrayGetCount(the_array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(the_array: *const c_void, idx: isize) -> *const c_void;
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
    }

    const KCF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

    unsafe fn cf_string(s: &str) -> *const c_void {
        CFStringCreateWithBytes(
            std::ptr::null(),
            s.as_ptr(),
            s.len() as isize,
            KCF_STRING_ENCODING_UTF8,
            0,
        )
    }

    unsafe fn read_ax_attr_raw(elem: *mut c_void, attr_name: &str) -> *mut c_void {
        let attr = cf_string(attr_name);
        if attr.is_null() {
            return std::ptr::null_mut();
        }
        let mut val: *mut c_void = std::ptr::null_mut();
        let err = AXUIElementCopyAttributeValue(elem, attr, &mut val);
        CFRelease(attr);
        if err != 0 || val.is_null() {
            std::ptr::null_mut()
        } else {
            val
        }
    }

    unsafe fn read_ax_string(elem: *mut c_void, attr_name: &str) -> Option<String> {
        let val = read_ax_attr_raw(elem, attr_name);
        if val.is_null() {
            return None;
        }
        if CFGetTypeID(val) != CFStringGetTypeID() {
            CFRelease(val);
            return None;
        }
        let mut buf = vec![0i8; 4096];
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
        let text = std::ffi::CStr::from_ptr(buf.as_ptr())
            .to_string_lossy()
            .trim()
            .to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    unsafe fn collect_ax_static_texts(
        elem: *mut c_void,
        depth: usize,
        budget_nodes: &mut usize,
        out: &mut Vec<String>,
    ) {
        if *budget_nodes == 0 || depth > 4 || out.len() >= 10 {
            return;
        }
        *budget_nodes -= 1;

        if let Some(role) = read_ax_string(elem, "AXRole") {
            if matches!(
                role.as_str(),
                "AXStaticText" | "AXTextField" | "AXTextArea" | "AXHeading"
            ) {
                if let Some(txt) =
                    read_ax_string(elem, "AXValue").or_else(|| read_ax_string(elem, "AXTitle"))
                {
                    let clean: String = txt.chars().take(240).collect();
                    if clean.len() >= 3 && !out.contains(&clean) {
                        out.push(clean);
                    }
                }
            }
        }

        let children = read_ax_attr_raw(elem, "AXChildren");
        if children.is_null() {
            return;
        }
        if CFGetTypeID(children) == CFArrayGetTypeID() {
            let count = CFArrayGetCount(children).clamp(0, 24);
            for i in 0..count {
                if *budget_nodes == 0 || out.len() >= 10 {
                    break;
                }
                let child = CFArrayGetValueAtIndex(children, i) as *mut c_void;
                if !child.is_null() {
                    collect_ax_static_texts(child, depth + 1, budget_nodes, out);
                }
            }
        }
        CFRelease(children);
    }

    pub fn capture_raw(
        target: Option<&TargetAppContext>,
        blocked_apps: &[String],
    ) -> ScreenContextSnapshot {
        let app_name = target.and_then(|t| t.app_name.clone());
        let bundle_id = target.and_then(|t| t.bundle_id.clone());
        let mut window_title = target.and_then(|t| t.dialog_title.clone());
        let mut document_hint = None;
        let mut focused_excerpt = None;

        if let Some(t) = target {
            if t.pid > 0 && unsafe { AXIsProcessTrusted() } {
                unsafe {
                    let app_elem = AXUIElementCreateApplication(t.pid);
                    if !app_elem.is_null() {
                        let win_elem = read_ax_attr_raw(app_elem, "AXFocusedWindow");
                        if !win_elem.is_null() {
                            if let Some(title) = read_ax_string(win_elem, "AXTitle") {
                                window_title = Some(title);
                            }
                            if let Some(doc) = read_ax_string(win_elem, "AXDocument") {
                                document_hint = Some(doc);
                            }
                        }

                        // Skip deeper focused field inspection if title or document flags a sensitive context
                        let doc_sensitive = document_hint.as_deref().is_some_and(|doc_path| {
                            let fname = std::path::Path::new(doc_path)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(doc_path);
                            filo_core::guardrails::is_sensitive_path(doc_path, fname, blocked_apps)
                        });
                        if !doc_sensitive
                            && !filo_core::guardrails::is_sensitive_screen_context(
                                app_name.as_deref(),
                                bundle_id.as_deref(),
                                window_title.as_deref(),
                                blocked_apps,
                            )
                        {
                            let focus_elem = read_ax_attr_raw(app_elem, "AXFocusedUIElement");
                            if !focus_elem.is_null() {
                                let selected = read_ax_string(focus_elem, "AXSelectedText");
                                let field_val = read_ax_string(focus_elem, "AXValue");
                                let combined = match (selected, field_val) {
                                    (Some(sel), Some(val)) if sel != val => {
                                        Some(format!("{sel} {val}"))
                                    }
                                    (Some(sel), _) => Some(sel),
                                    (None, Some(val)) => Some(val),
                                    (None, None) => read_ax_string(focus_elem, "AXTitle")
                                        .or_else(|| read_ax_string(focus_elem, "AXDescription")),
                                };
                                focused_excerpt = combined.map(|s| {
                                    // Keep the tail around cursor when inside a long compose draft.
                                    let count = s.chars().count();
                                    if count > 1_500 {
                                        s.chars().skip(count - 1_500).collect()
                                    } else {
                                        s
                                    }
                                });
                                CFRelease(focus_elem);
                            }

                            let sparse = focused_excerpt.as_deref().unwrap_or("").len() < 24
                                && window_title.as_deref().unwrap_or("").len() < 16;
                            if sparse && !win_elem.is_null() {
                                let mut texts = Vec::new();
                                let mut budget = 36usize;
                                collect_ax_static_texts(win_elem, 0, &mut budget, &mut texts);
                                if !texts.is_empty() {
                                    focused_excerpt = Some(texts.join(" · "));
                                }
                            }
                        }

                        if !win_elem.is_null() {
                            CFRelease(win_elem);
                        }
                        CFRelease(app_elem);
                    }
                }
            }
        }

        let mut snap = build_screen_context_snapshot(
            app_name,
            bundle_id,
            window_title,
            document_hint,
            focused_excerpt,
            blocked_apps,
        );
        if snap.suppressed_reason.is_none() && !unsafe { AXIsProcessTrusted() } {
            snap.suppressed_reason =
                Some("Accessibility permission needed to read active window context".to_string());
        }
        snap
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetGUIThreadInfo, GetWindowTextW, GetWindowThreadProcessId, SendMessageW, GUITHREADINFO,
        WM_GETTEXT, WM_GETTEXTLENGTH,
    };

    pub(super) unsafe fn read_process_stem(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len);
        let _ = CloseHandle(proc);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(ToString::to_string)
    }

    unsafe fn read_hwnd_text(hwnd: HWND, max_chars: usize) -> Option<String> {
        if hwnd.is_null() {
            return None;
        }
        let len = SendMessageW(hwnd, WM_GETTEXTLENGTH, 0, 0);
        if len > 0 {
            let cap = (len as usize + 1).min(max_chars + 1);
            let mut buf = vec![0u16; cap];
            let copied = SendMessageW(hwnd, WM_GETTEXT, cap, buf.as_mut_ptr() as isize);
            if copied > 0 {
                let text = String::from_utf16_lossy(&buf[..copied.min(cap as isize) as usize]);
                let trimmed = text.trim().to_string();
                if !trimmed.is_empty() {
                    return Some(trimmed);
                }
            }
        }
        let mut title_buf = [0u16; 512];
        let n = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        if n > 0 {
            let s = String::from_utf16_lossy(&title_buf[..n as usize])
                .trim()
                .to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }

    pub(super) fn normalize_windows_app_name(stem: &str) -> String {
        match stem.trim().to_ascii_lowercase().as_str() {
            "code" => "Visual Studio Code".to_string(),
            "cursor" => "Cursor".to_string(),
            "windsurf" => "Windsurf".to_string(),
            "zed" => "Zed".to_string(),
            "chrome" => "Google Chrome".to_string(),
            "msedge" => "Microsoft Edge".to_string(),
            "firefox" => "Firefox".to_string(),
            "brave" => "Brave".to_string(),
            "slack" => "Slack".to_string(),
            "discord" => "Discord".to_string(),
            "ms-teams" | "teams" => "Microsoft Teams".to_string(),
            "olk" | "outlook" => "Microsoft Outlook".to_string(),
            "winword" => "Microsoft Word".to_string(),
            "excel" => "Microsoft Excel".to_string(),
            "powerpnt" => "Microsoft PowerPoint".to_string(),
            "notion" => "Notion".to_string(),
            "obsidian" => "Obsidian".to_string(),
            "windowsterminal" | "wt" => "Windows Terminal".to_string(),
            other => other.to_string(),
        }
    }

    fn read_uia_context(hwnd_raw: isize) -> (Option<String>, Option<String>) {
        use windows::core::Interface;
        use windows::Win32::Foundation::HWND as WinHwnd;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
        };
        use windows::Win32::UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
            IUIAutomationValuePattern, UIA_TextPatternId, UIA_ValuePatternId,
        };

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(uia) =
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            else {
                return (None, None);
            };
            let focused = uia.GetFocusedElement().ok();
            let win_elem = if hwnd_raw != 0 {
                uia.ElementFromHandle(WinHwnd(hwnd_raw as *mut core::ffi::c_void))
                    .ok()
            } else {
                None
            };

            let read_elem = |el: &IUIAutomationElement| -> Option<String> {
                if let Ok(text_pat) =
                    el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                {
                    if let Ok(range) = text_pat.DocumentRange() {
                        if let Ok(bstr) = range.GetText(1_500) {
                            let s = bstr.to_string().trim().to_string();
                            if !s.is_empty() {
                                return Some(s);
                            }
                        }
                    }
                }
                if let Ok(val_pat) =
                    el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                {
                    if let Ok(bstr) = val_pat.CurrentValue() {
                        let s = bstr.to_string().trim().to_string();
                        if !s.is_empty() {
                            return Some(s);
                        }
                    }
                }
                if let Ok(name_bstr) = el.CurrentName() {
                    let s = name_bstr.to_string().trim().to_string();
                    if s.len() >= 3 {
                        return Some(s);
                    }
                }
                let _ = Interface::as_raw(el);
                None
            };

            let focus_txt = focused.as_ref().and_then(read_elem);
            let win_name = win_elem
                .as_ref()
                .and_then(|el| {
                    el.CurrentName()
                        .ok()
                        .map(|b| b.to_string().trim().to_string())
                })
                .filter(|s| !s.is_empty());
            (win_name, focus_txt)
        }
    }

    pub fn capture_raw(
        target: Option<&TargetAppContext>,
        blocked_apps: &[String],
    ) -> ScreenContextSnapshot {
        let mut app_name = None;
        let mut window_title =
            target.and_then(|t| t.dialog_title.clone().or_else(|| t.app_name.clone()));
        let mut focused_excerpt = None;

        if let Some(t) = target {
            if t.pid > 0 {
                app_name = unsafe { read_process_stem(t.pid as u32) }
                    .map(|s| normalize_windows_app_name(&s));
            }
            if !filo_core::guardrails::is_sensitive_screen_context(
                app_name.as_deref(),
                None,
                window_title.as_deref(),
                blocked_apps,
            ) && t.window_handle != 0
            {
                let (uia_title, uia_focus) = read_uia_context(t.window_handle);
                if window_title.is_none() {
                    window_title = uia_title;
                }
                if uia_focus.is_some() {
                    focused_excerpt = uia_focus;
                } else {
                    let hwnd = t.window_handle as HWND;
                    unsafe {
                        let mut dummy_pid = 0u32;
                        let tid = GetWindowThreadProcessId(hwnd, &mut dummy_pid);
                        if tid != 0 {
                            let mut gui: GUITHREADINFO = std::mem::zeroed();
                            gui.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
                            if GetGUIThreadInfo(tid, &mut gui) != 0 && !gui.hwndFocus.is_null() {
                                focused_excerpt = read_hwnd_text(gui.hwndFocus, 1_500);
                            }
                        }
                    }
                }
            }
        }

        build_screen_context_snapshot(
            app_name.or_else(|| target.and_then(|t| t.app_name.clone())),
            None,
            window_title,
            None,
            focused_excerpt,
            blocked_apps,
        )
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn windows_process_name(pid: u32) -> Option<String> {
    unsafe { imp::read_process_stem(pid) }.map(|s| imp::normalize_windows_app_name(&s))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use super::*;

    pub fn capture_raw(
        target: Option<&TargetAppContext>,
        blocked_apps: &[String],
    ) -> ScreenContextSnapshot {
        let app_name = target.and_then(|t| t.app_name.clone());
        let window_title = target.and_then(|t| t.dialog_title.clone());
        build_screen_context_snapshot(app_name, None, window_title, None, None, blocked_apps)
    }
}
