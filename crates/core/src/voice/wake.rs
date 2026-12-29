//! Lightweight Tier 0/1 local `"Hey Fi/o"` wake-word engine (`< 6 MB` RAM, 0 MB extra model).
//!
//! Architecture:
//! - Tier 0: `earshot` VAD + energy gate runs on built-in wideband mic (`< 0.3%` CPU in silence;
//!   skips Bluetooth HFP headsets so music/calls are never degraded).
//! - Tier 1: Compact 24-bin Slaney log-mel + CMVN acoustic fingerprint + cosine subsequence DTW
//!   against the user's 3-sample voice calibration (`wake_voiceprint.json`) and cadence gate,
//!   holding a 2.0-second circular audio buffer (~128 KB) so one-breath commands never clip.
//! - Stage 2: Silent verification + query extraction via existing `LocalAsrEngine` (`--ml-worker`)
//!   using `strip_wake_prefix()` before popping the UI overlay on borderline noises.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use earshot::{Detector, FRAME_SIZE};
use realfft::RealFftPlanner;
use serde::{Deserialize, Serialize};

use super::{
    build_slaney_mel_filters, BiquadHighPass, LocalAsrEngine, StreamingResampler, SAMPLE_RATE_16K,
};
use crate::search::strip_wake_prefix;
use crate::{FiloError, Result};

const ROLLING_BUFFER_SAMPLES: usize = 32_000; // 2.0s @ 16 kHz (~128 KB RAM)
const WAKE_NUM_MELS: usize = 24;
const WAKE_FRAME_LEN: usize = 400; // 25ms @ 16 kHz
const WAKE_FRAME_SHIFT: usize = 160; // 10ms @ 16 kHz
const MAX_ENROLLED_SAMPLES: usize = 5;

/// User-enrolled acoustic `"Hey Fi/o"` voiceprint stored locally (`AppSupport/wake_voiceprint.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WakeVoiceprintProfile {
    pub wake_phrase: String,
    #[serde(default)]
    pub templates: Vec<Vec<[f32; WAKE_NUM_MELS]>>,
    pub updated_at: i64,
}

impl WakeVoiceprintProfile {
    pub fn load(path: &Path) -> Self {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<Self>(&raw) {
                return parsed;
            }
        }
        Self {
            wake_phrase: "Hey Fi/o".to_string(),
            templates: Vec::new(),
            updated_at: 0,
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| FiloError::Model(format!("voiceprint serialize: {e}")))?;
        fs::write(path, body)?;
        Ok(())
    }

    pub fn sample_count(&self) -> usize {
        self.templates.len()
    }
}

