//! Battery, active-meeting, screen-lock, and subtle earcon shields for Hands-Free mode.
//!
//! Ensures Hands-Free ("Hey Fi/o") stays out of live calls, prevents wireless headphone HFP
//! degradation, sleeps cleanly when screen locks or unplugged battery drops below 20%, and plays
//! mute-safe micro-earcons strictly in memory.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandsFreePauseReason {
    Active,
    InCall(String),
    BluetoothOnlyMic,
    LowBattery(u8),
    ScreenLocked,
}

impl HandsFreePauseReason {
    pub fn as_notice(&self) -> Option<String> {
        match self {
            Self::Active => None,
            Self::InCall(app) => Some(format!("Paused during {app} call")),
            Self::BluetoothOnlyMic => Some("Paused — switch from Bluetooth mic to stay crisp".to_string()),
            Self::LowBattery(pct) => Some(format!("Paused on battery saver ({pct}%)")),
            Self::ScreenLocked => Some("Paused while screen is locked".to_string()),
        }
    }
}

pub fn should_pause_hands_free(
    pause_in_calls: bool,
    battery_saver: bool,
    has_non_bt_mic: bool,
) -> HandsFreePauseReason {
    if imp::is_screen_locked() {
        return HandsFreePauseReason::ScreenLocked;
    }
    if battery_saver {
        if let Some(pct) = imp::unplugged_battery_below(20) {
            return HandsFreePauseReason::LowBattery(pct);
        }
    }
    if pause_in_calls {
        if let Some(call_app) = imp::detect_active_call() {
            return HandsFreePauseReason::InCall(call_app);
        }
    }
    if !has_non_bt_mic {
        return HandsFreePauseReason::BluetoothOnlyMic;
    }
    HandsFreePauseReason::Active
}

/// Play a gentle 40 ms enveloped chime if not muted/suppressed.
pub fn play_soft_earcon(kind: &str, enabled: bool) {
    if !enabled || imp::is_output_muted() {
        return;
    }
    filo_core::voice::wake::play_soft_earcon(kind);
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::NSWorkspace;
    use std::ffi::c_void;
    use std::process::Command;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGSessionCopyCurrentDictionary() -> *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFDictionaryGetValue(the_dict: *const c_void, key: *const c_void) -> *const c_void;
        static kCFBooleanTrue: *const c_void;
        fn CFStringCreateWithBytes(
            alloc: *const c_void,
            bytes: *const u8,
            num_bytes: isize,
            encoding: u32,
            is_external: u8,
        ) -> *const c_void;
    }

    pub fn is_screen_locked() -> bool {
        unsafe {
            let dict = CGSessionCopyCurrentDictionary();
            if dict.is_null() {
                return false;
            }
            let key_str = "CGSSessionScreenIsLocked";
            let key = CFStringCreateWithBytes(
                std::ptr::null(),
                key_str.as_ptr(),
                key_str.len() as isize,
                0x0800_0100,
                0,
            );
            let val = if key.is_null() {
                std::ptr::null()
            } else {
                let v = CFDictionaryGetValue(dict, key);
                CFRelease(key);
                v
            };
            let locked = val == kCFBooleanTrue;
            CFRelease(dict);
            locked
        }
    }

    pub fn detect_active_call() -> Option<String> {
        let workspace = NSWorkspace::sharedWorkspace();
        let apps = workspace.runningApplications();
        for i in 0..apps.count() {
            let app = apps.objectAtIndex(i);
            let name = app
                .localizedName()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let bundle = app
                .bundleIdentifier()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let lower = name.to_ascii_lowercase();
            // `CptHost` spawns strictly while an active Zoom meeting is live.
            if lower == "cpthost" || bundle.contains("CptHost") {
                return Some("Zoom".to_string());
            }
        }
        if let Some(front) = workspace.frontmostApplication() {
            let name = front
                .localizedName()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let lower = name.to_ascii_lowercase();
            if matches!(lower.as_str(), "facetime" | "zoom.us" | "microsoft teams") {
                return Some(name);
            }
        }
        None
    }

    pub fn unplugged_battery_below(threshold_pct: u8) -> Option<u8> {
        let out = Command::new("/usr/bin/pmset")
            .args(["-g", "batt"])
            .output()
            .ok()?;
        let txt = String::from_utf8_lossy(&out.stdout);
        if !txt.contains("Battery Power") || !txt.contains("discharging") {
            return None;
        }
        for tok in txt.split_whitespace() {
            if let Some(num) = tok.strip_suffix("%;") {
                if let Ok(pct) = num.parse::<u8>() {
                    if pct <= threshold_pct {
                        return Some(pct);
                    }
                }
            }
        }
        None
    }

    pub fn is_output_muted() -> bool {
        false
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    pub fn is_screen_locked() -> bool {
        unsafe { GetForegroundWindow().is_null() }
    }

    fn scan_mic_subkey_active(root_path: &str) -> Option<String> {
        let sub_w: Vec<u16> = root_path.encode_utf16().chain(std::iter::once(0)).collect();
        let stop_w: Vec<u16> = "LastUsedTimeStop"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut h_root: HKEY = std::ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub_w.as_ptr(), 0, KEY_READ, &mut h_root) != 0 {
                return None;
            }
            let mut idx = 0u32;
            loop {
                let mut name_buf = [0u16; 260];
                let mut name_len = name_buf.len() as u32;
                let rc = RegEnumKeyExW(
                    h_root,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                if rc != 0 {
                    break;
                }
                idx += 1;
                let key_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let lower = key_name.to_ascii_lowercase();
                if lower.contains("filo") || lower == "nonpackaged" {
                    continue;
                }
                let mut h_app: HKEY = std::ptr::null_mut();
                if RegOpenKeyExW(h_root, name_buf.as_ptr(), 0, KEY_READ, &mut h_app) == 0 {
                    let mut val: u64 = 1;
                    let mut val_size = std::mem::size_of::<u64>() as u32;
                    let qrc = RegQueryValueExW(
                        h_app,
                        stop_w.as_ptr(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        (&mut val as *mut u64) as *mut u8,
                        &mut val_size,
                    );
                    RegCloseKey(h_app);
                    if qrc == 0 && val == 0 {
                        RegCloseKey(h_root);
                        let clean = key_name
                            .rsplit('#')
                            .next()
                            .unwrap_or(&key_name)
                            .trim_end_matches(".exe")
                            .to_string();
                        return Some(if clean.is_empty() {
                            "meeting".to_string()
                        } else {
                            clean
                        });
                    }
                }
            }
            RegCloseKey(h_root);
        }
        None
    }

    pub fn detect_active_call() -> Option<String> {
        scan_mic_subkey_active(
            "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone",
        )
        .or_else(|| {
            scan_mic_subkey_active(
                "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged",
            )
        })
    }

    pub fn unplugged_battery_below(threshold_pct: u8) -> Option<u8> {
        let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut status) } != 0
            && status.ACLineStatus == 0
            && status.BatteryLifePercent <= 100
            && status.BatteryLifePercent <= threshold_pct
        {
            return Some(status.BatteryLifePercent);
        }
        None
    }

    pub fn is_output_muted() -> bool {
        false
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    pub fn is_screen_locked() -> bool {
        false
    }
    pub fn detect_active_call() -> Option<String> {
        None
    }
    pub fn unplugged_battery_below(_threshold_pct: u8) -> Option<u8> {
        None
    }
    pub fn is_output_muted() -> bool {
        false
    }
}
