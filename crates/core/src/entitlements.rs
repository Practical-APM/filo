//! Local feature capabilities, impact summary, and privacy-safe reflex stats.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Local feature entitlement state. All local v1 features are unlocked in v0.5 preview.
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

/// Strictly opt-in, local-only reflex metrics + weekly habit/impact counters.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalReflexStats {
    pub enabled: bool,
    pub hotkey_wake_count: u64,
    pub last_wake_us: u64,
    pub avg_wake_us: u64,
    pub drop_count: u64,
    pub last_search_to_drop_ms: u64,
    #[serde(default)]
    pub top1_pick_count: u64,
    #[serde(default)]
    pub top2_pick_count: u64,
    #[serde(default)]
    pub total_pick_count: u64,
    #[serde(default)]
    pub paste_attempt_count: u64,
    #[serde(default)]
    pub paste_success_count: u64,
    #[serde(default)]
    pub excel_skips_estimate: u64,
    #[serde(default)]
    pub ocr_hits_count: u64,
    #[serde(default)]
    pub app_pick_counts: BTreeMap<String, u64>,
    #[serde(default)]
    pub weekly_grabs_week_id: String,
    #[serde(default)]
    pub weekly_grabs_count: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImpactSummary {
    pub total_grabs: u64,
    pub weekly_grabs: u64,
    pub excel_skips_estimate: u64,
    pub ocr_hits_count: u64,
    pub top1_rate_pct: u8,
    pub top2_rate_pct: u8,
    pub paste_success_rate_pct: u8,
    pub paste_attempts: u64,
    pub top_app: Option<String>,
    pub avg_wake_ms: u64,
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Deterministic Monday-start UTC week key (`"W-YYYYMMDD"` where YYYYMMDD is that Monday).
pub fn current_monday_week_id(unix_secs: i64) -> String {
    let day_num = unix_secs.div_euclid(86_400);
    // 1970-01-01 (day 0) was Thursday (offset 3 days from Monday: Mon=0..Sun=6).
    let wday_from_mon = (day_num + 3).rem_euclid(7);
    let monday_day = day_num - wday_from_mon;
    let z = monday_day + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year_raw = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = if month <= 2 { year_raw + 1 } else { year_raw };
    format!("W-{year:04}{month:02}{day:02}")
}

/// Reset Monday-aligned weekly counters seamlessly when a new week begins.
pub fn sync_week_window(stats: &mut LocalReflexStats, unix_secs: i64) -> bool {
    let week = current_monday_week_id(unix_secs);
    if stats.weekly_grabs_week_id != week {
        stats.weekly_grabs_week_id = week;
        stats.weekly_grabs_count = 0;
        return true;
    }
    false
}

/// Build calm local weekly impact summary (zero files/paths leave the machine).
pub fn compute_impact_summary(stats: &LocalReflexStats, unix_secs: i64) -> ImpactSummary {
    let week = current_monday_week_id(unix_secs);
    let weekly_grabs = if stats.weekly_grabs_week_id == week {
        stats.weekly_grabs_count
    } else {
        0
    };
    let top1_rate_pct = (stats.top1_pick_count * 100)
        .checked_div(stats.total_pick_count)
        .unwrap_or(100)
        .min(100) as u8;
    let top2_rate_pct = (stats.top2_pick_count * 100)
        .checked_div(stats.total_pick_count)
        .unwrap_or(100)
        .min(100) as u8;
    let paste_success_rate_pct = (stats.paste_success_count * 100)
        .checked_div(stats.paste_attempt_count)
        .unwrap_or(100)
        .min(100) as u8;
    let top_app = stats
        .app_pick_counts
        .iter()
        .max_by_key(|(_, c)| *c)
        .map(|(name, _)| name.clone());
    ImpactSummary {
        total_grabs: stats.drop_count,
        weekly_grabs,
        excel_skips_estimate: stats.excel_skips_estimate,
        ocr_hits_count: stats.ocr_hits_count,
        top1_rate_pct,
        top2_rate_pct,
        paste_success_rate_pct,
        paste_attempts: stats.paste_attempt_count,
        top_app,
        avg_wake_ms: (stats.avg_wake_us / 1000).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monday_reset_and_impact_summary_work_deterministically() {
        // 2026-12-23 (Wed) vs 2026-12-28 (Mon)
        let wed = 1_798_022_400_i64;
        let mon_next = wed + 5 * 86_400;
        let w1 = current_monday_week_id(wed);
        let w2 = current_monday_week_id(mon_next);
        assert_ne!(w1, w2);

        let mut stats = LocalReflexStats::default();
        assert!(sync_week_window(&mut stats, wed));
        stats.weekly_grabs_count = 12;
        assert!(!sync_week_window(&mut stats, wed + 3600));
        assert_eq!(stats.weekly_grabs_count, 12);

        // Monday resets weekly grabs automatically
        assert!(sync_week_window(&mut stats, mon_next));
        assert_eq!(stats.weekly_grabs_count, 0);

        stats.total_pick_count = 4;
        stats.top1_pick_count = 3;
        stats.top2_pick_count = 4;
        stats.paste_attempt_count = 5;
        stats.paste_success_count = 4;
        stats.weekly_grabs_count = 9;
        let impact = compute_impact_summary(&stats, mon_next);
        assert_eq!(impact.top1_rate_pct, 75);
        assert_eq!(impact.top2_rate_pct, 100);
        assert_eq!(impact.paste_success_rate_pct, 80);
        assert_eq!(impact.paste_attempts, 5);
        assert_eq!(impact.weekly_grabs, 9);
    }
}
