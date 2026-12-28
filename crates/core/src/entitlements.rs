//! Offline entitlements, Monday-resetting weekly allowance, impact metrics & reflex stats.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Free weekly allowance for deep actions (OCR search, voice queries, local file transforms).
/// Filename search and the Just-Landed shelf stay unlimited forever.
pub const FREE_WEEKLY_DEEP_LIMIT: u32 = 30;
/// Number of real file grabs required before activation-gated referral unlocks a free Pro month.
pub const REFERRAL_ACTIVATION_TARGET: u64 = 10;

/// Local feature entitlement state. Defaults to unlocked in Early Access Preview.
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
    /// Offline license key verification hook for Pro / Referral unlocks (Early Access unlocks all).
    pub fn from_offline_license(_signed_key: Option<&str>) -> Self {
        Self::default()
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
    pub deep_actions_week_id: String,
    #[serde(default)]
    pub deep_actions_used: u32,
    #[serde(default)]
    pub weekly_grabs_week_id: String,
    #[serde(default)]
    pub weekly_grabs_count: u64,
    #[serde(default)]
    pub offline_license_key: Option<String>,
    #[serde(default)]
    pub bonus_pro_until_unix: i64,
    #[serde(default)]
    pub referral_code: String,
    #[serde(default)]
    pub referral_claimed: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaStatus {
    pub tier: String,
    pub soft_metered: bool,
    pub weekly_deep_limit: u32,
    pub weekly_deep_used: u32,
    pub week_id: String,
    pub resets_hint: String,
    pub bonus_pro_days: u32,
    pub referral_code: String,
    pub referral_grabs_progress: u64,
    pub referral_grabs_target: u64,
    pub referral_unlocked: bool,
    pub pricing_global_usd: String,
    pub pricing_india_inr: String,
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
    pub activation_progress: u64,
    pub activation_target: u64,
    pub activation_unlocked: bool,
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
    let mut changed = false;
    if stats.deep_actions_week_id != week {
        stats.deep_actions_week_id = week.clone();
        stats.deep_actions_used = 0;
        changed = true;
    }
    if stats.weekly_grabs_week_id != week {
        stats.weekly_grabs_week_id = week;
        stats.weekly_grabs_count = 0;
        changed = true;
    }
    if stats.referral_code.is_empty() {
        let seed = stats.hotkey_wake_count.wrapping_add(unix_secs as u64);
        stats.referral_code = format!("FILO-{:06X}", (seed ^ 0xA5C3_19B7) & 0xFF_FFFF);
        changed = true;
    }
    changed
}

/// Verifying Ed25519 key for offline test signing ONLY (`#[cfg(test)]`).
/// Production binaries require `FILO_PRO_ED25519_PUBKEY_HEX` injected at build time so no
/// signing seed from this open repository can ever mint valid production Pro keys.
#[cfg(test)]
const TEST_ED25519_PUBKEY: [u8; 32] = [
    38, 205, 9, 152, 151, 7, 50, 239, 216, 8, 173, 129, 85, 95, 233, 147, 170, 39, 226, 249, 222,
    251, 184, 49, 193, 164, 179, 70, 44, 234, 116, 80,
];

fn active_verifying_pubkey() -> Option<[u8; 32]> {
    if let Some(hex_str) = option_env!("FILO_PRO_ED25519_PUBKEY_HEX") {
        let clean = hex_str.trim();
        if clean.len() == 64 {
            let mut out = [0u8; 32];
            let mut ok = true;
            for (i, slot) in out.iter_mut().enumerate() {
                if let Ok(b) = u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16) {
                    *slot = b;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                return Some(out);
            }
        }
    }
    #[cfg(test)]
    {
        Some(TEST_ED25519_PUBKEY)
    }
    #[cfg(not(test))]
    {
        None
    }
}

fn unix_secs_to_yyyymmdd(unix_secs: i64) -> u32 {
    // Civil date from Unix days (Howard Hinnant's algorithm)
    let z = unix_secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = (y + if m <= 2 { 1 } else { 0 }).max(1970) as u32;
    yr * 10_000 + m * 100 + d
}

/// Verify an offline Ed25519-signed Pro license key (`FILO-PRO-<payload_b64url>.<sig_b64url>`)
/// including payload kind and `YYYYMMDD` expiry check against `unix_secs`.
pub fn verify_offline_pro_key_at(raw: &str, unix_secs: i64) -> bool {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::signature::{UnparsedPublicKey, ED25519};

    let clean = raw.trim();
    let expected_kind = if clean.len() >= 9 && clean[..9].eq_ignore_ascii_case("FILO-PRO-") {
        "PRO"
    } else if clean.len() >= 9 && clean[..9].eq_ignore_ascii_case("FILO-REF-") {
        "REF"
    } else {
        return false;
    };
    let rest = &clean[9..];
    let Some((payload_b64, sig_b64)) = rest.split_once('.') else {
        return false;
    };
    if payload_b64.is_empty() || sig_b64.is_empty() || sig_b64.contains('.') {
        return false;
    }
    let Ok(payload_bytes) = URL_SAFE_NO_PAD.decode(payload_b64) else {
        return false;
    };
    if payload_bytes.is_empty() || payload_bytes.len() > 128 {
        return false;
    }
    let Ok(payload_str) = std::str::from_utf8(&payload_bytes) else {
        return false;
    };
    let mut parts = payload_str.split(':');
    let Some(kind_part) = parts.next() else {
        return false;
    };
    let Some(tag_part) = parts.next() else {
        return false;
    };
    let Some(exp_part) = parts.next() else {
        return false;
    };
    if parts.next().is_some()
        || kind_part != expected_kind
        || tag_part.trim().is_empty()
        || exp_part.len() != 8
    {
        return false;
    }
    let Ok(exp_yyyymmdd) = exp_part.parse::<u32>() else {
        return false;
    };
    if exp_yyyymmdd < unix_secs_to_yyyymmdd(unix_secs) {
        return false;
    }
    let Ok(sig_bytes) = URL_SAFE_NO_PAD.decode(sig_b64) else {
        return false;
    };
    let Some(pubkey) = active_verifying_pubkey() else {
        return false;
    };
    let verifier = UnparsedPublicKey::new(&ED25519, &pubkey);
    verifier.verify(payload_b64.as_bytes(), &sig_bytes).is_ok()
}

pub fn verify_offline_pro_key(raw: &str) -> bool {
    verify_offline_pro_key_at(raw, now_unix_secs())
}

/// Sign a deterministic dev/test offline Pro token using an Ed25519 seed (testing/local issuance only).
#[cfg(test)]
pub fn generate_offline_pro_key(kind: &str, seed_tag: &str) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::signature::Ed25519KeyPair;
    // Matches `sha256("filo-dev-preview-ed25519-key-v1")` in tests/tooling; prod keys use HSM/Vercel env PKCS8.
    let dev_seed: [u8; 32] = [
        0x79, 0x05, 0xde, 0x3b, 0x2c, 0x3a, 0xa8, 0x28, 0x52, 0x80, 0xf2, 0xe7, 0xe8, 0x62, 0x0a,
        0xa7, 0x66, 0x54, 0xf2, 0x8f, 0x06, 0xb8, 0x16, 0x28, 0xd4, 0x1b, 0x7b, 0x19, 0x6d, 0x8b,
        0x74, 0x83,
    ];
    let keypair = Ed25519KeyPair::from_seed_unchecked(&dev_seed).expect("valid seed");
    let clean_kind = if kind.eq_ignore_ascii_case("REF") {
        "REF"
    } else {
        "PRO"
    };
    let clean_seed: String = seed_tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(12)
        .collect();
    let payload_b64 =
        URL_SAFE_NO_PAD.encode(format!("{clean_kind}:{clean_seed}:20261231").as_bytes());
    let sig = keypair.sign(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(sig.as_ref());
    format!("FILO-{clean_kind}-{payload_b64}.{sig_b64}")
}

/// Build user-facing Monday-resetting weekly tier & referral status (soft-metered in Early Access).
pub fn compute_quota_status(stats: &LocalReflexStats, unix_secs: i64) -> QuotaStatus {
    let week = current_monday_week_id(unix_secs);
    let weekly_used = if stats.deep_actions_week_id == week {
        stats.deep_actions_used
    } else {
        0
    };
    let has_license = stats
        .offline_license_key
        .as_deref()
        .is_some_and(|k| verify_offline_pro_key_at(k, unix_secs));
    let bonus_days = if stats.bonus_pro_until_unix > unix_secs {
        ((stats.bonus_pro_until_unix - unix_secs) / 86_400).max(1) as u32
    } else {
        0
    };
    let tier = if has_license || bonus_days > 0 {
        "pro"
    } else {
        "free_preview"
    };
    QuotaStatus {
        tier: tier.to_string(),
        soft_metered: true,
        weekly_deep_limit: FREE_WEEKLY_DEEP_LIMIT,
        weekly_deep_used: weekly_used,
        week_id: week,
        resets_hint: "Resets every Monday · Unlimited filenames & Just-Landed forever".to_string(),
        bonus_pro_days: bonus_days,
        referral_code: if stats.referral_code.is_empty() {
            "FILO-EARLY1".to_string()
        } else {
            stats.referral_code.clone()
        },
        referral_grabs_progress: stats.drop_count.min(REFERRAL_ACTIVATION_TARGET),
        referral_grabs_target: REFERRAL_ACTIVATION_TARGET,
        referral_unlocked: stats.drop_count >= REFERRAL_ACTIVATION_TARGET || stats.referral_claimed,
        pricing_global_usd: "$12/mo".to_string(),
        pricing_india_inr: "₹320/mo".to_string(),
    }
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
        activation_progress: stats.drop_count.min(REFERRAL_ACTIVATION_TARGET),
        activation_target: REFERRAL_ACTIVATION_TARGET,
        activation_unlocked: stats.drop_count >= REFERRAL_ACTIVATION_TARGET,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monday_reset_and_offline_license_work_deterministically() {
        // 2026-12-23 (Wed) vs 2026-12-28 (Mon)
        let wed = 1_798_022_400_i64;
        let mon_next = wed + 5 * 86_400;
        let w1 = current_monday_week_id(wed);
        let w2 = current_monday_week_id(mon_next);
        assert_ne!(w1, w2);

        let mut stats = LocalReflexStats::default();
        assert!(sync_week_window(&mut stats, wed));
        stats.deep_actions_used = 18;
        stats.weekly_grabs_count = 12;
        assert!(!sync_week_window(&mut stats, wed + 3600));
        assert_eq!(stats.deep_actions_used, 18);

        // Monday resets counters automatically
        assert!(sync_week_window(&mut stats, mon_next));
        assert_eq!(stats.deep_actions_used, 0);
        assert_eq!(stats.weekly_grabs_count, 0);

        let key = generate_offline_pro_key("PRO", "TEAM");
        assert!(verify_offline_pro_key_at(&key, wed));
        assert!(!verify_offline_pro_key_at("FILO-PRO-TEAM-0000", wed));
        // Preserving exact case keeps Base64URL payload/sig valid; uppercasing would corrupt it.
        assert_ne!(key, key.to_ascii_uppercase());
        assert!(!verify_offline_pro_key_at(&key.to_ascii_uppercase(), wed));
        // Expired license (2027-01-05 > 2026-12-31) must be rejected cleanly.
        assert!(!verify_offline_pro_key_at(&key, wed + 14 * 86_400));

        stats.offline_license_key = Some(key.trim().to_string());
        let quota = compute_quota_status(&stats, mon_next);
        assert_eq!(quota.tier, "pro");

        stats.total_pick_count = 4;
        stats.top1_pick_count = 3;
        stats.top2_pick_count = 4;
        stats.paste_attempt_count = 5;
        stats.paste_success_count = 4;
        let impact = compute_impact_summary(&stats, mon_next);
        assert_eq!(impact.top1_rate_pct, 75);
        assert_eq!(impact.top2_rate_pct, 100);
        assert_eq!(impact.paste_success_rate_pct, 80);
        assert_eq!(impact.paste_attempts, 5);
    }
}
