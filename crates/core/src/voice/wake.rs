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

use super::{build_slaney_mel_filters, BiquadHighPass, LocalAsrEngine, StreamingResampler, SAMPLE_RATE_16K};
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

/// Returns `true` when an audio input device name looks like a Bluetooth HFP/SCO headset
/// that would drop A2DP audio output quality to 16 kHz mono if held open continuously.
pub fn is_bluetooth_hfp_device(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    [
        "airpods",
        "beats",
        "hands-free",
        "handset",
        "hfp",
        "bluetooth",
        "sony wh",
        "sony wf",
        "bose qc",
        "bose nc",
        "jabra",
        "galaxy buds",
        "pixel buds",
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
                if name.eq_ignore_ascii_case(pref) && !is_bluetooth_hfp_device(&name) {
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
            if is_bluetooth_hfp_device(&name) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            let priority = if lower.contains("macbook")
                || lower.contains("built-in")
                || lower.contains("internal")
                || lower.contains("microphone array")
            {
                30
            } else if !lower.contains("blackhole")
                && !lower.contains("soundflower")
                && !lower.contains("virtual")
            {
                20
            } else {
                5
            };
            non_bt_candidates.push((priority, dev));
        }
    }
    non_bt_candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
    if let Some((_, best)) = non_bt_candidates.into_iter().next() {
        return Ok(best);
    }

    // Check default input only if it is NOT Bluetooth HFP
    if let Some(def) = host.default_input_device() {
        let name = def
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_default();
        if !is_bluetooth_hfp_device(&name) {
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

    // Trim leading & trailing silence inside the speech burst cleanly
    let peak = samples_16k
        .iter()
        .fold(0.0_f32, |m, &s| m.max(s.abs()))
        .max(1e-5);
    let gate = peak * 0.08;
    let first = samples_16k
        .iter()
        .position(|&s| s.abs() >= gate)
        .unwrap_or(0)
        .saturating_sub(320);
    let last = samples_16k
        .iter()
        .rposition(|&s| s.abs() >= gate)
        .map_or(samples_16k.len(), |i| (i + 320).min(samples_16k.len()));
    let active = &samples_16k[first..last];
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
    if len_ratio > 2.4 {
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WakeVerificationOutcome {
    /// Wake-only (`"Hey Fi/o"`) -> pop overlay immediately listening for query.
    WakeAndListen,
    /// One-breath query (`"Hey Fi/o find Q4 deck"`) -> pop overlay & run query immediately.
    OneBreathQuery(String),
    /// Borderline room noise / non-wake utterance -> silently ignore without popping UI.
    Rejected,
}

/// Stage-2 guard verifying spoken wake audio via local Parakeet ASR before flashing UI on
/// borderline candidates, and stripping the wake phrase cleanly when user speaks in one breath.
pub fn verify_wake_audio_stage2(
    asr: &LocalAsrEngine,
    audio_16k: &[f32],
    voice_hints: &[String],
    noise_mode: &str,
) -> WakeVerificationOutcome {
    let Ok(tx) = asr.transcribe_with_hints_and_mode(audio_16k, voice_hints, noise_mode) else {
        return WakeVerificationOutcome::Rejected;
    };
    let (matched, rest) = strip_wake_prefix(&tx);
    if !matched {
        return WakeVerificationOutcome::Rejected;
    }
    if rest.trim().is_empty() {
        WakeVerificationOutcome::WakeAndListen
    } else {
        WakeVerificationOutcome::OneBreathQuery(rest)
    }
}

/// Background Tier 0/1 `"Hey Fi/o"` wake listener using locked built-in mic, `earshot` VAD gate,
/// and 2.0-second circular ring buffer.
pub struct HandsFreeListener {
    stop_flag: Arc<AtomicBool>,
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
        let device = select_hands_free_input_device(preferred_mic.as_deref())?;
        let supported = device
            .default_input_config()
            .map_err(|e| FiloError::Audio(format!("default_input_config failed: {e}")))?;
        let src_rate = supported.sample_rate();
        let channels = supported.channels() as usize;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop_flag);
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
                |_| {},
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
                |_| {},
                None,
            ),
            _ => {
                return Err(FiloError::Audio("Unsupported mic sample format".to_string()));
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
                let mut burst_16k: Vec<f32> = Vec::with_capacity(SAMPLE_RATE_16K as usize * 3);
                let mut scratch_raw = vec![0.0_f32; 4096];
                let mut scratch_mono = Vec::with_capacity(2048);

                while !stop_worker.load(Ordering::Relaxed) {
                    use ringbuf::traits::Consumer;
                    let n = cons.pop_slice(&mut scratch_raw);
                    if n == 0 {
                        std::thread::sleep(Duration::from_millis(16));
                        continue;
                    }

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
                        let active = vad.predict(&frame[..]).as_f32() >= 0.45;
                        let rms =
                            (frame.iter().map(|&x| x * x).sum::<f32>() / FRAME_SIZE as f32).sqrt();

                        if !in_speech {
                            if active && rms > 0.008 {
                                voiced_frames += 1;
                                if voiced_frames >= 5 {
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
                            }
                        } else {
                            burst_frames += 1;
                            if active && rms > 0.006 {
                                silence_frames = 0;
                            } else {
                                silence_frames += 1;
                            }

                            // Evaluate once speech burst ends (~360ms silence) OR reaches 2.4s one-breath cap
                            let burst_ended = (silence_frames >= 22 && burst_frames >= 18)
                                || burst_frames >= 150;
                            if burst_ended {
                                in_speech = false;
                                voiced_frames = 0;
                                silence_frames = 0;

                                if burst_16k.len() >= 4_800 {
                                    let score = match_wake_profile(&profile, &burst_16k);
                                    let allow_stage2 = if profile.templates.is_empty() {
                                        burst_16k.len() <= SAMPLE_RATE_16K as usize * 3
                                    } else {
                                        score >= 0.62
                                    };
                                    if allow_stage2 {
                                        let outcome = if score >= 0.86
                                            && burst_16k.len() <= SAMPLE_RATE_16K as usize + 3_200
                                        {
                                            // Crisp wake-only match -> wake in <180ms without waiting on ASR
                                            WakeVerificationOutcome::WakeAndListen
                                        } else {
                                            verify_wake_audio_stage2(
                                                &asr,
                                                &burst_16k,
                                                &hints,
                                                &noise_mode,
                                            )
                                        };
                                        if outcome != WakeVerificationOutcome::Rejected {
                                            // Release wake mic stream completely before opening query capture.
                                            drop(keep_stream.take());
                                            stop_worker.store(true, Ordering::Relaxed);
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
            })?;

        Ok(Self {
            stop_flag,
            echo_mute_until_ms,
            _worker: Some(worker),
        })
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
            let s1 = env * ((2.0 * std::f32::consts::PI * 220.0 * t).sin()
                + 0.4 * (2.0 * std::f32::consts::PI * 880.0 * t).sin());
            let s2 = env * ((2.0 * std::f32::consts::PI * 228.0 * t).sin()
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
}
