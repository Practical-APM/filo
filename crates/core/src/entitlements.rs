//! Offline entitlements and strictly opt-in local reflex metrics.

/// Local feature entitlement state. Defaults to unlocked in v1.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Entitlements {
    pub semantic_search: bool,
    pub excel_cell_indexing: bool,
    pub local_voice_asr: bool,
    pub local_mcp_server: bool,
    pub cloud_drives: bool,
}

impl Default for Entitlements {
    fn default() -> Self {
        Self {
            semantic_search: true,
            excel_cell_indexing: true,
            local_voice_asr: true,
            local_mcp_server: true,
            cloud_drives: false, // Deferred to v2
        }
    }
}

impl Entitlements {
    /// Offline license key verification hook for v2.1 (v1 unlocks all local features).
    pub fn from_offline_license(_signed_key: Option<&str>) -> Self {
        Self::default()
    }
}

/// Strictly opt-in, local-only reflex metrics (never leaves machine in v1).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalReflexStats {
    pub enabled: bool,
    pub hotkey_wake_count: u64,
    pub last_wake_us: u64,
    pub avg_wake_us: u64,
    pub drop_count: u64,
    pub last_search_to_drop_ms: u64,
}