/// Returns `true` when an audio input device looks like Bluetooth HFP/SCO or low-rate wireless
/// comms hardware that would degrade A2DP playback if held continuously.
pub fn is_bluetooth_hfp_device(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    [
        "airpods",
        "beats",
        "hands-free",
        "handset",
        "hfp",
        "ag audio",
        "bluetooth",
        "headset",
        "sony wh",
        "sony wf",
        "bose qc",
        "bose nc",
        "sennheiser",
        "shokz",
        "soundcore",
        "marshall",
        "jabra",
        "galaxy buds",
        "pixel buds",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn is_virtual_audio_device(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    [
        "blackhole",
        "soundflower",
        "vb-cable",
        "vb-audio",
        "loopback",
        "krisp",
        "virtual",
        "obs-audio",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

/// Select a non-Bluetooth wideband input device when Hands-Free waits so wireless headphones
/// stay in crisp stereo playback mode.
pub fn select_hands_free_input_device(preferred_id: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if let Some(pref) = preferred_id.filter(|p| !p.trim().is_empty() && *p != "auto") {
        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                let name = dev
                    .description()
                    .map(|d| d.name().to_string())
                    .unwrap_or_default();
                let rate = dev
                    .default_input_config()
                    .map(|c| c.sample_rate())
                    .unwrap_or(0);
                if name.eq_ignore_ascii_case(pref)
                    && !is_bluetooth_hfp_device(&name)
                    && rate > 24_000
                {
                    return Ok(dev);
                }
            }
        }
    }

    let mut non_bt_candidates: Vec<(i32, cpal::Device)> = Vec::new();
    if let Ok(devs) = host.input_devices() {
        for dev in devs {
            let name = dev
                .description()
                .map(|d| d.name().to_string())
                .unwrap_or_default();
            let rate = dev
                .default_input_config()
                .map(|c| c.sample_rate())
                .unwrap_or(0);
            if is_bluetooth_hfp_device(&name) || rate <= 24_000 {
                continue;
            }
            if is_virtual_audio_device(&name) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            let priority = if lower.contains("macbook")
                || lower.contains("built-in")
                || lower.contains("internal")
                || lower.contains("microphone array")
            {
                30
            } else {
                20
            };
            non_bt_candidates.push((priority, dev));
        }
    }
    non_bt_candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
    if let Some((_, best)) = non_bt_candidates.into_iter().next() {
        return Ok(best);
    }

    // Check default input only if it is wideband & non-Bluetooth & non-virtual
    if let Some(def) = host.default_input_device() {
        let name = def
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_default();
        let rate = def
            .default_input_config()
            .map(|c| c.sample_rate())
            .unwrap_or(0);
        if !is_bluetooth_hfp_device(&name) && !is_virtual_audio_device(&name) && rate > 24_000 {
            return Ok(def);
        }
    }

    Err(FiloError::Audio("bluetooth_only_mic".to_string()))
}

pub fn has_non_bluetooth_input_device(preferred_id: Option<&str>) -> bool {
    select_hands_free_input_device(preferred_id).is_ok()
}

struct WakeDspCache {
    filters: Vec<(usize, Vec<f32>)>,
    hann: Vec<f32>,
    rfft: Arc<dyn realfft::RealToComplex<f32>>,
}

fn wake_dsp_cache() -> &'static WakeDspCache {
    static CACHE: OnceLock<WakeDspCache> = OnceLock::new();
    CACHE.get_or_init(|| {
        const FFT_LEN: usize = 512;
        let filters = build_slaney_mel_filters(WAKE_NUM_MELS, FFT_LEN, SAMPLE_RATE_16K as f32);
        let hann: Vec<f32> = (0..WAKE_FRAME_LEN)
            .map(|n| {
                0.5 * (1.0
                    - (2.0 * std::f32::consts::PI * n as f32 / (WAKE_FRAME_LEN - 1) as f32).cos())
            })
            .collect();
        let mut planner = RealFftPlanner::<f32>::new();
        let rfft = planner.plan_fft_forward(FFT_LEN);
        WakeDspCache {
            filters,
            hann,
            rfft,
        }
    })
}

/// Extract compact 24-bin CMVN log-mel frames from 16 kHz PCM speech burst (`0` extra filter/FFT
/// allocations across calls; `< 1 ms` CPU per 1-second burst).
pub fn extract_wake_fingerprint(samples_16k: &[f32]) -> Vec<[f32; WAKE_NUM_MELS]> {
    if samples_16k.len() < WAKE_FRAME_LEN + WAKE_FRAME_SHIFT * 4 {
        return Vec::new();
    }

    // Remove sub-80 Hz rumble first, then isolate the spoken envelope by 10ms frame RMS
    // above the room noise floor so laptop background hum never pads templates to 120 frames.
    let mut hp = BiquadHighPass::new(SAMPLE_RATE_16K as f32, 85.0);
    let hp_samples: Vec<f32> = samples_16k.iter().map(|&s| hp.process(s)).collect();
    let mut win_rms: Vec<f32> = hp_samples
        .chunks(WAKE_FRAME_SHIFT)
        .map(|c| (c.iter().map(|&s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .collect();
    let mut nz: Vec<f32> = win_rms.iter().copied().filter(|&r| r > 1e-6).collect();
    let (floor_rms, speech_rms) = if nz.is_empty() {
        (0.0, 0.0)
    } else {
        nz.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        (
            nz[((nz.len() - 1) * 20) / 100],
            nz[((nz.len() - 1) * 92) / 100],
        )
    };
    let gate = if speech_rms <= 1e-6 {
        1e-5
    } else if speech_rms >= floor_rms * 1.28 {
        (floor_rms * 1.18)
            .max(speech_rms * 0.22)
            .min(speech_rms * 0.55)
            .max(1e-5)
    } else {
        (speech_rms * 0.45).max(1e-5)
    };
    let first_win = win_rms.iter().position(|&r| r >= gate).unwrap_or(0);
    let last_win = win_rms
        .iter()
        .rposition(|&r| r >= gate)
        .unwrap_or_else(|| win_rms.len().saturating_sub(1));
    let first = (first_win * WAKE_FRAME_SHIFT).saturating_sub(1_280);
    let last = (((last_win + 1) * WAKE_FRAME_SHIFT) + 1_600).min(hp_samples.len());
    win_rms.clear();
    let active = &hp_samples[first..last];
    if active.len() < WAKE_FRAME_LEN + WAKE_FRAME_SHIFT * 4 {
        return Vec::new();
    }

    const FFT_LEN: usize = 512;
    let cache = wake_dsp_cache();
    let num_frames = (1 + (active.len() - WAKE_FRAME_LEN) / WAKE_FRAME_SHIFT).min(120);
    let mut time_buf = cache.rfft.make_input_vec();
    let mut freq_buf = cache.rfft.make_output_vec();
    let mut scratch = cache.rfft.make_scratch_vec();
    let mut power = vec![0.0_f32; FFT_LEN / 2 + 1];

    let mut frames = Vec::with_capacity(num_frames);
    let mut bin_means = [0.0_f32; WAKE_NUM_MELS];

    for f_idx in 0..num_frames {
        let start = f_idx * WAKE_FRAME_SHIFT;
        time_buf.fill(0.0);
        for i in 0..WAKE_FRAME_LEN {
            time_buf[i] = active[start + i] * cache.hann[i];
        }
        if cache
            .rfft
            .process_with_scratch(&mut time_buf, &mut freq_buf, &mut scratch)
            .is_err()
        {
            return Vec::new();
        }
        for (k, c) in freq_buf.iter().enumerate() {
            power[k] = c.re * c.re + c.im * c.im;
        }
        let mut row = [0.0_f32; WAKE_NUM_MELS];
        for (b, (offset, weights)) in cache.filters.iter().enumerate() {
            let mut e = 0.0_f32;
            for (j, &w) in weights.iter().enumerate() {
                e += power[*offset + j] * w;
            }
            let val = (e + 1e-6).ln();
            row[b] = val;
            bin_means[b] += val;
        }
        frames.push(row);
    }

    // Per-utterance Cepstral Mean Normalization (makes matching volume- & room-mic invariant)
    let inv_t = 1.0 / frames.len() as f32;
    for mean in &mut bin_means {
        *mean *= inv_t;
    }
    for row in &mut frames {
        let mut sq = 0.0_f32;
        for b in 0..WAKE_NUM_MELS {
            row[b] -= bin_means[b];
            sq += row[b] * row[b];
        }
        let inv_norm = if sq > 1e-6 { 1.0 / sq.sqrt() } else { 1.0 };
        for v in row.iter_mut() {
            *v *= inv_norm;
        }
    }
    frames
}

/// Normalized Dynamic Time Warping cosine similarity `[0.0 .. 1.0]` between two mel sequences.
pub fn dtw_wake_similarity(a: &[[f32; WAKE_NUM_MELS]], b: &[[f32; WAKE_NUM_MELS]]) -> f32 {
    if a.len() < 6 || b.len() < 6 {
        return 0.0;
    }
    let len_ratio = a.len().max(b.len()) as f32 / a.len().min(b.len()) as f32;
    if len_ratio > 3.8 {
        return 0.0;
    }
    let n = a.len();
    let m = b.len();
    let mut prev_row = vec![f32::INFINITY; m + 1];
    let mut curr_row = vec![f32::INFINITY; m + 1];
    prev_row[0] = 0.0;
    for i in 1..=n {
        curr_row.fill(f32::INFINITY);
        for j in 1..=m {
            let mut dot = 0.0_f32;
            for k in 0..WAKE_NUM_MELS {
                dot += a[i - 1][k] * b[j - 1][k];
            }
            let dist = (1.0 - dot).max(0.0);
            let prev = curr_row[j - 1].min(prev_row[j]).min(prev_row[j - 1]);
            curr_row[j] = dist + prev;
        }
        std::mem::swap(&mut prev_row, &mut curr_row);
    }
    let path_cost = prev_row[m] / (n.max(m) as f32 * 1.15);
    (1.0 - path_cost).clamp(0.0, 1.0)
}

/// Add a 16 kHz `"Hey Fi/o"` calibration recording into the user's local voiceprint profile.
pub fn enroll_wake_sample(
    profile: &mut WakeVoiceprintProfile,
    samples_16k: &[f32],
) -> Result<usize> {
    let fp = extract_wake_fingerprint(samples_16k);
    if fp.len() < 12 {
        return Err(FiloError::Audio(
            "Sample too short — say 'Hey Fi/o' clearly in normal voice".to_string(),
        ));
    }
    if profile.templates.len() >= MAX_ENROLLED_SAMPLES {
        profile.templates.remove(0);
    }
    profile.templates.push(fp);
    profile.updated_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    Ok(profile.templates.len())
}

pub fn match_wake_profile(profile: &WakeVoiceprintProfile, candidate_16k: &[f32]) -> f32 {
    if profile.templates.is_empty() {
        return 0.0;
    }
    let fp = extract_wake_fingerprint(candidate_16k);
    if fp.is_empty() {
        return 0.0;
    }
    // Check both the full burst and a 1.0s leading window (handles one-breath queries cleanly!)
    let prefix_frames = fp.len().min(92);
    let prefix = &fp[..prefix_frames];
    let mut best = 0.0_f32;
    for tmpl in &profile.templates {
        best = best
            .max(dtw_wake_similarity(&fp, tmpl))
            .max(dtw_wake_similarity(prefix, tmpl));
    }
    best
}

/// Result of verifying a Tier-1 wake candidate via silent Stage-2 ASR prefix matching.
#[derive(Debug, Clone, PartialEq)]
pub enum WakeVerificationOutcome {
    /// Wake-only (`"Hey Fi/o"`) -> carries zero-gap post-wake audio captured during Stage-2 verification.
    WakeAndListen(Vec<f32>),
    /// One-breath query (`"Hey Fi/o find Q4 deck"`) -> pop overlay & run query immediately.
    OneBreathQuery(String),
    /// Borderline room noise / non-wake utterance -> silently ignore without popping UI.
    Rejected,
}

fn strip_profile_or_default_wake(tx: &str, wake_phrase: &str) -> (bool, String) {
    let custom = wake_phrase.trim();
    let custom_lower = custom.to_ascii_lowercase();
    if !custom_lower.is_empty() && custom_lower != "hey fi/o" && custom_lower != "hey filo" {
        let tx_trim = tx.trim();
        let tx_lower = tx_trim.to_ascii_lowercase();
        let cleaned_phrase: String = custom_lower
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' {
                    c
                } else {
                    ' '
                }
            })
            .collect();
        let phrase_norm = cleaned_phrase
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let tx_words: Vec<&str> = tx_trim.split_whitespace().collect();
        let norm_words: Vec<String> = tx_words
            .iter()
            .map(|w| {
                w.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_ascii_lowercase()
            })
            .collect();
        let p_words: Vec<&str> = phrase_norm.split_whitespace().collect();
        if !p_words.is_empty() && norm_words.len() >= p_words.len() {
            let prefix = norm_words[..p_words.len()].join(" ");
            if prefix == phrase_norm || tx_lower.starts_with(&custom_lower) {
                return (true, tx_words[p_words.len()..].join(" ").trim().to_string());
            }
        }
    }
    strip_wake_prefix(tx)
}

/// Stage-2 guard verifying spoken wake audio via local Parakeet ASR before flashing UI on
/// candidates, and stripping the wake phrase cleanly when user speaks in one breath.
pub fn verify_wake_audio_stage2(
    asr: &LocalAsrEngine,
    audio_16k: &[f32],
    voice_hints: &[String],
    noise_mode: &str,
) -> WakeVerificationOutcome {
    verify_wake_audio_stage2_with_phrase(asr, audio_16k, voice_hints, noise_mode, "Hey Fi/o")
}

pub fn verify_wake_audio_stage2_with_phrase(
    asr: &LocalAsrEngine,
    audio_16k: &[f32],
    voice_hints: &[String],
    noise_mode: &str,
    wake_phrase: &str,
) -> WakeVerificationOutcome {
    // Stage-2 wake check runs on clean HPF burst audio; avoid "auto" RNNoise mangling
    // soft/whispered wake phrases unless user explicitly forced "always" denoise.
    let wake_noise_mode = if noise_mode.trim().eq_ignore_ascii_case("always") {
        "always"
    } else {
        "off"
    };
    let Ok(tx) = asr.transcribe_with_hints_and_mode(audio_16k, voice_hints, wake_noise_mode) else {
        return WakeVerificationOutcome::Rejected;
    };
    let (matched, rest) = strip_profile_or_default_wake(&tx, wake_phrase);
    if !matched {
        return WakeVerificationOutcome::Rejected;
    }
    if rest.trim().is_empty() {
        WakeVerificationOutcome::WakeAndListen(Vec::new())
    } else {
        WakeVerificationOutcome::OneBreathQuery(rest)
    }
}

/// Background Tier 0/1 `"Hey Fi/o"` wake listener using locked built-in mic, `earshot` VAD gate,
/// and 2.0-second circular ring buffer with zero-gap post-wake pre-roll preservation.
pub struct HandsFreeListener {
    stop_flag: Arc<AtomicBool>,
    alive_flag: Arc<AtomicBool>,
    echo_mute_until_ms: Arc<AtomicU64>,
    _worker: Option<JoinHandle<()>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

impl HandsFreeListener {
    pub fn start<F>(
        preferred_mic: Option<String>,
        profile: WakeVoiceprintProfile,
        asr: Arc<LocalAsrEngine>,
        noise_mode: String,
        hints: Vec<String>,
        on_wake: F,
    ) -> Result<Self>
    where
        F: Fn(WakeVerificationOutcome) + Send + Sync + 'static,
    {
        if profile.templates.is_empty() {
            return Err(FiloError::Audio(
                "Record at least 1 'Hey Fi/o' sample before starting Hands-Free Wake".to_string(),
            ));
        }
        let device = select_hands_free_input_device(preferred_mic.as_deref())?;
        let supported = device
            .default_input_config()
            .map_err(|e| FiloError::Audio(format!("default_input_config failed: {e}")))?;
        let src_rate = supported.sample_rate();
        let channels = supported.channels() as usize;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop_flag);
        let alive_flag = Arc::new(AtomicBool::new(true));
        let worker_alive = Arc::clone(&alive_flag);
        let stream_failed = Arc::new(AtomicBool::new(false));
        let stream_err_flag = Arc::clone(&stream_failed);
        let stream_err_flag2 = Arc::clone(&stream_failed);
        let echo_mute_until_ms = Arc::new(AtomicU64::new(0));
        let echo_guard = Arc::clone(&echo_mute_until_ms);

        let rb = ringbuf::HeapRb::<f32>::new(src_rate as usize * channels * 2);
        let (mut prod, mut cons) = ringbuf::traits::Split::split(rb);

        let stream_cfg: cpal::StreamConfig = supported.into();
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                stream_cfg,
                move |data: &[f32], _| {
                    use ringbuf::traits::Producer;
                    let _ = prod.push_slice(data);
                },
                move |_| {
                    stream_err_flag.store(true, Ordering::Relaxed);
                },
                None,
            ),
            cpal::SampleFormat::I16 => device.build_input_stream(
                stream_cfg,
                move |data: &[i16], _| {
                    use ringbuf::traits::Producer;
                    for &s in data {
                        let _ = prod.try_push(f32::from(s) / 32_768.0);
                    }
                },
                move |_| {
                    stream_err_flag2.store(true, Ordering::Relaxed);
                },
                None,
            ),
            _ => {
                return Err(FiloError::Audio(
                    "Unsupported mic sample format".to_string(),
                ));
            }
        }
        .map_err(|e| FiloError::Audio(format!("wake mic stream error: {e}")))?;
        stream
            .play()
            .map_err(|e| FiloError::Audio(format!("wake mic play error: {e}")))?;

        let on_wake = Arc::new(on_wake);
        let worker = std::thread::Builder::new()
            .name("filo-handsfree-wake".to_string())
            .spawn(move || {
                // Keep stream alive on worker thread; drops cleanly before invoking on_wake or exiting.
                let mut keep_stream = Some(stream);
                let mut resampler = StreamingResampler::new(src_rate, SAMPLE_RATE_16K);
                let mut hp = BiquadHighPass::new(16_000.0, 85.0);
                let mut vad = Detector::default();
                let mut vad_buf: Vec<f32> = Vec::with_capacity(FRAME_SIZE * 2);
                let mut rolling: VecDeque<f32> =
                    VecDeque::with_capacity(ROLLING_BUFFER_SAMPLES + 1024);

                let mut in_speech = false;
                let mut voiced_frames = 0usize;
                let mut silence_frames = 0usize;
                let mut burst_frames = 0usize;
                let mut noise_floor = 0.0035_f32;
                let legacy_templates = profile.templates.iter().all(|t| t.len() >= 115);
                let mut burst_16k: Vec<f32> = Vec::with_capacity(SAMPLE_RATE_16K as usize * 3);
                let mut scratch_raw = vec![0.0_f32; 4096];
                let mut scratch_mono = Vec::with_capacity(2048);
                let mut stalled_ticks = 0usize;
                let wake_phrase = profile.wake_phrase.clone();

                while !stop_worker.load(Ordering::Relaxed) {
                    if stream_failed.load(Ordering::Relaxed) {
                        worker_alive.store(false, Ordering::Release);
                        return;
                    }
                    use ringbuf::traits::Consumer;
                    let n = cons.pop_slice(&mut scratch_raw);
                    if n == 0 {
                        stalled_ticks += 1;
                        if stalled_ticks > 200 {
                            worker_alive.store(false, Ordering::Release);
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(16));
                        continue;
                    }
                    stalled_ticks = 0;

                    // Skip wake evaluation across Fi/o's own acoustic chime tail
                    if now_ms() < echo_guard.load(Ordering::Relaxed) {
                        continue;
                    }

                    scratch_mono.clear();
                    for frame in scratch_raw[..n].chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().copied().sum();
                        scratch_mono.push(sum / (channels.max(1) as f32));
                    }

                    let mono_16k = resampler.push_mono(&scratch_mono);
                    for s in mono_16k {
                        let clean = hp.process(s);
                        if rolling.len() >= ROLLING_BUFFER_SAMPLES {
                            rolling.pop_front();
                        }
                        rolling.push_back(clean);
                        vad_buf.push(clean);
                        if in_speech && burst_16k.len() < SAMPLE_RATE_16K as usize * 5 {
                            burst_16k.push(clean);
                        }
                    }

                    while vad_buf.len() >= FRAME_SIZE {
                        let mut frame = [0.0_f32; FRAME_SIZE];
                        frame.copy_from_slice(&vad_buf[..FRAME_SIZE]);
                        vad_buf.drain(..FRAME_SIZE);
                        let vad_score = vad.predict(&frame[..]).as_f32();
                        let rms =
                            (frame.iter().map(|&x| x * x).sum::<f32>() / FRAME_SIZE as f32).sqrt();

                        if !in_speech {
                            let onset_hit = (vad_score >= 0.42
                                && rms > (noise_floor * 1.25).max(0.0020))
                                || (vad_score >= 0.62 && rms > (noise_floor * 1.14).max(0.0012));
                            if onset_hit {
                                voiced_frames += 1;
                                if voiced_frames >= 4 {
                                    in_speech = true;
                                    silence_frames = 0;
                                    burst_frames = voiced_frames;
                                    burst_16k.clear();
                                    // Include tiny pre-roll (~180 ms) so initial consonant isn't clipped
                                    let pre_start = rolling.len().saturating_sub(2_880);
                                    burst_16k.extend(rolling.iter().skip(pre_start).copied());
                                }
                            } else {
                                voiced_frames = 0;
                                noise_floor = if rms < noise_floor {
                                    noise_floor * 0.85 + rms * 0.15
                                } else {
                                    noise_floor * 0.96 + rms.min(noise_floor * 1.8) * 0.04
                                };
                            }
                        } else {
                            burst_frames += 1;
                            if vad_score >= 0.35 && rms > (noise_floor * 1.14).max(0.0014) {
                                silence_frames = 0;
                            } else {
                                silence_frames += 1;
                            }

                            // Evaluate once speech burst ends (~288ms silence) OR reaches ~2.5s one-breath cap
                            let burst_ended =
                                (silence_frames >= 18 && burst_frames >= 15) || burst_frames >= 155;
                            if burst_ended {
                                in_speech = false;
                                voiced_frames = 0;
                                silence_frames = 0;

                                if burst_16k.len() >= 4_800 && !profile.templates.is_empty() {
                                    let score = match_wake_profile(&profile, &burst_16k);
                                    if legacy_templates || score >= 0.35 {
                                        let mut outcome = verify_wake_audio_stage2_with_phrase(
                                            &asr,
                                            &burst_16k,
                                            &hints,
                                            &noise_mode,
                                            &wake_phrase,
                                        );
                                        if matches!(
                                            outcome,
                                            WakeVerificationOutcome::WakeAndListen(_)
                                        ) {
                                            let mut trailing = Vec::new();
                                            loop {
                                                let more = cons.pop_slice(&mut scratch_raw);
                                                if more == 0 {
                                                    break;
                                                }
                                                scratch_mono.clear();
                                                for fr in
                                                    scratch_raw[..more].chunks(channels.max(1))
                                                {
                                                    let sum: f32 = fr.iter().copied().sum();
                                                    scratch_mono
                                                        .push(sum / (channels.max(1) as f32));
                                                }
                                                for s in resampler.push_mono(&scratch_mono) {
                                                    trailing.push(hp.process(s));
                                                }
                                            }
                                            outcome =
                                                WakeVerificationOutcome::WakeAndListen(trailing);
                                        }
                                        if outcome != WakeVerificationOutcome::Rejected {
                                            drop(keep_stream.take());
                                            stop_worker.store(true, Ordering::Relaxed);
                                            worker_alive.store(false, Ordering::Release);
                                            on_wake(outcome);
                                            return;
                                        }
                                    }
                                }
                                burst_16k.clear();
                            }
                        }
                    }
                }
                worker_alive.store(false, Ordering::Release);
            })?;

        Ok(Self {
            stop_flag,
            alive_flag,
            echo_mute_until_ms,
            _worker: Some(worker),
        })
    }

    pub fn is_alive(&self) -> bool {
        self.alive_flag.load(Ordering::Acquire) && !self.stop_flag.load(Ordering::Acquire)
    }

    pub fn suppress_echo_for(&self, millis: u64) {
        self.echo_mute_until_ms
            .store(now_ms().saturating_add(millis), Ordering::Relaxed);
    }
}

