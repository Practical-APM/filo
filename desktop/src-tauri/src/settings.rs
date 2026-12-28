use std::fs;
use std::path::PathBuf;

use filo_core::BUNDLE_ID;
use serde::{Deserialize, Serialize};
use tauri_plugin_global_shortcut::Shortcut;

/// Bump whenever major onboarding changes require existing users to see setup enhancements.
pub const CURRENT_ONBOARDING_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UserIdentity {
    pub provider: String,
    pub name: String,
    pub email: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub signed_in_at: i64,
}

pub fn default_search_hotkey() -> String {
    #[cfg(target_os = "macos")]
    {
        "Option+Space".to_string()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Alt+Space".to_string()
    }
}

pub fn default_voice_hotkey() -> String {
    #[cfg(target_os = "macos")]
    {
        "Option+Shift+Space".to_string()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Alt+Shift+Space".to_string()
    }
}

fn default_true() -> bool {
    true
}

fn default_mcp_port() -> u16 {
    3791
}

fn default_auto() -> String {
    "auto".to_string()
}

fn default_manual() -> String {
    "manual".to_string()
}

fn default_single_key_trigger() -> String {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        "right_option".to_string()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "disabled".to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub hotkey: String,
    #[serde(default = "default_voice_hotkey")]
    pub voice_hotkey: String,
    pub voice_trigger: String,
    #[serde(default = "default_true")]
    pub voice_auto_stop: bool,
    #[serde(default = "default_true")]
    pub voice_enabled: bool,
    #[serde(default = "default_true")]
    pub semantic_enabled: bool,
    #[serde(default = "default_true")]
    pub deep_doc_reading: bool,
    #[serde(default = "default_true")]
    pub ocr_enabled: bool,
    #[serde(default)]
    pub use_system_dictation: bool,
    #[serde(default)]
    pub parakeet_default_applied: bool,
    #[serde(default = "default_auto")]
    pub preferred_mic: String,
    #[serde(default = "default_auto")]
    pub noise_cancellation_mode: String,
    #[serde(default = "default_manual")]
    pub folder_access_mode: String,
    #[serde(default)]
    pub folders_authorized: bool,
    #[serde(default)]
    pub direct_handoff_enabled: bool,
    #[serde(default)]
    pub watched_folders: Vec<String>,
    #[serde(default)]
    pub mcp_localhost_enabled: bool,
    #[serde(default = "default_mcp_port")]
    pub mcp_localhost_port: u16,
    #[serde(default)]
    pub mcp_allowed_folders: Vec<String>,
    #[serde(default)]
    pub mcp_bridge_token: String,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub onboarding_version: u32,
    #[serde(default)]
    pub telemetry_opt_in: bool,
    #[serde(default)]
    pub telemetry_install_id: String,
    #[serde(default)]
    pub telemetry_id_rotated_at: i64,
    #[serde(default)]
    pub account: Option<UserIdentity>,
    #[serde(default = "default_true")]
    pub sensitive_guardrail_enabled: bool,
    #[serde(default)]
    pub custom_blocked_terms: Vec<String>,
    #[serde(default)]
    pub confirm_before_insert: bool,
    #[serde(default = "default_single_key_trigger")]
    pub single_key_trigger: String,
    #[serde(default)]
    pub ambient_pill_enabled: bool,
    #[serde(default)]
    pub clipboard_ocr_capture: bool,
    #[serde(default = "default_true")]
    pub ide_at_path_enabled: bool,
    #[serde(default = "default_true")]
    pub screen_context_enabled: bool,
    #[serde(default)]
    pub screen_context_blocked_apps: Vec<String>,
    #[serde(default)]
    pub hands_free_enabled: bool,
    #[serde(default = "default_wake_phrase")]
    pub hands_free_wake_phrase: String,
    #[serde(default = "default_true")]
    pub hands_free_pause_in_calls: bool,
    #[serde(default = "default_true")]
    pub hands_free_battery_saver: bool,
    #[serde(default = "default_true")]
    pub hands_free_chime_enabled: bool,
}

fn default_wake_phrase() -> String {
    "Hey Fi/o".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            hotkey: default_search_hotkey(),
            voice_hotkey: default_voice_hotkey(),
            voice_trigger: "Tab".to_string(),
            voice_auto_stop: true,
            voice_enabled: true,
            semantic_enabled: true,
            deep_doc_reading: true,
            ocr_enabled: true,
            use_system_dictation: false,
            parakeet_default_applied: true,
            preferred_mic: default_auto(),
            noise_cancellation_mode: default_auto(),
            folder_access_mode: default_manual(),
            folders_authorized: false,
            direct_handoff_enabled: false,
            watched_folders: Vec::new(),
            mcp_localhost_enabled: false,
            mcp_localhost_port: default_mcp_port(),
            mcp_allowed_folders: Vec::new(),
            mcp_bridge_token: generate_local_bridge_token(),
            onboarding_completed: false,
            onboarding_version: 0,
            telemetry_opt_in: false,
            telemetry_install_id: String::new(),
            telemetry_id_rotated_at: 0,
            account: None,
            sensitive_guardrail_enabled: true,
            custom_blocked_terms: Vec::new(),
            confirm_before_insert: false,
            single_key_trigger: default_single_key_trigger(),
            ambient_pill_enabled: true,
            clipboard_ocr_capture: false,
            ide_at_path_enabled: true,
            screen_context_enabled: true,
            screen_context_blocked_apps: Vec::new(),
            hands_free_enabled: false,
            hands_free_wake_phrase: default_wake_phrase(),
            hands_free_pause_in_calls: true,
            hands_free_battery_saver: true,
            hands_free_chime_enabled: true,
        }
    }
}

