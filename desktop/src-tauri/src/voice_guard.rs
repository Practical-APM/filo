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
            Self::BluetoothOnlyMic => {
                Some("Paused — switch from Bluetooth mic to stay crisp".to_string())
            }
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

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyData(
            in_object_id: u32,
            in_address: *const AudioObjectPropertyAddress,
            in_qualifier_data_size: u32,
            in_qualifier_data: *const c_void,
            io_data_size: *mut u32,
            out_data: *mut c_void,
        ) -> i32;
    }

    #[repr(C)]
    struct AudioObjectPropertyAddress {
        m_selector: u32,
        m_scope: u32,
        m_element: u32,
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
            // Detect active Zoom meetings (CptHost) even when user switched to another window.
            if lower == "cpthost" || bundle.contains("CptHost") {
                return Some("Zoom".to_string());
            }
            if matches!(
                bundle.as_str(),
                "com.apple.FaceTime" | "com.microsoft.teams2" | "com.cisco.webexmeetingsapp"
            ) && (app.isActive() || lower.contains("teams") || lower.contains("webex"))
            {
                return Some(name);
            }
        }
        if let Some(front) = workspace.frontmostApplication() {
            let name = front
                .localizedName()
                .map(|s| s.to_string())
                .unwrap_or_default();
            let lower = name.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "facetime" | "zoom.us" | "microsoft teams" | "discord" | "slack"
            ) {
                return Some(name);
            }
        }
        None
    }

    pub fn unplugged_battery_below(threshold_pct: u8) -> Option<u8> {
        use std::sync::{Mutex, OnceLock};
        use std::time::{Duration, Instant};
        static BATT_CACHE: OnceLock<Mutex<(Instant, Option<u8>)>> = OnceLock::new();
        let cache =
            BATT_CACHE.get_or_init(|| Mutex::new((Instant::now() - Duration::from_secs(60), None)));
        if let Ok(mut guard) = cache.lock() {
            if guard.0.elapsed() < Duration::from_secs(15) {
                return guard.1.filter(|&pct| pct <= threshold_pct);
            }
            let out = Command::new("/usr/bin/pmset")
                .args(["-g", "batt"])
                .output()
                .ok()?;
            let txt = String::from_utf8_lossy(&out.stdout);
            let mut parsed = None;
            if txt.contains("Battery Power") && txt.contains("discharging") {
                for tok in txt.split_whitespace() {
                    if let Some(num) = tok.strip_suffix("%;") {
                        if let Ok(pct) = num.parse::<u8>() {
                            parsed = Some(pct);
                            break;
                        }
                    }
                }
            }
            *guard = (Instant::now(), parsed);
            return parsed.filter(|&pct| pct <= threshold_pct);
        }
        None
    }

    pub fn is_output_muted() -> bool {
        unsafe {
            let addr_dev = AudioObjectPropertyAddress {
                m_selector: u32::from_be_bytes(*b"dOut"),
                m_scope: u32::from_be_bytes(*b"glob"),
                m_element: 0,
            };
            let mut dev_id: u32 = 0;
            let mut sz = std::mem::size_of::<u32>() as u32;
            if AudioObjectGetPropertyData(
                1,
                &addr_dev,
                0,
                std::ptr::null(),
                &mut sz,
                (&mut dev_id as *mut u32).cast::<c_void>(),
            ) != 0
                || dev_id == 0
            {
                return false;
            }
            for elem in [0u32, 1u32] {
                let addr_mute = AudioObjectPropertyAddress {
                    m_selector: u32::from_be_bytes(*b"mute"),
                    m_scope: u32::from_be_bytes(*b"outp"),
                    m_element: elem,
                };
                let mut muted: u32 = 0;
                let mut msz = std::mem::size_of::<u32>() as u32;
                if AudioObjectGetPropertyData(
                    dev_id,
                    &addr_mute,
                    0,
                    std::ptr::null(),
                    &mut msz,
                    (&mut muted as *mut u32).cast::<c_void>(),
                ) == 0
                    && muted != 0
                {
                    return true;
                }
            }
        }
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
                        let clean = key_name
                            .rsplit('#')
                            .next()
                            .unwrap_or(&key_name)
                            .trim_end_matches(".exe")
                            .to_string();
                        let lower_clean = clean.to_ascii_lowercase();
                        // Only pause automatically for genuine conferencing/browser call hosts,
                        // never stalling permanently on OBS/Krisp/utility audio tools.
                        let is_meeting_app = [
                            "zoom", "teams", "webex", "slack", "discord", "meet", "skype",
                            "whatsapp", "facetime", "chrome", "msedge", "firefox", "brave",
                        ]
                        .iter()
                        .any(|k| lower_clean.contains(k));
                        if !is_meeting_app {
                            continue;
                        }
                        RegCloseKey(h_root);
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
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::Media::Audio::{
            eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        };

        unsafe {
            let com_init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let res = (|| -> Option<bool> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
                let muted = endpoint.GetMute().ok()?;
                Some(muted.as_bool())
            })();
            if com_init.is_ok() {
                CoUninitialize();
            }
            res.unwrap_or(false)
        }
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
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::Media::Audio::{
            eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        };

        unsafe {
            let com_init = CoInitializeEx(None, COINIT_MULTITHREADED);
            let res = (|| -> Option<bool> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
                let muted = endpoint.GetMute().ok()?;
                Some(muted.as_bool())
            })();
            if com_init.is_ok() {
                CoUninitialize();
            }
            res.unwrap_or(false)
        }
    }
}