/// Synthesize a gentle 40 ms enveloped chime completely in-RAM (`0` bundled audio files).
pub fn play_soft_earcon(kind: &str) {
    let freq_hz = match kind {
        "wake" => 740.0_f32,
        "paste" => 587.3_f32,
        _ => 420.0_f32,
    };
    std::thread::spawn(move || {
        let host = cpal::default_host();
        let Some(dev) = host.default_output_device() else {
            return;
        };
        let Ok(cfg) = dev.default_output_config() else {
            return;
        };
        let rate = cfg.sample_rate() as f32;
        let chans = cfg.channels() as usize;
        let total_frames = (rate * 0.045) as usize;
        let mut cursor = 0usize;
        let stream_cfg: cpal::StreamConfig = cfg.into();
        let stream = match cfg.sample_format() {
            cpal::SampleFormat::F32 => dev.build_output_stream(
                stream_cfg,
                move |out: &mut [f32], _| {
                    for frame in out.chunks_mut(chans.max(1)) {
                        let sample = if cursor < total_frames {
                            let t = cursor as f32 / rate;
                            let progress = cursor as f32 / total_frames as f32;
                            let env = (std::f32::consts::PI * progress).sin();
                            cursor += 1;
                            0.065 * env * (2.0 * std::f32::consts::PI * freq_hz * t).sin()
                        } else {
                            0.0
                        };
                        for ch in frame {
                            *ch = sample;
                        }
                    }
                },
                |_| {},
                None,
            ),
            cpal::SampleFormat::I16 => dev.build_output_stream(
                stream_cfg,
                move |out: &mut [i16], _| {
                    for frame in out.chunks_mut(chans.max(1)) {
                        let sample = if cursor < total_frames {
                            let t = cursor as f32 / rate;
                            let progress = cursor as f32 / total_frames as f32;
                            let env = (std::f32::consts::PI * progress).sin();
                            cursor += 1;
                            (0.065
                                * env
                                * (2.0 * std::f32::consts::PI * freq_hz * t).sin()
                                * 32767.0) as i16
                        } else {
                            0
                        };
                        for ch in frame {
                            *ch = sample;
                        }
                    }
                },
                |_| {},
                None,
            ),
            _ => return,
        };
        if let Ok(s) = stream {
            if s.play().is_ok() {
                let start = Instant::now();
                while start.elapsed() < Duration::from_millis(65) {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    });
}

impl Drop for HandsFreeListener {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(worker) = self._worker.take() {
            if worker.thread().id() != std::thread::current().id() {
                let _ = worker.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_bluetooth_hfp_headsets_cleanly() {
        assert!(is_bluetooth_hfp_device("AirPods Pro Hands-Free"));
        assert!(is_bluetooth_hfp_device("Sakar's AirPods"));
        assert!(is_bluetooth_hfp_device("WH-1000XM5 Bluetooth"));
        assert!(!is_bluetooth_hfp_device("MacBook Air Microphone"));
        assert!(!is_bluetooth_hfp_device("Microphone Array (Realtek Audio)"));
    }

    #[test]
    fn dtw_matches_enrolled_wake_fingerprint_over_unrelated_audio() {
        // Synthesize two distinct vowel/pitch envelopes (wake phrase vs unrelated rhythm)
        let mut wake_a = Vec::with_capacity(12_800);
        let mut wake_b = Vec::with_capacity(12_800);
        let mut other = Vec::with_capacity(16_000);
        for i in 0..12_800 {
            let t = i as f32 / 16_000.0;
            let env = if t < 0.25 {
                0.25
            } else if t < 0.40 {
                0.08
            } else {
                0.35
            };
            let s1 = env
                * ((2.0 * std::f32::consts::PI * 220.0 * t).sin()
                    + 0.4 * (2.0 * std::f32::consts::PI * 880.0 * t).sin());
            let s2 = env
                * ((2.0 * std::f32::consts::PI * 228.0 * t).sin()
                    + 0.35 * (2.0 * std::f32::consts::PI * 860.0 * t).sin());
            wake_a.push(s1);
            wake_b.push(s2);
        }
        for i in 0..16_000 {
            let t = i as f32 / 16_000.0;
            let s = 0.22 * (2.0 * std::f32::consts::PI * 3_400.0 * t).sin();
            other.push(s);
        }

        let mut profile = WakeVoiceprintProfile::default();
        assert_eq!(enroll_wake_sample(&mut profile, &wake_a).unwrap(), 1);
        let sim_match = match_wake_profile(&profile, &wake_b);
        let sim_other = match_wake_profile(&profile, &other);
        assert!(
            sim_match > sim_other && sim_match > 0.70,
            "expected enrolled wake ({sim_match:.3}) > unrelated ({sim_other:.3})"
        );
    }

    #[test]
    fn extract_wake_fingerprint_isolates_speech_from_noisy_calibration() {
        // Simulate a 2.5s real calibration clip: 1.1s laptop noise (with 0.023 impulse spike) +
        // 0.65s spoken "Hey Fi/o" envelope + 0.75s trailing laptop noise.
        let mut noisy_clip = Vec::with_capacity(40_000);
        let mut seed: u32 = 0x91e1_0da5;
        for i in 0..40_000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
            let mut s = white * 0.0045;
            if i == 3_200 {
                s += 0.023;
            }
            if (17_600..28_000).contains(&i) {
                let t = (i - 17_600) as f32 / 16_000.0;
                s += 0.065
                    * ((2.0 * std::f32::consts::PI * 210.0 * t).sin()
                        + 0.45 * (2.0 * std::f32::consts::PI * 920.0 * t).sin());
            }
            noisy_clip.push(s);
        }

        let mut clean_burst = Vec::with_capacity(11_200);
        for i in 0..11_200 {
            let t = i as f32 / 16_000.0;
            let env = if (800..10_400).contains(&i) {
                0.05
            } else {
                0.0
            };
            clean_burst.push(
                env * ((2.0 * std::f32::consts::PI * 215.0 * t).sin()
                    + 0.45 * (2.0 * std::f32::consts::PI * 910.0 * t).sin()),
            );
        }

        let fp_noisy = extract_wake_fingerprint(&noisy_clip);
        assert!(
            fp_noisy.len() < 105 && fp_noisy.len() >= 45,
            "calibration fingerprint should isolate spoken word instead of padding 120 room-noise frames (got {})",
            fp_noisy.len()
        );
        let mut prof = WakeVoiceprintProfile::default();
        enroll_wake_sample(&mut prof, &noisy_clip).unwrap();
        let sim = match_wake_profile(&prof, &clean_burst);
        assert!(
            sim >= 0.65,
            "expected room-trimmed enrollment to match clean wake cleanly, got {sim:.3}"
        );
    }

    #[test]
    #[ignore = "audits real user wake_voiceprint.json and Stage-2 Parakeet on spoken Hey Fi/o"]
    fn live_wake_and_stage2_hey_filo_audit() {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        let app_support =
            std::path::PathBuf::from(home).join("Library/Application Support/com.filo.app");
        let vp_path = app_support.join("wake_voiceprint.json");
        if vp_path.exists() {
            let prof: WakeVoiceprintProfile =
                serde_json::from_slice(&fs::read(&vp_path).expect("read wake profile"))
                    .expect("parse wake profile");
            let lens: Vec<usize> = prof.templates.iter().map(Vec::len).collect();
            eprintln!(
                "LIVE USER WAKE PROFILE: templates={} lens={lens:?}",
                prof.templates.len()
            );
            for i in 0..prof.templates.len() {
                for j in (i + 1)..prof.templates.len() {
                    let s = dtw_wake_similarity(&prof.templates[i], &prof.templates[j]);
                    eprintln!("  pair ({i},{j}) dtw={s:.3}");
                }
            }
        }
        let models_dir = app_support.join("models");
        let engine = LocalAsrEngine::new(models_dir);
        if !engine.is_available() || !std::path::Path::new("/usr/bin/say").exists() {
            eprintln!("Skipping Parakeet Stage-2 live audit: models or say missing");
            return;
        }
        let tmp = tempfile::tempdir().expect("tempdir");
        for (tag, phrase, scale) in [
            ("wake_normal", "Hey filo", 0.14_f32),
            ("wake_whisper_scale", "Hey filo", 0.025_f32),
            (
                "wake_one_breath",
                "Hey filo find Q4 forecast model",
                0.14_f32,
            ),
            (
                "non_wake_chat",
                "Please send the email after lunch",
                0.14_f32,
            ),
        ] {
            let aiff = tmp.path().join(format!("{tag}.aiff"));
            let wav = tmp.path().join(format!("{tag}.wav"));
            assert!(std::process::Command::new("/usr/bin/say")
                .args(["-o", aiff.to_str().unwrap(), phrase])
                .status()
                .expect("say")
                .success());
            assert!(std::process::Command::new("/usr/bin/afconvert")
                .args([
                    "-f",
                    "WAVE",
                    "-d",
                    "LEF32@16000",
                    "-c",
                    "1",
                    aiff.to_str().unwrap(),
                    wav.to_str().unwrap()
                ])
                .status()
                .expect("afconvert")
                .success());
            let bytes = std::fs::read(&wav).unwrap();
            let pos = bytes.windows(4).position(|w| w == b"data").unwrap();
            let mut pcm: Vec<f32> = bytes[pos + 8..]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c) * scale)
                .collect();
            let mut seed: u32 = 0x1234_5678;
            for s in &mut pcm {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
                *s += white * 0.0045;
            }
            let raw_tx = engine
                .transcribe_with_hints_and_mode(&pcm, &[], "off")
                .unwrap_or_default();
            let stage2 = verify_wake_audio_stage2(&engine, &pcm, &[], "auto");
            eprintln!("[{tag}] scale={scale} raw_tx='{raw_tx}' -> stage2={stage2:?}");
        }
    }
}