fn generate_local_bridge_token() -> String {
    use sha2::{Digest, Sha256};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let mut hasher = Sha256::new();
    hasher.update(format!("filo-bridge-{pid}-{nanos}").as_bytes());
    let digest = hasher.finalize();
    digest[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}

impl AppSettings {
    pub fn app_support_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(BUNDLE_ID)
    }

    pub fn settings_path() -> PathBuf {
        Self::app_support_dir().join("settings.json")
    }

    pub fn load() -> Self {
        let path = Self::settings_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut parsed) = serde_json::from_str::<Self>(&raw) {
                if !parsed.parakeet_default_applied {
                    // Upgrade existing installs once to Filo's higher-accuracy offline neural ASR.
                    parsed.use_system_dictation = false;
                    parsed.parakeet_default_applied = true;
                    let _ = parsed.save();
                }
                if parsed.folder_access_mode.is_empty() {
                    parsed.folder_access_mode = if parsed.folders_authorized {
                        "full_system".to_string()
                    } else {
                        "manual".to_string()
                    };
                }
                if parsed.mcp_bridge_token.is_empty() {
                    parsed.mcp_bridge_token = generate_local_bridge_token();
                    let _ = parsed.save();
                }
                if parsed.telemetry_opt_in && parsed.ensure_or_rotate_telemetry_id() {
                    let _ = parsed.save();
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let mut migrated = false;
                    if parsed.hotkey == "Option+Space" {
                        parsed.hotkey = default_search_hotkey();
                        migrated = true;
                    }
                    if parsed.voice_hotkey == "Option+Shift+Space" {
                        parsed.voice_hotkey = default_voice_hotkey();
                        migrated = true;
                    }
                    #[cfg(target_os = "windows")]
                    if parsed.single_key_trigger == "disabled" && parsed.onboarding_version < 4 {
                        parsed.single_key_trigger = default_single_key_trigger();
                        migrated = true;
                    }
                    if migrated {
                        let _ = parsed.save();
                    }
                }
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, body).map_err(|e| e.to_string())
    }

    pub fn ensure_or_rotate_telemetry_id(&mut self) -> bool {
        if !self.telemetry_opt_in {
            if !self.telemetry_install_id.is_empty() || self.telemetry_id_rotated_at != 0 {
                self.telemetry_install_id.clear();
                self.telemetry_id_rotated_at = 0;
                return true;
            }
            return false;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let thirty_days = 30 * 24 * 60 * 60;
        if self.telemetry_install_id.is_empty()
            || self.telemetry_id_rotated_at <= 0
            || now - self.telemetry_id_rotated_at >= thirty_days
        {
            self.telemetry_install_id = format!("rot-{}", &generate_local_bridge_token()[..16]);
            self.telemetry_id_rotated_at = now;
            return true;
        }
        false
    }

    pub fn needs_onboarding(&self) -> bool {
        !self.onboarding_completed || self.onboarding_version < CURRENT_ONBOARDING_VERSION
    }
}

/// Convert display shortcut name (e.g. `Command+Shift+K`, `Option+Space`) into a normalized
/// Tauri global shortcut accelerator string, and validate it cleanly.
pub fn parse_hotkey_shortcut(display: &str) -> Result<(String, Shortcut), String> {
    let mut parts: Vec<String> = Vec::new();
    for token in display.split('+').map(str::trim).filter(|t| !t.is_empty()) {
        let mapped = match token.to_ascii_lowercase().as_str() {
            "option" | "alt" | "⌥" => "Alt".to_string(),
            "command" | "cmd" | "super" | "meta" | "win" | "⌘" => "Super".to_string(),
            "control" | "ctrl" | "⌃" => "Control".to_string(),
            "shift" | "⇧" => "Shift".to_string(),
            "space" | "spacebar" => "Space".to_string(),
            "tab" => "Tab".to_string(),
            "enter" | "return" => "Enter".to_string(),
            other => {
                if other.len() == 1 {
                    other.to_ascii_uppercase()
                } else {
                    let mut chars = other.chars();
                    let first = chars.next().map(|c| c.to_ascii_uppercase());
                    let rest: String = chars.collect();
                    format!("{}{}", first.unwrap_or_default(), rest)
                }
            }
        };
        parts.push(mapped);
    }
    if parts.is_empty() {
        return Err("Shortcut cannot be empty".to_string());
    }
    let accel = parts.join("+");
    let parsed = accel
        .parse::<Shortcut>()
        .map_err(|e| format!("Invalid shortcut '{display}': {e}"))?;
    Ok((accel, parsed))
}

pub fn to_accelerator(display: &str) -> String {
    parse_hotkey_shortcut(display)
        .map(|(accel, _)| accel)
        .unwrap_or_else(|_| "Alt+Space".to_string())
}
