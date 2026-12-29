//! Local on-device voice capture (`ringbuf` lock-free CoreAudio stream + `nnnoiseless`
//! RNNoise neural denoiser + `rubato` FFT polyphase resampling + near-field foreground
//! `VoiceEndpointer`) and SOTA offline ONNX ASR (NVIDIA Parakeet TDT-CTC 110M INT8 with
//! CTC prefix beam search + domain lexicon biasing and Moonshine V2 compatibility fallback).

use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use earshot::{Detector, FRAME_SIZE};
use nnnoiseless::DenoiseState;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::{DynValue, Tensor};
use realfft::RealFftPlanner;
use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::HeapRb;
use rubato::{FftFixedIn, Resampler};
use serde::{Deserialize, Serialize};
use tokenizers::{DecodeOptions, Tokenizer};

use crate::models::{models_status, moonshine_ready, parakeet_ready, PARAKEET_MODEL_DIR};
use crate::shared_ort_env;
use crate::worker::MlWorkerClient;
use crate::{FiloError, Result};

pub mod wake;

/// Canonical compact (~126 MB) offline neural ASR model identifier.
pub const ASR_MODEL_ID: &str = PARAKEET_MODEL_DIR;

/// Option A idle TTL (seconds): 45s for embeddings and 90s for high-accuracy ASR cache.
pub const ONNX_IDLE_TTL_SECS: u64 = 45;
const ASR_IDLE_TTL_SECS: u64 = 90;

/// Default push-to-talk trigger key when overlay is focused (requires zero extra OS permissions).
pub const DEFAULT_VOICE_TRIGGER: &str = "Tab";

pub const SAMPLE_RATE_16K: u32 = 16_000;
const RNN_SAMPLE_RATE: u32 = 48_000;
const RNN_FRAME_SIZE: usize = DenoiseState::FRAME_SIZE;
const BOS_TOKEN_ID: i64 = 1;
const EOS_TOKEN_ID: i64 = 2;

/// Number of dense 16 ms frames (~80 ms) required to confirm near-field speech onset without false-triggering on room air.
const MIN_VOICED_FRAMES: usize = 5;
/// Number of consecutive non-foreground 16 ms frames (~736 ms) before auto-stopping.
const SILENCE_HANGOVER_FRAMES: usize = 46;
/// Minimum capture window (~992 ms) before VAD auto-stop can fire, preventing instant cutoff.
const MIN_CAPTURE_BEFORE_AUTOSTOP_FRAMES: usize = 62;
/// Maximum idle wait (~6.4 s) if the user never speaks at all after waking the mic.
const IDLE_NO_SPEECH_TIMEOUT_FRAMES: usize = 400;
/// Maximum capture length (14 s = 875 × 16 ms frames).
const MAX_UTTERANCE_FRAMES: usize = 875;

/// Second-order Butterworth high-pass filter removing DC offset, HVAC rumble, and desk thuds (<80 Hz).
pub struct BiquadHighPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadHighPass {
    pub fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate.max(1.0)).clamp(0.002, 0.40);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * std::f32::consts::SQRT_2);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: -(1.0 + cos_w) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Suppresses brief mechanical keyboard clicks (e.g. `Tab` trigger impulse right next to MacBook mic)
/// while leaving sustained vowels untouched so global gain normalization isn't crushed by a spike.
struct TransientDeSpiker {
    env_rms: f32,
    max_spike_samples: usize,
    spike_run: usize,
}

impl TransientDeSpiker {
    fn new(sample_rate: u32) -> Self {
        Self {
            env_rms: 0.008,
            max_spike_samples: ((sample_rate as usize) / 250).max(32), // ~4 ms
            spike_run: 0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let abs_x = x.abs();
        let cap = (self.env_rms * 7.5).clamp(0.18, 0.85);
        if abs_x > cap && self.spike_run < self.max_spike_samples {
            self.spike_run += 1;
            return x.signum() * cap;
        }
        self.spike_run = 0;
        self.env_rms = self.env_rms * 0.997 + abs_x * 0.003;
        x
    }
}

/// Streaming 48 kHz RNNoise neural denoiser (`nnnoiseless`) producing clean 16 kHz PCM
/// paired with per-10ms neural speech probabilities (`vad_prob`).
pub struct RnnoiseFrontend {
    hpf: BiquadHighPass,
    despiker: TransientDeSpiker,
    to_48k: StreamingResampler,
    from_48k: StreamingResampler,
    denoise: Box<DenoiseState<'static>>,
    pending_48k: Vec<f32>,
    in_480: [f32; RNN_FRAME_SIZE],
    out_480: [f32; RNN_FRAME_SIZE],
    scratch_native: Vec<f32>,
    denoised_48k: Vec<f32>,
    first_frame_done: bool,
}

impl RnnoiseFrontend {
    pub fn new(src_rate: u32) -> Self {
        let rate = src_rate.max(8_000);
        Self {
            hpf: BiquadHighPass::new(rate as f32, 80.0),
            despiker: TransientDeSpiker::new(rate),
            to_48k: StreamingResampler::new(rate, RNN_SAMPLE_RATE),
            from_48k: StreamingResampler::new(RNN_SAMPLE_RATE, SAMPLE_RATE_16K),
            denoise: DenoiseState::new(),
            pending_48k: Vec::with_capacity(RNN_FRAME_SIZE * 4),
            in_480: [0.0; RNN_FRAME_SIZE],
            out_480: [0.0; RNN_FRAME_SIZE],
            scratch_native: Vec::with_capacity(4096),
            denoised_48k: Vec::with_capacity(4800),
            first_frame_done: false,
        }
    }

    /// Filter, neural-denoise at 48 kHz, and downsample to 16 kHz mono along with per-sample
    /// interpolated RNNoise speech probabilities (`0.0..=1.0`).
    pub fn push_mono(&mut self, mono: &[f32]) -> (Vec<f32>, Vec<f32>) {
        if mono.is_empty() {
            return (Vec::new(), Vec::new());
        }
        self.scratch_native.clear();
        self.scratch_native.reserve(mono.len());
        for &s in mono {
            let hp = self.hpf.process(s);
            let clean = self.despiker.process(hp);
            self.scratch_native.push(clean);
        }

        let pcm_48k = self.to_48k.push_mono(&self.scratch_native);
        self.pending_48k.extend_from_slice(&pcm_48k);
        self.process_pending_48k()
    }

    fn process_pending_48k(&mut self) -> (Vec<f32>, Vec<f32>) {
        self.denoised_48k.clear();
        let mut frame_probs = Vec::new();
        while self.pending_48k.len() >= RNN_FRAME_SIZE {
            for (dst, &src) in self
                .in_480
                .iter_mut()
                .zip(self.pending_48k[..RNN_FRAME_SIZE].iter())
            {
                *dst = (src * 32768.0).clamp(-32768.0, 32767.0);
            }
            let prob = self.denoise.process_frame(&mut self.out_480, &self.in_480);
            frame_probs.push(prob);
            if !self.first_frame_done {
                self.first_frame_done = true;
                // Smoothly cross-fade the first 10ms RNNoise startup transient to avoid clicks.
                for (i, &s) in self.out_480.iter().enumerate() {
                    let fade = (i as f32) / (RNN_FRAME_SIZE as f32);
                    self.denoised_48k
                        .push((s * fade / 32768.0).clamp(-1.0, 1.0));
                }
            } else {
                for &s in &self.out_480 {
                    self.denoised_48k.push((s / 32768.0).clamp(-1.0, 1.0));
                }
            }
            self.pending_48k.drain(..RNN_FRAME_SIZE);
        }

        if self.denoised_48k.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let out_16k = self.from_48k.push_mono(&self.denoised_48k);
        let sample_probs = expand_frame_probs_to_samples(&frame_probs, out_16k.len());
        (out_16k, sample_probs)
    }

    /// Flush residual buffered samples through RNNoise and downsampler cleanly.
    pub fn flush(&mut self) -> (Vec<f32>, Vec<f32>) {
        let mut tail_48k = self.to_48k.flush();
        self.pending_48k.append(&mut tail_48k);
        let rem = self.pending_48k.len();
        let mut out_16k = Vec::new();
        let mut frame_probs = Vec::new();

        if rem >= RNN_FRAME_SIZE {
            let (mid_16k, mid_probs) = self.process_pending_48k();
            out_16k.extend_from_slice(&mid_16k);
            frame_probs.extend_from_slice(&mid_probs);
        }

        let rem_final = self.pending_48k.len();
        if rem_final > 0 {
            self.in_480.fill(0.0);
            for (dst, &src) in self.in_480.iter_mut().zip(self.pending_48k.iter()) {
                *dst = (src * 32768.0).clamp(-32768.0, 32767.0);
            }
            let prob = self.denoise.process_frame(&mut self.out_480, &self.in_480);
            let prior_48k = self.from_48k.pending_len();
            let valid_16k = ((rem_final + prior_48k) * SAMPLE_RATE_16K as usize)
                .div_ceil(RNN_SAMPLE_RATE as usize);
            let partial_48k: Vec<f32> = self.out_480[..rem_final]
                .iter()
                .map(|&s| (s / 32768.0).clamp(-1.0, 1.0))
                .collect();
            self.pending_48k.clear();

            let mut pushed = self.from_48k.push_mono(&partial_48k);
            pushed.extend_from_slice(&self.from_48k.flush());
            if valid_16k > 0 {
                pushed.truncate(valid_16k.min(pushed.len()));
            }
            let p_len = pushed.len();
            out_16k.extend_from_slice(&pushed);
            frame_probs.extend(std::iter::repeat_n(prob, p_len));
        } else {
            let flushed = self.from_48k.flush();
            let p_len = flushed.len();
            out_16k.extend_from_slice(&flushed);
            frame_probs.extend(std::iter::repeat_n(0.0, p_len));
        }

        (out_16k, frame_probs)
    }
}

fn expand_frame_probs_to_samples(frame_probs: &[f32], num_samples: usize) -> Vec<f32> {
    if num_samples == 0 || frame_probs.is_empty() {
        return vec![0.0; num_samples];
    }
    let mut out = Vec::with_capacity(num_samples);
    let nf = frame_probs.len();
    for i in 0..num_samples {
        let idx = ((i * nf) / num_samples).min(nf - 1);
        out.push(frame_probs[idx]);
    }
    out
}

/// Apply Filo's full 80 Hz high-pass + AGC-safe RNNoise neural denoiser + percentile
/// foreground gate to an existing 16 kHz mono buffer (for offline evaluation, WAV tests, and
/// noisy/crowded recordings).
pub fn denoise_16k_audio(samples_16k: &[f32]) -> Vec<f32> {
    if samples_16k.is_empty() {
        return Vec::new();
    }
    // Pre-gain quiet recordings before RNNoise so soft laptop speech stays in RNNoise's active band.
    let mut win_rms: Vec<f32> = samples_16k
        .chunks(160)
        .map(|c| (c.iter().map(|&s| s * s).sum::<f32>() / c.len() as f32).sqrt())
        .filter(|&r| r > 1e-5)
        .collect();
    let gain = if win_rms.is_empty() {
        1.0
    } else {
        win_rms.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p90 = win_rms[((win_rms.len() - 1) * 90) / 100];
        (0.12 / p90.max(0.008)).clamp(1.0, 12.0)
    };
    let mut frontend = RnnoiseFrontend::new(SAMPLE_RATE_16K);
    let mut denoised = Vec::with_capacity(samples_16k.len());
    let mut scaled_chunk = Vec::with_capacity(1600);
    for chunk in samples_16k.chunks(1600) {
        scaled_chunk.clear();
        for &s in chunk {
            scaled_chunk.push((s * gain).clamp(-0.98, 0.98));
        }
        let (out, _) = frontend.push_mono(&scaled_chunk);
        denoised.extend_from_slice(&out);
    }
    let (tail, _) = frontend.flush();
    denoised.extend_from_slice(&tail);
    trim_and_normalize_speech(&denoised)
}

/// Second-order Butterworth low-pass filter fallback for non-FFT exotic rates.
pub struct BiquadLowPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadLowPass {
    pub fn new(sample_rate: f32, cutoff_hz: f32) -> Self {
        let omega = 2.0 * PI * (cutoff_hz / sample_rate).clamp(0.01, 0.45);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * std::f32::consts::SQRT_2);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w) * 0.5) / a0,
            b1: (1.0 - cos_w) / a0,
            b2: ((1.0 - cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

enum ResamplerBackend {
    Bypass,
    Fft {
        fft: Box<FftFixedIn<f32>>,
        chunk_in: usize,
        in_buf: Vec<Vec<f32>>,
        out_buf: Vec<Vec<f32>>,
    },
    LinearFallback {
        lowpass: Option<BiquadLowPass>,
        src_pos: f64,
    },
}

/// Stateful, zero-drop streaming resampler powered by `rubato::FftFixedIn` (polyphase FFT
/// antialiasing) with continuous residual framing across variable-size CoreAudio callbacks.
pub struct StreamingResampler {
    src_rate: u32,
    dst_rate: u32,
    pending: Vec<f32>,
    backend: ResamplerBackend,
}

impl StreamingResampler {
    pub fn new(src_rate: u32, dst_rate: u32) -> Self {
        let backend = if src_rate == dst_rate || src_rate == 0 || dst_rate == 0 {
            ResamplerBackend::Bypass
        } else {
            let chunk_in = ((src_rate as usize) / 100).clamp(160, 1024);
            match FftFixedIn::<f32>::new(src_rate as usize, dst_rate as usize, chunk_in, 2, 1) {
                Ok(fft) => {
                    let exact_in = fft.input_frames_max();
                    let in_buf = vec![vec![0.0_f32; exact_in]];
                    let out_buf = fft.output_buffer_allocate(true);
                    ResamplerBackend::Fft {
                        fft: Box::new(fft),
                        chunk_in: exact_in,
                        in_buf,
                        out_buf,
                    }
                }
                Err(_) => ResamplerBackend::LinearFallback {
                    lowpass: if src_rate > dst_rate {
                        Some(BiquadLowPass::new(src_rate as f32, dst_rate as f32 * 0.45))
                    } else {
                        None
                    },
                    src_pos: 0.0,
                },
            }
        };

        Self {
            src_rate,
            dst_rate,
            pending: Vec::with_capacity(4096),
            backend,
        }
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Push mono samples at `src_rate` and return continuous resampled audio at `dst_rate`.
    pub fn push_mono(&mut self, mono: &[f32]) -> Vec<f32> {
        if mono.is_empty() || self.src_rate == 0 || self.dst_rate == 0 {
            return Vec::new();
        }
        match &mut self.backend {
            ResamplerBackend::Bypass => mono.to_vec(),
            ResamplerBackend::Fft {
                fft,
                chunk_in,
                in_buf,
                out_buf,
            } => {
                self.pending.extend_from_slice(mono);
                let mut total_out = Vec::new();
                while self.pending.len() >= fft.input_frames_next() {
                    let needed = fft.input_frames_next().min(*chunk_in);
                    in_buf[0][..needed].copy_from_slice(&self.pending[..needed]);
                    let in_slices = [&in_buf[0][..needed]];
                    if let Ok((used, written)) = fft.process_into_buffer(&in_slices, out_buf, None)
                    {
                        total_out.extend_from_slice(&out_buf[0][..written]);
                        self.pending.drain(..used.min(self.pending.len()));
                    } else {
                        break;
                    }
                }
                total_out
            }
            ResamplerBackend::LinearFallback { lowpass, src_pos } => {
                self.pending.reserve(mono.len());
                match lowpass {
                    Some(lp) => {
                        for &s in mono {
                            self.pending.push(lp.process(s));
                        }
                    }
                    None => self.pending.extend_from_slice(mono),
                }
                let ratio = self.src_rate as f64 / self.dst_rate as f64;
                let len = self.pending.len();
                if len < 2 {
                    return Vec::new();
                }
                let mut out = Vec::with_capacity(((len as f64) / ratio) as usize + 2);
                while *src_pos + 1.0 < len as f64 {
                    let idx = src_pos.floor() as usize;
                    let frac = (*src_pos - idx as f64) as f32;
                    let s0 = self.pending[idx];
                    let s1 = self.pending[idx + 1];
                    out.push(s0 + (s1 - s0) * frac);
                    *src_pos += ratio;
                }
                let consumed = (src_pos.floor() as usize).min(len);
                if consumed > 0 {
                    self.pending.drain(..consumed);
                    *src_pos -= consumed as f64;
                }
                out
            }
        }
    }

    /// Flush residual samples (used on capture stop and offline helpers so tail syllables aren't clipped).
    pub fn flush(&mut self) -> Vec<f32> {
        if self.pending.is_empty() || self.src_rate == 0 || self.dst_rate == 0 {
            self.pending.clear();
            return Vec::new();
        }
        match &mut self.backend {
            ResamplerBackend::Bypass => {
                let mut out = Vec::new();
                std::mem::swap(&mut out, &mut self.pending);
                out
            }
            ResamplerBackend::Fft {
                fft,
                in_buf: _,
                out_buf,
                ..
            } => {
                let rem = self.pending.len();
                let mut expected_out = ((rem as f64) * (self.dst_rate as f64)
                    / (self.src_rate as f64))
                    .ceil() as usize;
                let in_slice = [&self.pending[..rem]];
                let mut out = Vec::new();
                if let Ok((_, written)) =
                    fft.process_partial_into_buffer(Some(&in_slice), out_buf, None)
                {
                    expected_out = expected_out.min(written);
                    out.extend_from_slice(&out_buf[0][..expected_out]);
                }
                self.pending.clear();
                out
            }
            ResamplerBackend::LinearFallback { src_pos, .. } => {
                let ratio = self.src_rate as f64 / self.dst_rate as f64;
                let len = self.pending.len();
                let mut out = Vec::new();
                while *src_pos < len as f64 {
                    let idx = (src_pos.floor() as usize).min(len - 1);
                    let frac = (*src_pos - idx as f64) as f32;
                    let s0 = self.pending[idx];
                    let s1 = self.pending.get(idx + 1).copied().unwrap_or(s0);
                    out.push(s0 + (s1 - s0) * frac);
                    *src_pos += ratio;
                }
                self.pending.clear();
                *src_pos = 0.0;
                out
            }
        }
    }
}

/// Real-time adaptive whisper gain & soft limiter for streaming speech frames (16 kHz mono).
///
/// Lifts quiet whispered laptop audio cleanly into ASR's sweet spot without amplifying
/// dead silence below the ambient noise floor or hard-clipping sudden key/cough transients.
pub struct StreamingWhisperAgc {
    env_rms: f32,
}

impl Default for StreamingWhisperAgc {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingWhisperAgc {
    pub fn new() -> Self {
        Self { env_rms: 0.004 }
    }

    pub fn process_into(&mut self, input: &[f32], noise_mode: &str, out: &mut Vec<f32>) {
        out.clear();
        if input.is_empty() {
            return;
        }
        out.reserve(input.len());
        let chunk_rms = (input.iter().map(|s| s * s).sum::<f32>() / input.len() as f32).sqrt();
        if chunk_rms > self.env_rms {
            self.env_rms = self.env_rms * 0.65 + chunk_rms * 0.35;
        } else {
            self.env_rms = self.env_rms * 0.96 + chunk_rms * 0.04;
        }

        let max_gain = if noise_mode.eq_ignore_ascii_case("off") {
            6.0_f32
        } else {
            16.0_f32
        };
        // Avoid boosting pure dead silence / digital room hiss below whisper threshold.
        let gain = if chunk_rms < 0.00018 {
            1.0
        } else {
            (0.075 / self.env_rms.max(0.00045)).clamp(1.0, max_gain)
        };

        for &s in input {
            let scaled = s * gain;
            // Smooth soft-knee compression prevents harsh clipping on loud consonant bursts.
            let limited = scaled / (1.0 + 0.35 * scaled.abs());
            out.push(limited.clamp(-0.96, 0.96));
        }
    }
}

/// Clean 16 kHz wideband voice capture + side-chain AGC-normalized RNNoise neural detector
/// + near-field foreground VAD auto-stop endpointer.
///
/// Crucially, `clean_hpf -> clean_despiker -> to_16k` emits unmangled 16 kHz speech directly
/// to Parakeet/Apple ASR so soft consonants (`-ed`, `-s`, `/f/`) are never suppressed by
/// aggressive RNNoise spectral gating, while an AGC-boosted `RnnoiseFrontend` side-chain
/// provides noise-robust neural speech probability (`rnn_vad`) for the endpointer.
pub struct VoiceEndpointer {
    detector: Detector,
    clean_hpf: BiquadHighPass,
    clean_despiker: TransientDeSpiker,
    to_16k: StreamingResampler,
    frontend: RnnoiseFrontend,
    src_rate: u32,
    auto_stop: bool,
    scratch_clean: Vec<f32>,
    pending_16k: Vec<f32>,
    pending_probs: Vec<f32>,
    sidechain_agc_buf: Vec<f32>,
    sidechain_env_rms: f32,
    voiced_frames: usize,
    silence_frames: usize,
    total_frames: usize,
    speech_started: bool,
    ambient_floor_rms: f32,
    foreground_peak_rms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VadStep {
    pub level: f32,
    pub speech_detected: bool,
    pub end_of_utterance: bool,
}

impl VoiceEndpointer {
    pub fn new(src_rate: u32) -> Self {
        Self::new_with_mode(src_rate, true)
    }

    pub fn new_with_mode(src_rate: u32, auto_stop: bool) -> Self {
        let rate = src_rate.max(8_000);
        Self {
            detector: Detector::default(),
            clean_hpf: BiquadHighPass::new(rate as f32, 80.0),
            clean_despiker: TransientDeSpiker::new(rate),
            to_16k: StreamingResampler::new(rate, SAMPLE_RATE_16K),
            frontend: RnnoiseFrontend::new(SAMPLE_RATE_16K),
            src_rate,
            auto_stop,
            scratch_clean: Vec::with_capacity(4096),
            pending_16k: Vec::with_capacity(FRAME_SIZE * 4),
            pending_probs: Vec::with_capacity(FRAME_SIZE * 4),
            sidechain_agc_buf: Vec::with_capacity(2048),
            sidechain_env_rms: 0.01,
            voiced_frames: 0,
            silence_frames: 0,
            total_frames: 0,
            speech_started: false,
            ambient_floor_rms: 0.002,
            foreground_peak_rms: 0.0,
        }
    }

    pub fn set_auto_stop(&mut self, auto_stop: bool) {
        self.auto_stop = auto_stop;
    }

    /// Downmix interleaved PCM into `dst` without reallocating when buffer already fits.
    pub fn downmix_mono_into(input: &[f32], channels: usize, dst: &mut Vec<f32>) {
        dst.clear();
        if input.is_empty() || channels == 0 {
            return;
        }
        if channels == 1 {
            dst.extend_from_slice(input);
            return;
        }
        dst.reserve(input.len() / channels);
        for frame in input.chunks_exact(channels) {
            dst.push(frame.iter().copied().sum::<f32>() / channels as f32);
        }
    }

    /// Convenience wrapper allocating a fresh mono `Vec<f32>`.
    pub fn downmix_mono(input: &[f32], channels: usize) -> Vec<f32> {
        let mut out = Vec::new();
        Self::downmix_mono_into(input, channels, &mut out);
        out
    }

    /// Filter (80 Hz HPF + key-click de-spiker), downsample to clean 16 kHz mono for ASR,
    /// and run side-chain AGC-normalized RNNoise + `earshot` dual-consensus VAD.
    pub fn push_mono(&mut self, mono: &[f32]) -> (Vec<f32>, VadStep) {
        if mono.is_empty() || self.src_rate == 0 {
            return (
                Vec::new(),
                VadStep {
                    level: 0.0,
                    speech_detected: self.speech_started,
                    end_of_utterance: false,
                },
            );
        }

        self.scratch_clean.clear();
        self.scratch_clean.reserve(mono.len());
        for &s in mono {
            let hp = self.clean_hpf.process(s);
            let clean = self.clean_despiker.process(hp);
            self.scratch_clean.push(clean);
        }

        let clean_16k = self.to_16k.push_mono(&self.scratch_clean);
        if clean_16k.is_empty() {
            return (
                Vec::new(),
                VadStep {
                    level: 0.0,
                    speech_detected: self.speech_started,
                    end_of_utterance: false,
                },
            );
        }

        // Feed an AGC-boosted copy to side-chain RNNoise so soft laptop speech stays in RNNoise's
        // optimal level range, while keeping `clean_16k` untouched for Parakeet / Apple Speech.
        let chunk_rms =
            (clean_16k.iter().map(|s| s * s).sum::<f32>() / clean_16k.len() as f32).sqrt();
        self.sidechain_env_rms = if chunk_rms > self.sidechain_env_rms {
            self.sidechain_env_rms * 0.70 + chunk_rms * 0.30
        } else {
            self.sidechain_env_rms * 0.96 + chunk_rms * 0.04
        };
        let sc_gain = (0.08 / self.sidechain_env_rms.max(0.002)).clamp(1.0, 10.0);
        self.sidechain_agc_buf.clear();
        self.sidechain_agc_buf.reserve(clean_16k.len());
        for &s in &clean_16k {
            self.sidechain_agc_buf
                .push((s * sc_gain).clamp(-0.95, 0.95));
        }

        let (_denoised_sc, raw_probs) = self.frontend.push_mono(&self.sidechain_agc_buf);
        let sample_probs = if raw_probs.is_empty() {
            vec![0.0_f32; clean_16k.len()]
        } else {
            expand_frame_probs_to_samples(&raw_probs, clean_16k.len())
        };
        let step = self.eval_16k(&clean_16k, &sample_probs);
        (clean_16k, step)
    }

    /// Flush residual clean 16 kHz resampler samples at the end of a recording.
    pub fn flush_16k(&mut self) -> Vec<f32> {
        self.to_16k.flush()
    }

    fn eval_16k(&mut self, samples_16k: &[f32], sample_probs: &[f32]) -> VadStep {
        let rms = if samples_16k.is_empty() {
            0.0
        } else {
            (samples_16k.iter().map(|s| s * s).sum::<f32>() / samples_16k.len() as f32).sqrt()
        };
        let level = (rms * 24.0).clamp(0.0, 1.0);

        self.pending_16k.extend_from_slice(samples_16k);
        if sample_probs.len() == samples_16k.len() {
            self.pending_probs.extend_from_slice(sample_probs);
        } else {
            self.pending_probs
                .extend(std::iter::repeat_n(0.0, samples_16k.len()));
        }
        let mut end_of_utterance = false;

        while self.pending_16k.len() >= FRAME_SIZE {
            let frame: [f32; FRAME_SIZE] = self.pending_16k[..FRAME_SIZE]
                .try_into()
                .expect("exact 256 samples");
            let rnn_vad = self.pending_probs[..FRAME_SIZE]
                .iter()
                .copied()
                .fold(0.0_f32, f32::max);
            self.pending_16k.drain(..FRAME_SIZE);
            self.pending_probs.drain(..FRAME_SIZE);
            self.total_frames += 1;

            let frame_rms = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME_SIZE as f32).sqrt();
            let earshot_score = self.detector.predict(&frame[..]).as_f32();

            // Skip frames 1..=4 (first ~64ms) when calibrating ambient noise floor so a Tab key
            // click or CoreAudio/Bluetooth wakeup click never poisons the baseline.
            if self.total_frames >= 5 && self.total_frames <= 14 && !self.speech_started {
                let weight = if self.total_frames == 5 { 0.70 } else { 0.25 };
                self.ambient_floor_rms =
                    self.ambient_floor_rms * (1.0 - weight) + frame_rms.min(0.025) * weight;
            }

            let quiet_room = self.ambient_floor_rms <= 0.008;
            let whisper_mode_rms = self.speech_started
                && quiet_room
                && self.foreground_peak_rms < self.ambient_floor_rms * 2.6;
            let fg_thresh = if self.speech_started {
                if whisper_mode_rms {
                    (self.foreground_peak_rms * 0.22)
                        .max(self.ambient_floor_rms * 1.15)
                        .clamp(0.00028, 0.045)
                } else {
                    (self.foreground_peak_rms * 0.25)
                        .max(self.ambient_floor_rms * 1.75)
                        .clamp(0.00028, 0.060)
                }
            } else if self.ambient_floor_rms <= 0.0015 {
                // In calm quiet rooms, unlock whisper-level voice onset without false-triggering air.
                (self.ambient_floor_rms * 1.65).clamp(0.00028, 0.045)
            } else if quiet_room {
                // In typical bedroom/office laptop rooms (<=0.008 RMS), whispering adds modest excess power.
                (self.ambient_floor_rms * 1.24).clamp(0.00055, 0.025)
            } else {
                // In louder/busy rooms (>0.008 RMS), require clear speaker foreground to prevent false cutoffs.
                (self.ambient_floor_rms * 1.65).clamp(0.0008, 0.045)
            };

            let detector_ok = if self.speech_started {
                earshot_score >= 0.30 || rnn_vad >= 0.42
            } else if self.ambient_floor_rms <= 0.0015 {
                (earshot_score >= 0.35 && rnn_vad >= 0.28)
                    || earshot_score >= 0.65
                    || rnn_vad >= 0.55
            } else if quiet_room {
                // Allow WebRTC subband detection alone when clear (covers unvoiced whispers lacking
                // periodic pitch), or joint Earshot + soft RNNoise agreement.
                (earshot_score >= 0.44 && rnn_vad >= 0.24) || earshot_score >= 0.58
            } else {
                // Loud/chaotic rooms (>0.008 RMS) require dual-VAD consensus so background bursts don't latch early.
                (earshot_score >= 0.48 && rnn_vad >= 0.38) || earshot_score >= 0.80
            };

            let is_foreground_speech = detector_ok && frame_rms >= fg_thresh;

            if is_foreground_speech {
                self.voiced_frames += 1;
                self.silence_frames = 0;
                if frame_rms > self.foreground_peak_rms {
                    self.foreground_peak_rms = self.foreground_peak_rms * 0.55 + frame_rms * 0.45;
                } else {
                    self.foreground_peak_rms = self.foreground_peak_rms * 0.992 + frame_rms * 0.008;
                }
                if self.voiced_frames >= MIN_VOICED_FRAMES {
                    self.speech_started = true;
                }
            } else {
                if !self.speech_started {
                    // Decay transient count on non-speech frames so scattered room clicks never accumulate.
                    self.voiced_frames = self.voiced_frames.saturating_sub(1);
                }
                if self.total_frames >= 5 {
                    if frame_rms < self.ambient_floor_rms {
                        self.ambient_floor_rms = self.ambient_floor_rms * 0.78 + frame_rms * 0.22;
                    } else {
                        let capped = frame_rms
                            .min(self.ambient_floor_rms * 1.8 + 0.004)
                            .min(0.025);
                        self.ambient_floor_rms = self.ambient_floor_rms * 0.97 + capped * 0.03;
                    }
                }
                if self.speech_started {
                    self.foreground_peak_rms *= 0.9985;
                    self.silence_frames += 1;
                    if self.auto_stop
                        && self.total_frames >= MIN_CAPTURE_BEFORE_AUTOSTOP_FRAMES
                        && self.silence_frames >= SILENCE_HANGOVER_FRAMES
                    {
                        end_of_utterance = true;
                    }
                } else if self.auto_stop && self.total_frames >= IDLE_NO_SPEECH_TIMEOUT_FRAMES {
                    // Idle timeout if mic stayed completely silent for ~6.4s without user speaking.
                    end_of_utterance = true;
                }
            }

            if self.total_frames >= MAX_UTTERANCE_FRAMES {
                end_of_utterance = true;
            }
        }

        VadStep {
            level,
            speech_detected: self.speech_started,
            end_of_utterance,
        }
    }

    /// Convert interleaved PCM -> RNNoise-denoised 16 kHz mono and evaluate near-field VAD.
    pub fn push_interleaved(&mut self, input: &[f32], channels: usize) -> (Vec<f32>, VadStep) {
        let mono = Self::downmix_mono(input, channels);
        self.push_mono(&mono)
    }

    pub fn speech_started(&self) -> bool {
        self.speech_started
    }
}

/// Stateless resampling helper preserved for utility/tests.
pub fn resample_to_16k_mono(input: &[f32], channels: usize, src_rate: u32) -> Vec<f32> {
    let mono = VoiceEndpointer::downmix_mono(input, channels);
    let mut r = StreamingResampler::new(src_rate, SAMPLE_RATE_16K);
    let mut out = r.push_mono(&mono);
    out.extend_from_slice(&r.flush());
    out
}

struct SpectralCleanerCache {
    fwd: Arc<dyn realfft::RealToComplex<f32>>,
    inv: Arc<dyn realfft::ComplexToReal<f32>>,
    hann: Vec<f32>,
}

fn spectral_cleaner_cache() -> &'static SpectralCleanerCache {
    static CACHE: OnceLock<SpectralCleanerCache> = OnceLock::new();
    CACHE.get_or_init(|| {
        const FFT_LEN: usize = 512;
        const WIN_LEN: usize = 400;
        let mut planner = RealFftPlanner::<f32>::new();
        let fwd = planner.plan_fft_forward(FFT_LEN);
        let inv = planner.plan_fft_inverse(FFT_LEN);
        let hann = (0..WIN_LEN)
            .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / WIN_LEN as f32).cos())
            .collect();
        SpectralCleanerCache { fwd, inv, hann }
    })
}

/// Gentle pitch-agnostic Wiener floor reduction (~max -7.5 dB stationary hum attenuation)
/// preserving unvoiced whisper formants while keeping low-energy speech above laptop noise.
fn spectral_floor_clean_16k(samples: &[f32]) -> Vec<f32> {
    const WIN_LEN: usize = 400;
    const HOP: usize = 160;
    const FFT_LEN: usize = 512;
    const BINS: usize = FFT_LEN / 2 + 1;
    if samples.len() < WIN_LEN + HOP {
        return samples.to_vec();
    }

    let cache = spectral_cleaner_cache();
    let num_frames = 1 + (samples.len() - WIN_LEN) / HOP;
    if num_frames < 5 {
        return samples.to_vec();
    }

    let mut time_buf = cache.fwd.make_input_vec();
    let mut freq_buf = cache.fwd.make_output_vec();
    let mut fwd_scratch = cache.fwd.make_scratch_vec();
    let mut inv_scratch = cache.inv.make_scratch_vec();

    let mut spectra = Vec::with_capacity(num_frames * BINS);
    let mut bin_pows = (0..BINS)
        .map(|_| Vec::<f32>::with_capacity(num_frames))
        .collect::<Vec<_>>();

    for f_idx in 0..num_frames {
        let start = f_idx * HOP;
        time_buf.fill(0.0);
        for i in 0..WIN_LEN {
            time_buf[i] = samples[start + i] * cache.hann[i];
        }
        if cache
            .fwd
            .process_with_scratch(&mut time_buf, &mut freq_buf, &mut fwd_scratch)
            .is_err()
        {
            return samples.to_vec();
        }
        for (b, c) in freq_buf.iter().enumerate() {
            spectra.push(*c);
            bin_pows[b].push(c.re * c.re + c.im * c.im);
        }
    }

    let mut noise_pow = [0.0_f32; BINS];
    for (b, col) in bin_pows.iter_mut().enumerate() {
        col.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        noise_pow[b] = col[((col.len() - 1) * 20) / 100];
    }

    let mut out = vec![0.0_f32; samples.len()];
    let mut ola = vec![0.0_f32; samples.len()];
    let mut raw_gain = [1.0_f32; BINS];
    let mut smooth_gain = [1.0_f32; BINS];
    let inv_fft_scale = 1.0 / FFT_LEN as f32;

    for f_idx in 0..num_frames {
        let frame_spec = &spectra[f_idx * BINS..(f_idx + 1) * BINS];
        for b in 0..BINS {
            let c = frame_spec[b];
            let p = c.re * c.re + c.im * c.im;
            raw_gain[b] = if p > 1e-12 {
                ((p - 0.80 * noise_pow[b]) / p).clamp(0.42, 1.0)
            } else {
                0.42
            };
        }
        for b in 0..BINS {
            let prev = raw_gain[b.saturating_sub(1)];
            let next = raw_gain[(b + 1).min(BINS - 1)];
            smooth_gain[b] = 0.2 * prev + 0.6 * raw_gain[b] + 0.2 * next;
            freq_buf[b] = frame_spec[b] * smooth_gain[b];
        }
        freq_buf[0].im = 0.0;
        freq_buf[BINS - 1].im = 0.0;
        if cache
            .inv
            .process_with_scratch(&mut freq_buf, &mut time_buf, &mut inv_scratch)
            .is_err()
        {
            return samples.to_vec();
        }
        let start = f_idx * HOP;
        for i in 0..WIN_LEN {
            let w = cache.hann[i];
            out[start + i] += time_buf[i] * inv_fft_scale * w;
            ola[start + i] += w * w;
        }
    }

    for (dst, (&src, &w2)) in out.iter_mut().zip(samples.iter().zip(ola.iter())) {
        *dst = if w2 > 1e-5 { *dst / w2 } else { src };
    }
    out
}

/// Trim excessive leading/trailing room silence, gently clean stationary laptop hum without harming
/// unvoiced whispers, and normalize active foreground speech toward healthy ASR RMS (~0.10).
pub fn trim_and_normalize_speech(samples: &[f32]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    const WIN: usize = 160; // 10 ms at 16 kHz
    const MARGIN_START: usize = 2_400; // 150 ms preserves leading fricatives cleanly
    const MARGIN_END: usize = 2_880; // 180 ms preserves final consonants cleanly

    let pre_rms: Vec<f32> = samples
        .chunks(WIN)
        .map(|chunk| (chunk.iter().map(|&s| s * s).sum::<f32>() / chunk.len() as f32).sqrt())
        .filter(|&r| r > 1e-5)
        .collect();
    let pre_p20 = if pre_rms.is_empty() {
        0.0
    } else {
        let mut s_rms = pre_rms;
        s_rms.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        s_rms[((s_rms.len() - 1) * 20) / 100]
    };
    let cleaned_owned;
    let working = if pre_p20 >= 0.0014 && samples.len() >= 1_600 {
        cleaned_owned = spectral_floor_clean_16k(samples);
        &cleaned_owned[..]
    } else {
        samples
    };

    let win_rms: Vec<f32> = working
        .chunks(WIN)
        .map(|chunk| (chunk.iter().map(|&s| s * s).sum::<f32>() / chunk.len() as f32).sqrt())
        .collect();
    if win_rms.is_empty() {
        return working.to_vec();
    }

    let mut non_zero: Vec<f32> = win_rms.iter().copied().filter(|&r| r > 1e-5).collect();
    let (ambient_rms, speech_ref_rms) = if non_zero.is_empty() {
        (0.0_f32, 0.0_f32)
    } else {
        non_zero.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p20 = non_zero[((non_zero.len() - 1) * 20) / 100];
        let p90 = non_zero[((non_zero.len() - 1) * 90) / 100];
        (p20, p90)
    };

    // Guard against both noisy rooms (elevated ambient_rms) and spike-contaminated buffers,
    // while keeping soft / whispered speech intact instead of crushing unvoiced formants.
    let quiet_floor = if ambient_rms <= 0.0012 {
        0.00028
    } else {
        0.0014
    };
    let snr_contrast = if ambient_rms > 1e-5 {
        speech_ref_rms / ambient_rms
    } else {
        10.0
    };
    let fg_thresh = if speech_ref_rms <= 1e-5 {
        quiet_floor
    } else if snr_contrast >= 3.2 {
        (speech_ref_rms * 0.13)
            .max(ambient_rms * 1.65)
            .max(quiet_floor)
            .min(speech_ref_rms * 0.42)
    } else {
        // Soft/whisper contrast: keep trim gentle so weak fricatives and breath vowels stay intact.
        (ambient_rms * 1.15)
            .max(quiet_floor)
            .min(speech_ref_rms * 0.65)
    };

    // Hold short pauses (~200ms) inside foreground speech so weak unstressed syllables stay intact
    let num_w = win_rms.len();
    let mut fg_mask = vec![false; num_w];
    for (i, &r) in win_rms.iter().enumerate() {
        if r >= fg_thresh {
            let lo = i.saturating_sub(8);
            let hi = (i + 12).min(num_w);
            for slot in &mut fg_mask[lo..hi] {
                *slot = true;
            }
        }
    }

    let first_active = fg_mask.iter().position(|&m| m).map(|idx| idx * WIN);
    let last_active = fg_mask
        .iter()
        .rposition(|&m| m)
        .map(|idx| ((idx + 1) * WIN).min(samples.len()));

    let (lo, hi) = match (first_active, last_active) {
        (Some(s), Some(e)) => (
            s.saturating_sub(MARGIN_START),
            (e + MARGIN_END).min(working.len()),
        ),
        _ => (0, working.len()),
    };
    let sliced = &working[lo..hi];
    let lo_win = lo / WIN;
    let hi_win = hi.div_ceil(WIN).min(num_w);

    let active_wins: Vec<f32> = (lo_win..hi_win)
        .filter(|&w| win_rms[w] >= fg_thresh)
        .map(|w| win_rms[w])
        .collect();
    let active_rms = if active_wins.is_empty() {
        (sliced.iter().map(|&s| s * s).sum::<f32>() / sliced.len().max(1) as f32).sqrt()
    } else {
        let sum_sq: f32 = active_wins.iter().map(|&r| r * r).sum();
        (sum_sq / active_wins.len() as f32).sqrt()
    };

    // Percentile magnitude peak ignores rogue 1ms spikes so normal speech receives full clean gain
    let mut abs_samples: Vec<f32> = sliced.iter().map(|&s| s.abs()).collect();
    let robust_peak = if abs_samples.is_empty() {
        0.0
    } else {
        abs_samples.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        abs_samples[((abs_samples.len() - 1) * 995) / 1000].max(active_rms * 2.5)
    };
    if active_rms <= 1e-6 || robust_peak <= 1e-6 {
        return sliced.to_vec();
    }

    let max_gain = if ambient_rms <= 0.0075 { 28.0 } else { 16.0 };
    let gain = (0.10 / active_rms)
        .clamp(1.0, max_gain)
        .min(0.90 / robust_peak);

    // Apply strong (-15 dB) attenuation only when foreground clearly stands above loud chatter;
    // keep a gentle -4 dB floor for soft speech / whispers so breathy syllables are never erased.
    let bg_floor_gate = if snr_contrast >= 3.2 { 0.22 } else { 0.62 };
    let mut out = Vec::with_capacity(sliced.len());
    let mut env_gain = 1.0_f32;
    for (rel_idx, &s) in sliced.iter().enumerate() {
        let abs_win = ((lo + rel_idx) / WIN).min(num_w - 1);
        let target_gate = if fg_mask[abs_win] { 1.0 } else { bg_floor_gate };
        env_gain = env_gain * 0.992 + target_gate * 0.008;
        let scaled = s * gain * env_gain;
        let limited = if scaled.abs() > 0.92 {
            scaled.signum() * (0.92 + 0.06 * ((scaled.abs() - 0.92) / 0.06).tanh())
        } else {
            scaled
        };
        out.push(limited);
    }
    out
}

struct LoadedParakeet110m {
    session: Session,
    input_signal_name: String,
    input_len_name: String,
    output_name: String,
    vocab: Vec<String>,
    blank_idx: usize,
    mel_filters: Vec<(usize, Vec<f32>)>,
    hann_window: Vec<f32>,
    last_used: Instant,
}

struct LoadedMoonshine {
    encoder: Session,
    decoder: Session,
    tokenizer: Tokenizer,
    last_used: Instant,
}

enum LoadedAsrBackend {
    Parakeet110m(LoadedParakeet110m),
    Moonshine(LoadedMoonshine),
}

impl LoadedAsrBackend {
    fn last_used(&self) -> Instant {
        match self {
            Self::Parakeet110m(p) => p.last_used,
            Self::Moonshine(m) => m.last_used,
        }
    }
}

/// Lazy-loading compact offline ONNX ASR engine preferring NVIDIA Parakeet 110M INT8
/// (~126 MB, 36k hours trained) with optional `--ml-worker` process isolation and Moonshine V2 fallback.
pub struct LocalAsrEngine {
    models_dir: PathBuf,
    state: Mutex<Option<LoadedAsrBackend>>,
    worker: Option<Arc<MlWorkerClient>>,
    warming: AtomicBool,
    ttl: Duration,
}

/// Backwards-compatible alias for desktop and tests.
pub type MoonshineAsrEngine = LocalAsrEngine;

#[inline]
fn mel_scale_slaney(hz: f32) -> f32 {
    if hz < 1000.0 {
        3.0 * hz / 200.0
    } else {
        15.0 + 27.0 * (hz / 1000.0).ln() / 6.4_f32.ln()
    }
}

#[inline]
fn inv_mel_scale_slaney(mel: f32) -> f32 {
    if mel < 15.0 {
        200.0 * mel / 3.0
    } else {
        1000.0 * ((mel - 15.0) * (6.4_f32.ln() / 27.0)).exp()
    }
}

fn build_slaney_mel_filters(
    num_bins: usize,
    fft_size: usize,
    sample_rate: f32,
) -> Vec<(usize, Vec<f32>)> {
    let num_fft_bins = fft_size / 2;
    let fft_bin_width = sample_rate / fft_size as f32;
    let mel_low = mel_scale_slaney(0.0);
    let mel_high = mel_scale_slaney(sample_rate * 0.5);
    let mel_delta = (mel_high - mel_low) / (num_bins + 1) as f32;

    let mut banks = Vec::with_capacity(num_bins);
    for bin in 0..num_bins {
        let left_hz = inv_mel_scale_slaney(mel_low + bin as f32 * mel_delta);
        let center_hz = inv_mel_scale_slaney(mel_low + (bin + 1) as f32 * mel_delta);
        let right_hz = inv_mel_scale_slaney(mel_low + (bin + 2) as f32 * mel_delta);
        let slaney_norm = 2.0 / (right_hz - left_hz);

        let mut first_idx = None;
        let mut last_idx = 0usize;
        let mut weights = vec![0.0_f32; num_fft_bins + 1];
        for (i, slot) in weights.iter_mut().enumerate() {
            let hz = fft_bin_width * i as f32;
            if hz > left_hz && hz < right_hz {
                let tri = if hz <= center_hz {
                    (hz - left_hz) / (center_hz - left_hz)
                } else {
                    (right_hz - hz) / (right_hz - center_hz)
                };
                *slot = tri * slaney_norm;
                if first_idx.is_none() {
                    first_idx = Some(i);
                }
                last_idx = i;
            }
        }
        match first_idx {
            Some(start) if last_idx >= start => {
                banks.push((start, weights[start..=last_idx].to_vec()));
            }
            _ => banks.push((0, Vec::new())),
        }
    }
    banks
}

fn compute_nemo_fbank80(
    samples: &[f32],
    mel_filters: &[(usize, Vec<f32>)],
    hann_window: &[f32],
) -> (Vec<f32>, usize) {
    const FRAME_LEN: usize = 400;
    const FRAME_SHIFT: usize = 160;
    const FFT_LEN: usize = 512;
    const NUM_BINS: usize = 80;
    const LOG_ZERO_GUARD: f32 = 5.960_464_5e-8; // 2^-24 matching NeMo AudioToMelSpectrogramPreprocessor
    const PAD_EDGE: usize = FFT_LEN / 2;

    if samples.len() < FRAME_LEN {
        return (Vec::new(), 0);
    }

    // Continuous signal preemphasis (matching NeMo `preemph = 0.97`) + center=True zero padding.
    let mut preemph = Vec::with_capacity(samples.len() + PAD_EDGE * 2);
    preemph.resize(PAD_EDGE, 0.0);
    preemph.push(samples[0] * (1.0 - 0.97));
    for i in 1..samples.len() {
        preemph.push(samples[i] - 0.97 * samples[i - 1]);
    }
    preemph.resize(preemph.len() + PAD_EDGE, 0.0);

    let num_frames = 1 + (preemph.len() - FFT_LEN) / FRAME_SHIFT;
    let rfft = &spectral_cleaner_cache().fwd;
    let mut time_buf = rfft.make_input_vec();
    let mut freq_buf = rfft.make_output_vec();
    let mut scratch = rfft.make_scratch_vec();
    let mut power = vec![0.0_f32; FFT_LEN / 2 + 1];

    // Layout: [NUM_BINS, num_frames] directly matching ONNX input [1, 80, T].
    let mut out = vec![0.0_f32; NUM_BINS * num_frames];

    for frame_idx in 0..num_frames {
        let start = frame_idx * FRAME_SHIFT;
        let win_slice = &preemph
            [start + (FFT_LEN - FRAME_LEN) / 2..start + (FFT_LEN - FRAME_LEN) / 2 + FRAME_LEN];
        time_buf.fill(0.0);
        for i in 0..FRAME_LEN {
            time_buf[i] = win_slice[i] * hann_window[i];
        }

        if rfft
            .process_with_scratch(&mut time_buf, &mut freq_buf, &mut scratch)
            .is_err()
        {
            return (Vec::new(), 0);
        }

        for (k, c) in freq_buf.iter().enumerate() {
            power[k] = c.re * c.re + c.im * c.im;
        }

        for (bin_idx, (offset, weights)) in mel_filters.iter().enumerate() {
            let mut energy = 0.0_f32;
            for (j, &w) in weights.iter().enumerate() {
                energy += power[*offset + j] * w;
            }
            out[bin_idx * num_frames + frame_idx] = (energy + LOG_ZERO_GUARD).ln();
        }
    }

    // Per-feature standardization across time frames (Bessel-corrected std matching PyTorch).
    let denom_var = num_frames.saturating_sub(1).max(1) as f32;
    for bin_idx in 0..NUM_BINS {
        let row = &mut out[bin_idx * num_frames..(bin_idx + 1) * num_frames];
        let mean = row.iter().sum::<f32>() / num_frames as f32;
        let var = row.iter().map(|&v| (v - mean) * (v - mean)).sum::<f32>() / denom_var;
        let std = var.sqrt() + 1e-5;
        for v in row.iter_mut() {
            *v = (*v - mean) / std;
        }
    }

    (out, num_frames)
}

/// Compact file-domain & user-filename lexical prior for Parakeet CTC prefix beam search.
struct DomainVoiceLexicon {
    core_words: HashSet<String>,
    hint_words: HashSet<String>,
    prefixes: HashSet<String>,
}

impl DomainVoiceLexicon {
    fn from_hints(context_hints: &[String]) -> Self {
        const CORE_DOMAIN_TERMS: &[&str] = &[
            "excel",
            "xlsx",
            "spreadsheet",
            "spreadsheets",
            "markdown",
            "pdf",
            "pdfs",
            "csv",
            "docx",
            "screenshot",
            "screenshots",
            "signed",
            "vendor",
            "agreement",
            "invoice",
            "invoices",
            "receipt",
            "receipts",
            "contract",
            "contracts",
            "budget",
            "ledger",
            "report",
            "presentation",
            "downloads",
            "desktop",
            "documents",
            "yesterday",
            "today",
            "latest",
            "recent",
            "recently",
            "edited",
            "modified",
            "find",
            "last",
            "file",
            "tech",
            "quarterly",
            "revenue",
            "planning",
            "architecture",
            "overview",
            "meeting",
            "standup",
            "resume",
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
            "txt",
            "pptx",
            "json",
        ];

        let mut core_words = HashSet::with_capacity(CORE_DOMAIN_TERMS.len());
        let mut hint_words = HashSet::new();
        let mut prefixes = HashSet::with_capacity(256);

        let mut insert_prefixes = |w: &str| {
            for (idx, ch) in w.char_indices() {
                let end = idx + ch.len_utf8();
                if end >= 2 {
                    prefixes.insert(w[..end].to_string());
                }
            }
        };

        for &w in CORE_DOMAIN_TERMS {
            core_words.insert(w.to_string());
            insert_prefixes(w);
        }

        for hint in context_hints.iter().take(120) {
            for tok in hint.split(|c: char| !c.is_alphanumeric()) {
                let lower = tok.trim().to_ascii_lowercase();
                if lower.len() >= 2 && !core_words.contains(&lower) && hint_words.len() < 260 {
                    insert_prefixes(&lower);
                    hint_words.insert(lower);
                }
            }
        }

        Self {
            core_words,
            hint_words,
            prefixes,
        }
    }

    fn completed_word_bonus(&self, word_lower: &str) -> f32 {
        if word_lower.is_empty() {
            return 0.0;
        }
        if matches!(
            word_lower,
            "excel" | "xlsx" | "markdown" | "pdf" | "csv" | "docx"
        ) {
            1.45
        } else if self.hint_words.contains(word_lower) {
            1.15
        } else if self.core_words.contains(word_lower) {
            1.10
        } else {
            0.0
        }
    }

    fn prefix_hold_bonus(&self, partial_lower: &str) -> f32 {
        if partial_lower.len() >= 2 && self.prefixes.contains(partial_lower) {
            0.30
        } else {
            0.0
        }
    }
}

#[inline]
fn log_add_exp(a: f32, b: f32) -> f32 {
    if a == f32::NEG_INFINITY {
        return b;
    }
    if b == f32::NEG_INFINITY {
        return a;
    }
    let (m, d) = if a >= b { (a, b - a) } else { (b, a - b) };
    m + d.exp().ln_1p()
}

fn trailing_word_lower(text: &str) -> String {
    text.rsplit(' ')
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase()
}

#[derive(Clone)]
struct CtcBeamState {
    tokens: Vec<usize>,
    text: String,
    p_blank: f32,
    p_non_blank: f32,
    finished_bonus: f32,
    pending_bonus: f32,
}

impl CtcBeamState {
    fn total_score(&self) -> f32 {
        log_add_exp(self.p_blank, self.p_non_blank) + self.finished_bonus + self.pending_bonus
    }

    fn finalized_score(&self, lexicon: &DomainVoiceLexicon) -> f32 {
        let last_word = trailing_word_lower(&self.text);
        log_add_exp(self.p_blank, self.p_non_blank)
            + self.finished_bonus
            + lexicon.completed_word_bonus(&last_word)
    }
}

fn ctc_prefix_beam_decode(
    logits: &[f32],
    t_out: usize,
    vocab_sz: usize,
    vocab: &[String],
    blank_idx: usize,
    lexicon: &DomainVoiceLexicon,
) -> String {
    const BEAM_WIDTH: usize = 16;
    const TOP_K_NON_BLANK: usize = 10;

    let mut row_logp = vec![0.0_f32; vocab_sz];
    let mut top_tokens: Vec<(usize, f32)> = Vec::with_capacity(TOP_K_NON_BLANK + 2);

    let mut beams: HashMap<Vec<usize>, CtcBeamState> = HashMap::with_capacity(BEAM_WIDTH * 2);
    beams.insert(
        Vec::new(),
        CtcBeamState {
            tokens: Vec::new(),
            text: String::new(),
            p_blank: 0.0,
            p_non_blank: f32::NEG_INFINITY,
            finished_bonus: 0.0,
            pending_bonus: 0.0,
        },
    );

    for t in 0..t_out {
        let row = &logits[t * vocab_sz..(t + 1) * vocab_sz];
        let max_v = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let sum_exp: f32 = row.iter().map(|&v| (v - max_v).exp()).sum();
        let lse = max_v + sum_exp.ln();
        for (dst, &v) in row_logp.iter_mut().zip(row.iter()) {
            *dst = v - lse;
        }

        let p_blk_t = row_logp.get(blank_idx).copied().unwrap_or(-10.0);

        // Select top non-blank token candidates at step `t` within 5.5 nats of step peak.
        top_tokens.clear();
        for (idx, &lp) in row_logp.iter().enumerate() {
            if idx == blank_idx {
                continue;
            }
            if top_tokens.len() < TOP_K_NON_BLANK {
                top_tokens.push((idx, lp));
                if top_tokens.len() == TOP_K_NON_BLANK {
                    top_tokens
                        .sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                }
            } else if lp > top_tokens[0].1 {
                top_tokens[0] = (idx, lp);
                top_tokens
                    .sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            }
        }
        let max_non_blk = top_tokens
            .iter()
            .map(|x| x.1)
            .fold(f32::NEG_INFINITY, f32::max);

        // Fast skip if frame is overwhelmingly blank (> 99.6% blank probability).
        let evaluate_non_blank = p_blk_t < -0.004 || max_non_blk > -5.5;
        let mut next_beams: HashMap<Vec<usize>, CtcBeamState> =
            HashMap::with_capacity(BEAM_WIDTH * 4);

        for state in beams.values() {
            let total_prev = log_add_exp(state.p_blank, state.p_non_blank);
            // 1. Blank transition keeps identical token prefix.
            let entry = next_beams
                .entry(state.tokens.clone())
                .or_insert_with(|| CtcBeamState {
                    tokens: state.tokens.clone(),
                    text: state.text.clone(),
                    p_blank: f32::NEG_INFINITY,
                    p_non_blank: f32::NEG_INFINITY,
                    finished_bonus: state.finished_bonus,
                    pending_bonus: state.pending_bonus,
                });
            entry.p_blank = log_add_exp(entry.p_blank, total_prev + p_blk_t);

            if !evaluate_non_blank {
                continue;
            }

            let last_tok = state.tokens.last().copied();
            for &(tok, lp) in &top_tokens {
                if lp < max_non_blk - 5.2 && lp < -6.5 {
                    continue;
                }
                if Some(tok) == last_tok {
                    // Case A: Repeating same token without blank keeps prefix (p_non_blank path).
                    if state.p_non_blank > f32::NEG_INFINITY {
                        let same_entry =
                            next_beams.entry(state.tokens.clone()).or_insert_with(|| {
                                CtcBeamState {
                                    tokens: state.tokens.clone(),
                                    text: state.text.clone(),
                                    p_blank: f32::NEG_INFINITY,
                                    p_non_blank: f32::NEG_INFINITY,
                                    finished_bonus: state.finished_bonus,
                                    pending_bonus: state.pending_bonus,
                                }
                            });
                        same_entry.p_non_blank =
                            log_add_exp(same_entry.p_non_blank, state.p_non_blank + lp);
                    }
                    // Case B: Repeating same token AFTER a blank emits a doubled token.
                    if state.p_blank > f32::NEG_INFINITY {
                        let piece = vocab.get(tok).map(String::as_str).unwrap_or("");
                        if piece == "<unk>" {
                            continue;
                        }
                        let mut ext_tokens = state.tokens.clone();
                        ext_tokens.push(tok);
                        let (new_text, fin_b, pend_b) =
                            advance_text_and_bonus(state, piece, lexicon);
                        let ext_entry =
                            next_beams
                                .entry(ext_tokens.clone())
                                .or_insert_with(|| CtcBeamState {
                                    tokens: ext_tokens,
                                    text: new_text,
                                    p_blank: f32::NEG_INFINITY,
                                    p_non_blank: f32::NEG_INFINITY,
                                    finished_bonus: fin_b,
                                    pending_bonus: pend_b,
                                });
                        ext_entry.p_non_blank =
                            log_add_exp(ext_entry.p_non_blank, state.p_blank + lp);
                    }
                } else {
                    let piece = vocab.get(tok).map(String::as_str).unwrap_or("");
                    if piece == "<unk>" {
                        continue;
                    }
                    let mut ext_tokens = state.tokens.clone();
                    ext_tokens.push(tok);
                    let (new_text, fin_b, pend_b) = advance_text_and_bonus(state, piece, lexicon);
                    let ext_entry =
                        next_beams
                            .entry(ext_tokens.clone())
                            .or_insert_with(|| CtcBeamState {
                                tokens: ext_tokens,
                                text: new_text,
                                p_blank: f32::NEG_INFINITY,
                                p_non_blank: f32::NEG_INFINITY,
                                finished_bonus: fin_b,
                                pending_bonus: pend_b,
                            });
                    ext_entry.p_non_blank = log_add_exp(ext_entry.p_non_blank, total_prev + lp);
                }
            }
        }

        let mut ranked: Vec<(Vec<usize>, CtcBeamState)> = next_beams.into_iter().collect();
        ranked.sort_by(|a, b| {
            b.1.total_score()
                .partial_cmp(&a.1.total_score())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked.truncate(BEAM_WIDTH);
        beams = ranked.into_iter().collect();
    }

    beams
        .into_values()
        .max_by(|a, b| {
            a.finalized_score(lexicon)
                .partial_cmp(&b.finalized_score(lexicon))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|b| b.text)
        .unwrap_or_default()
}

fn advance_text_and_bonus(
    state: &CtcBeamState,
    piece: &str,
    lexicon: &DomainVoiceLexicon,
) -> (String, f32, f32) {
    let mut new_text = String::with_capacity(state.text.len() + piece.len());
    new_text.push_str(&state.text);
    new_text.push_str(piece);

    let mut finished_bonus = state.finished_bonus;
    if piece.starts_with(' ') && !state.text.is_empty() {
        let prev_word = trailing_word_lower(&state.text);
        finished_bonus += lexicon.completed_word_bonus(&prev_word);
    }
    let cur_word = trailing_word_lower(&new_text);
    let pending_bonus = lexicon.prefix_hold_bonus(&cur_word);
    (new_text, finished_bonus, pending_bonus)
}

impl LocalAsrEngine {
    pub fn new(models_dir: impl AsRef<Path>) -> Self {
        Self {
            models_dir: models_dir.as_ref().to_path_buf(),
            state: Mutex::new(None),
            worker: None,
            warming: AtomicBool::new(false),
            ttl: Duration::from_secs(ASR_IDLE_TTL_SECS),
        }
    }

    /// Run voice ASR inside an isolated child process (`worker_exe --ml-worker`) that exits
    /// cleanly on idle TTL so macOS immediately reclaims all ONNX Runtime memory.
    pub fn with_worker(models_dir: impl AsRef<Path>, worker_exe: impl AsRef<Path>) -> Self {
        let dir = models_dir.as_ref().to_path_buf();
        let worker = Arc::new(MlWorkerClient::new(worker_exe, &dir, ASR_IDLE_TTL_SECS));
        Self {
            models_dir: dir,
            state: Mutex::new(None),
            worker: Some(worker),
            warming: AtomicBool::new(false),
            ttl: Duration::from_secs(ASR_IDLE_TTL_SECS),
        }
    }

    pub fn is_available(&self) -> bool {
        models_status(&self.models_dir).asr_ready || moonshine_ready(&self.models_dir)
    }

    pub fn active_model_label(&self) -> &'static str {
        if parakeet_ready(&self.models_dir) {
            "parakeet-tdt-ctc-110m"
        } else if moonshine_ready(&self.models_dir) {
            "moonshine-small-streaming-en"
        } else {
            "none"
        }
    }

    pub fn is_loaded(&self) -> bool {
        if let Some(ref w) = self.worker {
            return w.is_alive();
        }
        self.state.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Synchronously ensure ONNX session is loaded (used by `--ml-worker` pre-warm).
    pub fn warm_sync(&self) -> Result<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| FiloError::Model("ASR mutex poisoned".to_string()))?;
        if guard.is_none() {
            *guard = Some(self.load_sessions()?);
        }
        Ok(())
    }

    /// Trigger background ONNX model initialization off the critical path when voice wakes.
    pub fn warm_async(self: &Arc<Self>) {
        if let Some(ref w) = self.worker {
            if self.is_available() {
                w.warm_async(true);
            }
            return;
        }
        if self.is_loaded() || !self.is_available() || self.warming.swap(true, Ordering::AcqRel) {
            return;
        }
        let engine = Arc::clone(self);
        std::thread::Builder::new()
            .name("filo-asr-warm".to_string())
            .spawn(move || {
                if let Ok(mut guard) = engine.state.lock() {
                    if guard.is_none() {
                        if let Ok(loaded) = engine.load_sessions() {
                            *guard = Some(loaded);
                        }
                    }
                }
                engine.warming.store(false, Ordering::Release);
            })
            .ok();
    }

    pub fn maybe_unload_idle(&self) -> bool {
        if let Some(ref w) = self.worker {
            return w.maybe_unload_idle();
        }
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        if let Some(ref loaded) = *guard {
            if loaded.last_used().elapsed() >= self.ttl {
                *guard = None;
                return true;
            }
        }
        false
    }

    pub fn unload(&self) {
        if let Some(ref w) = self.worker {
            w.unload();
        }
        if let Ok(mut guard) = self.state.lock() {
            *guard = None;
        }
    }

    fn load_sessions(&self) -> Result<LoadedAsrBackend> {
        if parakeet_ready(&self.models_dir) {
            return self
                .load_parakeet_110m()
                .map(LoadedAsrBackend::Parakeet110m);
        }
        if moonshine_ready(&self.models_dir) {
            return self.load_moonshine().map(LoadedAsrBackend::Moonshine);
        }
        Err(FiloError::Model(
            "Local voice recognition model is not downloaded yet".to_string(),
        ))
    }

    fn load_parakeet_110m(&self) -> Result<LoadedParakeet110m> {
        let dir = self.models_dir.join(PARAKEET_MODEL_DIR);
        let model_path = dir.join("model.int8.onnx");
        let tokens_path = dir.join("tokens.txt");

        let tokens_raw = fs::read_to_string(&tokens_path)?;
        let mut vocab_pairs: Vec<(usize, String)> = Vec::new();
        let mut blank_idx_opt = None;
        for line in tokens_raw.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Some((tok, id_str)) = line.rsplit_once(' ') {
                if let Ok(id) = id_str.trim().parse::<usize>() {
                    if tok == "<blk>" {
                        blank_idx_opt = Some(id);
                    }
                    vocab_pairs.push((id, tok.replace('\u{2581}', " ")));
                }
            }
        }
        let blank_idx = blank_idx_opt.ok_or_else(|| {
            FiloError::Model("Parakeet tokens.txt missing mandatory <blk> token".to_string())
        })?;
        let max_id = vocab_pairs.iter().map(|(id, _)| *id).max().unwrap_or(0);
        let mut vocab = vec![String::new(); max_id + 1];
        for (id, tok) in vocab_pairs {
            vocab[id] = tok;
        }

        let intra_threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 4))
            .unwrap_or(2);
        let env = shared_ort_env()?;
        let session = Session::builder(env)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_memory_pattern(true)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_intra_threads(intra_threads)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .commit_from_file(&model_path)
            .map_err(|e| FiloError::Model(format!("Parakeet 110M load failed: {e}")))?;

        let input_signal_name = session
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .unwrap_or_else(|| "audio_signal".to_string());
        let input_len_name = session
            .inputs()
            .get(1)
            .map(|i| i.name().to_string())
            .unwrap_or_else(|| "length".to_string());
        let output_name = session
            .outputs()
            .first()
            .map(|o| o.name().to_string())
            .unwrap_or_else(|| "logprobs".to_string());

        let mel_filters = build_slaney_mel_filters(80, 512, SAMPLE_RATE_16K as f32);
        let hann_window: Vec<f32> = (0..400)
            .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / 400.0).cos())
            .collect();

        Ok(LoadedParakeet110m {
            session,
            input_signal_name,
            input_len_name,
            output_name,
            vocab,
            blank_idx,
            mel_filters,
            hann_window,
            last_used: Instant::now(),
        })
    }

    fn load_moonshine(&self) -> Result<LoadedMoonshine> {
        let enc_path = self
            .models_dir
            .join("moonshine-small-streaming-en/encoder_model_quantized.onnx");
        let dec_path = self
            .models_dir
            .join("moonshine-small-streaming-en/decoder_model_merged_quantized.onnx");
        let tok_path = self
            .models_dir
            .join("moonshine-small-streaming-en/tokenizer.json");

        let env = shared_ort_env()?;
        let encoder = Session::builder(env)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_memory_pattern(true)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_intra_threads(4)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .commit_from_file(&enc_path)
            .map_err(|e| FiloError::Model(e.to_string()))?;

        let decoder = Session::builder(env)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_memory_pattern(true)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_intra_threads(4)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .commit_from_file(&dec_path)
            .map_err(|e| FiloError::Model(e.to_string()))?;

        let tokenizer = tokenizers::from_file(&tok_path)
            .map_err(|e| FiloError::Model(format!("ASR tokenizer load error: {e}")))?;

        Ok(LoadedMoonshine {
            encoder,
            decoder,
            tokenizer,
            last_used: Instant::now(),
        })
    }

    /// Transcribe 16 kHz mono f32 audio into normalized file-search text completely offline.
    pub fn transcribe(&self, audio_16k: &[f32]) -> Result<String> {
        self.transcribe_with_hints(audio_16k, &[])
    }

    /// Transcribe 16 kHz mono f32 audio with contextual filename vocabulary hints
    /// biasing Parakeet CTC prefix beam search toward real local filenames and file types.
    pub fn transcribe_with_hints(
        &self,
        audio_16k: &[f32],
        context_hints: &[String],
    ) -> Result<String> {
        self.transcribe_with_hints_and_mode(audio_16k, context_hints, "auto")
    }

    /// Transcribe 16 kHz mono f32 audio with configurable noise cancellation mode:
    /// `"auto"` (clean high-pass in quiet rooms, AGC-normalized RNNoise when background noise >= 0.0015),
    /// `"always"` (always run RNNoise), or `"off"` (pure 80 Hz high-pass + trim only).
    pub fn transcribe_with_hints_and_mode(
        &self,
        audio_16k: &[f32],
        context_hints: &[String],
        noise_mode: &str,
    ) -> Result<String> {
        if audio_16k.len() < 2_000 {
            return Ok(String::new());
        }
        // Check peak 20ms speech window instead of whole-buffer average RMS so quiet laptop speech
        // preceded by 2-3s of room silence is never discarded as empty audio.
        let max_win_rms = audio_16k
            .chunks(320)
            .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
            .fold(0.0_f32, f32::max);
        if max_win_rms < 0.0008 {
            return Ok(String::new());
        }

        let conditioned = {
            let trimmed = trim_and_normalize_speech(audio_16k);
            let mode = noise_mode.trim().to_ascii_lowercase();
            let engage_denoise = if mode == "off" {
                false
            } else if mode == "always" {
                true
            } else {
                // "auto": preserve clean 80 Hz HPF + whisper-safe normalization across normal laptop rooms
                // (~0.001..0.0085 RMS) and all soft/whispered speech (raw_p90 < 0.032) where RNNoise
                // damages unvoiced breath formants. Engage RNNoise when genuine loud chatter/room noise
                // (>0.0085 RMS) co-occurs with clear spoken foreground (>=0.032 RMS).
                let mut win_rms: Vec<f32> = audio_16k
                    .chunks(160)
                    .map(|c| (c.iter().map(|&s| s * s).sum::<f32>() / c.len() as f32).sqrt())
                    .filter(|&r| r > 1e-5)
                    .collect();
                let (raw_p20, raw_p90) = if win_rms.is_empty() {
                    (0.0, 0.0)
                } else {
                    win_rms.sort_unstable_by(|a, b| {
                        a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let p20 = win_rms[((win_rms.len() - 1) * 20) / 100];
                    let p90 = win_rms[((win_rms.len() - 1) * 90) / 100];
                    (p20, p90)
                };
                raw_p20 >= 0.028
                    || (raw_p20 >= 0.0085 && raw_p90 >= 0.032 && raw_p90 >= raw_p20 * 2.2)
            };
            if engage_denoise {
                let denoised = denoise_16k_audio(audio_16k);
                if denoised.len() >= 1_800 {
                    denoised
                } else {
                    trimmed
                }
            } else {
                trimmed
            }
        };
        if conditioned.len() < 1_800 {
            return Ok(String::new());
        }

        if let Some(ref w) = self.worker {
            return w.transcribe_conditioned_with_hints(&conditioned, context_hints);
        }

        self.transcribe_loaded(&conditioned, context_hints)
    }

    /// Run inference directly on already-trimmed / already-denoised 16 kHz audio
    /// (used inside `--ml-worker` so conditioning never runs twice).
    pub fn transcribe_conditioned_with_hints(
        &self,
        conditioned_16k: &[f32],
        context_hints: &[String],
    ) -> Result<String> {
        if conditioned_16k.len() < 1_800 {
            return Ok(String::new());
        }
        if let Some(ref w) = self.worker {
            return w.transcribe_conditioned_with_hints(conditioned_16k, context_hints);
        }
        self.transcribe_loaded(conditioned_16k, context_hints)
    }

    fn transcribe_loaded(&self, conditioned: &[f32], context_hints: &[String]) -> Result<String> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| FiloError::Model("ASR mutex poisoned".to_string()))?;
        if guard.is_none() {
            *guard = Some(self.load_sessions()?);
        }
        let backend = guard.as_mut().expect("just loaded");
        match backend {
            LoadedAsrBackend::Parakeet110m(p) => {
                Self::transcribe_parakeet_110m(p, conditioned, context_hints)
            }
            LoadedAsrBackend::Moonshine(m) => Self::transcribe_moonshine(m, conditioned),
        }
    }

    fn clip_15s_start(audio_16k: &[f32]) -> &[f32] {
        let max_samples = SAMPLE_RATE_16K as usize * 15;
        if audio_16k.len() > max_samples {
            &audio_16k[..max_samples]
        } else {
            audio_16k
        }
    }

    fn transcribe_parakeet_110m(
        loaded: &mut LoadedParakeet110m,
        audio_16k: &[f32],
        context_hints: &[String],
    ) -> Result<String> {
        loaded.last_used = Instant::now();
        let raw_slice = Self::clip_15s_start(audio_16k);

        let (feats, num_frames) =
            compute_nemo_fbank80(raw_slice, &loaded.mel_filters, &loaded.hann_window);
        if num_frames == 0 || feats.is_empty() {
            return Ok(String::new());
        }

        let sig_tensor = Tensor::from_array(([1, 80, num_frames], feats.into_boxed_slice()))
            .map_err(|e| FiloError::Model(e.to_string()))?;
        let len_tensor = Tensor::from_array(([1], vec![num_frames as i64].into_boxed_slice()))
            .map_err(|e| FiloError::Model(e.to_string()))?;

        let out_name = loaded.output_name.clone();
        let outputs = loaded
            .session
            .run(ort::inputs![
                loaded.input_signal_name.as_str() => sig_tensor,
                loaded.input_len_name.as_str() => len_tensor
            ])
            .map_err(|e| FiloError::Model(format!("Parakeet 110M inference failed: {e}")))?;

        let (shape, data) = outputs
            .get(out_name.as_str())
            .unwrap_or(&outputs[0])
            .try_extract_tensor::<f32>()
            .map_err(|e| FiloError::Model(e.to_string()))?;
        if shape.len() < 3 || shape[1] <= 0 || shape[2] <= 0 {
            return Err(FiloError::Model(format!(
                "Parakeet output tensor shape unexpected: {:?}",
                &shape[..]
            )));
        }
        let t_out = shape[1] as usize;
        let vocab_sz = shape[2] as usize;

        let lexicon = DomainVoiceLexicon::from_hints(context_hints);
        let text = ctc_prefix_beam_decode(
            data,
            t_out,
            vocab_sz,
            &loaded.vocab,
            loaded.blank_idx,
            &lexicon,
        );

        Ok(crate::search::normalize_search_query(&text))
    }

    fn transcribe_moonshine(loaded: &mut LoadedMoonshine, audio_16k: &[f32]) -> Result<String> {
        loaded.last_used = Instant::now();

        let raw_slice = Self::clip_15s_start(audio_16k);
        let real_len = raw_slice.len();
        let padded_len = real_len.div_ceil(80) * 80;
        let mut padded_audio = Vec::with_capacity(padded_len);
        padded_audio.extend_from_slice(raw_slice);
        padded_audio.resize(padded_len, 0.0);

        let enc_wants_mask = loaded
            .encoder
            .inputs()
            .iter()
            .any(|i| i.name() == "attention_mask");
        let audio_tensor = Tensor::from_array(([1, padded_len], padded_audio.into_boxed_slice()))
            .map_err(|e| FiloError::Model(e.to_string()))?;

        let enc_outputs = if enc_wants_mask {
            let mut mask = vec![1_i64; real_len];
            mask.resize(padded_len, 0);
            let mask_tensor = Tensor::from_array(([1, padded_len], mask.into_boxed_slice()))
                .map_err(|e| FiloError::Model(e.to_string()))?;
            loaded
                .encoder
                .run(ort::inputs![
                    "input_values" => audio_tensor,
                    "attention_mask" => mask_tensor
                ])
                .map_err(|e| FiloError::Model(format!("encoder run failed: {e}")))?
        } else {
            loaded
                .encoder
                .run(ort::inputs!["input_values" => audio_tensor])
                .map_err(|e| FiloError::Model(format!("encoder run failed: {e}")))?
        };

        let (enc_shape, enc_data) = enc_outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| FiloError::Model(e.to_string()))?;
        let enc_dims: Vec<usize> = enc_shape.iter().map(|&d| d as usize).collect();
        let enc_vec = enc_data.to_vec();

        let dec_input_names: Vec<String> = loaded
            .decoder
            .inputs()
            .iter()
            .map(|i| i.name().to_string())
            .collect();
        let dec_output_names: Vec<String> = loaded
            .decoder
            .outputs()
            .iter()
            .map(|o| o.name().to_string())
            .collect();
        let ids_key = if dec_input_names.iter().any(|n| n == "input_ids") {
            "input_ids"
        } else {
            "decoder_input_ids"
        };
        let uses_cache_branch = dec_input_names.iter().any(|n| n == "use_cache_branch");
        let wants_enc_mask = dec_input_names
            .iter()
            .any(|n| n == "encoder_attention_mask");
        let past_keys: Vec<String> = dec_input_names
            .iter()
            .filter(|n| n.starts_with("past_key_values."))
            .cloned()
            .collect();

        let max_tokens = ((padded_len as f32 / SAMPLE_RATE_16K as f32) * 14.0)
            .ceil()
            .clamp(8.0, 64.0) as usize;

        let mut tokens: Vec<i64> = vec![BOS_TOKEN_ID];
        let mut past_tensors: HashMap<String, (Vec<usize>, Vec<f32>)> = HashMap::new();

        for step in 0..max_tokens {
            let step_ids = if !past_keys.is_empty() && step > 0 {
                vec![*tokens.last().unwrap_or(&BOS_TOKEN_ID)]
            } else {
                tokens.clone()
            };

            let mut inputs: Vec<(String, DynValue)> = Vec::new();
            let ids_t = Tensor::from_array(([1, step_ids.len()], step_ids.into_boxed_slice()))
                .map_err(|e| FiloError::Model(e.to_string()))?;
            inputs.push((ids_key.to_string(), ids_t.into_dyn()));

            let enc_t = Tensor::from_array((enc_dims.clone(), enc_vec.clone().into_boxed_slice()))
                .map_err(|e| FiloError::Model(e.to_string()))?;
            inputs.push(("encoder_hidden_states".to_string(), enc_t.into_dyn()));

            if wants_enc_mask {
                let enc_frames = *enc_dims.get(1).unwrap_or(&1);
                let mask_t = Tensor::from_array((
                    [1, enc_frames],
                    vec![1_i64; enc_frames].into_boxed_slice(),
                ))
                .map_err(|e| FiloError::Model(e.to_string()))?;
                inputs.push(("encoder_attention_mask".to_string(), mask_t.into_dyn()));
            }

            if uses_cache_branch {
                let branch_flag = Tensor::from_array(([1], vec![step > 0].into_boxed_slice()))
                    .map_err(|e| FiloError::Model(e.to_string()))?;
                inputs.push(("use_cache_branch".to_string(), branch_flag.into_dyn()));
            }

            for pk in &past_keys {
                let (shape, buf) = past_tensors
                    .get(pk)
                    .cloned()
                    .unwrap_or_else(|| (vec![1, 8, 0, 64], Vec::new()));
                let t = Tensor::from_array((shape, buf.into_boxed_slice()))
                    .map_err(|e| FiloError::Model(e.to_string()))?;
                inputs.push((pk.clone(), t.into_dyn()));
            }

            let dec_out = loaded
                .decoder
                .run(inputs)
                .map_err(|e| FiloError::Model(format!("decoder run failed: {e}")))?;

            let logits_idx = dec_output_names
                .iter()
                .position(|n| n == "logits")
                .unwrap_or(0);
            let (logits_shape, logits_data) = dec_out[logits_idx]
                .try_extract_tensor::<f32>()
                .map_err(|e| FiloError::Model(e.to_string()))?;
            let seq_len = logits_shape[1] as usize;
            let vocab = logits_shape[2] as usize;
            let last_offset = (seq_len - 1) * vocab;
            let last_logits = &logits_data[last_offset..last_offset + vocab];

            let next_token = last_logits
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map_or(EOS_TOKEN_ID, |(idx, _)| idx as i64);

            if next_token == EOS_TOKEN_ID {
                break;
            }
            tokens.push(next_token);

            if !past_keys.is_empty() {
                for (idx, out_name) in dec_output_names.iter().enumerate() {
                    let Some(suffix) = out_name.strip_prefix("present.") else {
                        continue;
                    };
                    let pk_name = format!("past_key_values.{suffix}");
                    if step > 0 && pk_name.contains(".encoder.") {
                        continue;
                    }
                    if let Ok((s, d)) = dec_out[idx].try_extract_tensor::<f32>() {
                        let dims: Vec<usize> = s.iter().map(|&x| x as usize).collect();
                        past_tensors.insert(pk_name, (dims, d.to_vec()));
                    }
                }
            }
        }

        let u32_tokens: Vec<u32> = tokens
            .into_iter()
            .skip(1)
            .filter_map(|id| u32::try_from(id).ok())
            .collect();
        let text = loaded
            .tokenizer
            .decode(&u32_tokens, &DecodeOptions::default())
            .map_err(|e| FiloError::Model(format!("decode failed: {e}")))?;

        Ok(crate::search::normalize_search_query(&text))
    }
}

/// Metadata describing a local audio capture device exposed via `cpal`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInputDeviceInfo {
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub is_default: bool,
    pub is_bluetooth_hfp: bool,
}

fn device_display_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "Unknown Microphone".to_string())
}

fn looks_like_builtin_wideband(name: &str, sample_rate: u32) -> bool {
    let lower = name.to_ascii_lowercase();
    sample_rate >= 44_100
        && !lower.contains("hands-free")
        && !lower.contains("ag audio")
        && !lower.contains("headset")
        && (lower.contains("macbook")
            || lower.contains("built-in")
            || lower.contains("internal")
            || lower.contains("studio display")
            || lower.contains("microphone array")
            || lower.contains("realtek")
            || lower.contains("pipewire")
            || lower.contains("pulse"))
}

/// Enumerate available microphone input devices for Settings UI and diagnostics.
pub fn list_audio_input_devices() -> Vec<AudioInputDeviceInfo> {
    let host = cpal::default_host();
    let default_name = host.default_input_device().map(|d| device_display_name(&d));
    let Ok(devs) = host.input_devices() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for dev in devs {
        let name = device_display_name(&dev);
        let Ok(cfg) = dev.default_input_config() else {
            continue;
        };
        let sample_rate = cfg.sample_rate();
        let channels = cfg.channels();
        let is_default = default_name.as_deref() == Some(name.as_str());
        let lower_name = name.to_ascii_lowercase();
        let is_bluetooth_hfp = sample_rate <= 16_000
            || lower_name.contains("hands-free")
            || lower_name.contains("ag audio");
        out.push(AudioInputDeviceInfo {
            name,
            sample_rate,
            channels,
            is_default,
            is_bluetooth_hfp,
        });
    }
    out
}

/// Resolve the active `cpal` input device.
///
/// In `"auto"` mode (default), wideband `>= 44.1 kHz` built-in MacBook microphones automatically
/// take priority if macOS System Default is stuck on a narrowband `<= 16 kHz` Bluetooth HFP
/// speaker/headset (e.g. `PartyPal 30`), preventing BT SCO wakeup silence and A2DP audio drops.
pub fn resolve_input_device(preferred: Option<&str>) -> Result<(cpal::Device, String)> {
    let host = cpal::default_host();
    let pref = preferred.map(str::trim).filter(|s| !s.is_empty());

    if let Some(target) = pref {
        if !target.eq_ignore_ascii_case("auto") && !target.eq_ignore_ascii_case("system_default") {
            if let Ok(devs) = host.input_devices() {
                for dev in devs {
                    let name = device_display_name(&dev);
                    if name.eq_ignore_ascii_case(target)
                        || name
                            .to_ascii_lowercase()
                            .contains(&target.to_ascii_lowercase())
                    {
                        return Ok((dev, name));
                    }
                }
            }
        }
    }

    let default_dev = host
        .default_input_device()
        .ok_or_else(|| FiloError::Audio("no microphone input device found".to_string()))?;
    let default_name = device_display_name(&default_dev);

    if pref.is_some_and(|p| p.eq_ignore_ascii_case("system_default")) {
        return Ok((default_dev, default_name));
    }

    // In "auto" mode, prefer wideband built-in mic if macOS default is a <=16 kHz BT HFP device.
    let default_rate = default_dev
        .default_input_config()
        .map(|c| c.sample_rate())
        .unwrap_or(48_000);
    if default_rate <= 16_000 {
        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                let name = device_display_name(&dev);
                let rate = dev
                    .default_input_config()
                    .map(|c| c.sample_rate())
                    .unwrap_or(0);
                if looks_like_builtin_wideband(&name, rate) {
                    return Ok((dev, name));
                }
            }
        }
    }

    Ok((default_dev, default_name))
}

/// Lock-free `cpal` CoreAudio capture decoupled via SPSC `ringbuf` onto a dedicated worker
/// thread running `rubato` FFT resampling and `earshot` VAD (zero mutexes/allocs in RT callback).
pub struct AudioCaptureStream {
    device_name: String,
    stop_flag: Arc<AtomicBool>,
    auto_stop_flag: Arc<AtomicBool>,
    stream: Option<cpal::Stream>,
    worker: Option<JoinHandle<()>>,
}

impl AudioCaptureStream {
    pub fn start<F>(on_chunk: F) -> Result<Self>
    where
        F: FnMut(&[f32], VadStep) + Send + 'static,
    {
        Self::start_with_mode(true, on_chunk)
    }

    pub fn start_with_mode<F>(auto_stop: bool, mut on_chunk: F) -> Result<Self>
    where
        F: FnMut(&[f32], VadStep) + Send + 'static,
    {
        Self::start_dual_with_mode(
            auto_stop,
            move |_native_mono, _src_rate, mono_16k, vad_step| {
                on_chunk(mono_16k, vad_step);
            },
        )
    }

    /// Capture microphone audio emitting BOTH native-rate mono (`src_rate`) and continuous
    /// FFT-resampled 16 kHz mono (`mono_16k`) with `earshot` VAD status.
    pub fn start_dual_with_mode<F>(auto_stop: bool, on_chunk: F) -> Result<Self>
    where
        F: FnMut(&[f32], u32, &[f32], VadStep) + Send + 'static,
    {
        Self::start_dual_for_device(None, auto_stop, on_chunk)
    }

    /// Capture from a resolved preferred microphone (`None` or `"auto"` selects smart wideband mic).
    pub fn start_dual_for_device<F>(
        preferred_mic: Option<&str>,
        auto_stop: bool,
        mut on_chunk: F,
    ) -> Result<Self>
    where
        F: FnMut(&[f32], u32, &[f32], VadStep) + Send + 'static,
    {
        let (device, device_name) = resolve_input_device(preferred_mic)?;
        let config = device
            .default_input_config()
            .map_err(|e| FiloError::Audio(format!("failed to read input config: {e}")))?;

        let channels = config.channels() as usize;
        let src_rate = config.sample_rate();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let auto_stop_flag = Arc::new(AtomicBool::new(auto_stop));

        // 4-second lock-free SPSC ring buffer between CoreAudio callback and processing thread.
        let rb_cap = (src_rate as usize * channels * 4).max(16_384);
        let rb = HeapRb::<f32>::new(rb_cap);
        let (mut producer, mut consumer) = rb.split();

        let worker_stop = Arc::clone(&stop_flag);
        let worker_auto_stop = Arc::clone(&auto_stop_flag);
        let mut worker = Some(
            std::thread::Builder::new()
                .name("filo-audio-worker".to_string())
                .spawn(move || {
                    let mut ep = VoiceEndpointer::new_with_mode(src_rate, auto_stop);
                    let frame_stride = channels.max(1);
                    let mut interleaved = vec![0.0_f32; 4096 * frame_stride];
                    let mut native_mono = Vec::with_capacity(4096);
                    let mut leftover = Vec::<f32>::with_capacity(frame_stride);

                    loop {
                        ep.set_auto_stop(worker_auto_stop.load(Ordering::Relaxed));
                        let popped = consumer.pop_slice(&mut interleaved);
                        if popped > 0 {
                            leftover.extend_from_slice(&interleaved[..popped]);
                            let aligned = (leftover.len() / frame_stride) * frame_stride;
                            if aligned > 0 {
                                VoiceEndpointer::downmix_mono_into(
                                    &leftover[..aligned],
                                    frame_stride,
                                    &mut native_mono,
                                );
                                leftover.drain(..aligned);
                                let (mut mono_16k, vad_step) = ep.push_mono(&native_mono);
                                if vad_step.end_of_utterance {
                                    mono_16k.extend_from_slice(&ep.flush_16k());
                                }
                                on_chunk(&native_mono, src_rate, &mono_16k, vad_step);
                            }
                        } else if worker_stop.load(Ordering::Acquire) {
                            // Drain residual FFT frames cleanly so trailing syllables are never clipped.
                            let tail = ep.flush_16k();
                            if !tail.is_empty() {
                                let vad_step = VadStep {
                                    level: 0.0,
                                    speech_detected: ep.speech_started(),
                                    end_of_utterance: false,
                                };
                                on_chunk(&[], src_rate, &tail, vad_step);
                            }
                            break;
                        } else {
                            std::thread::sleep(Duration::from_millis(6));
                        }
                    }
                })
                .map_err(|e| FiloError::Audio(format!("failed to spawn audio worker: {e}")))?,
        );

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                config.into(),
                move |data: &[f32], _| {
                    let _ = producer.push_slice(data);
                },
                |err| eprintln!("Fi/o audio input error: {err}"),
                None,
            ),
            cpal::SampleFormat::I16 => {
                let mut scratch = [0.0_f32; 4096];
                device.build_input_stream(
                    config.into(),
                    move |data: &[i16], _| {
                        for chunk in data.chunks(scratch.len()) {
                            for (dst, &src) in scratch[..chunk.len()].iter_mut().zip(chunk.iter()) {
                                *dst = src as f32 / 32768.0;
                            }
                            let _ = producer.push_slice(&scratch[..chunk.len()]);
                        }
                    },
                    |err| eprintln!("Fi/o audio input error: {err}"),
                    None,
                )
            }
            cpal::SampleFormat::I32 => {
                let mut scratch = [0.0_f32; 4096];
                device.build_input_stream(
                    config.into(),
                    move |data: &[i32], _| {
                        for chunk in data.chunks(scratch.len()) {
                            for (dst, &src) in scratch[..chunk.len()].iter_mut().zip(chunk.iter()) {
                                *dst = (src as f64 / i32::MAX as f64) as f32;
                            }
                            let _ = producer.push_slice(&scratch[..chunk.len()]);
                        }
                    },
                    |err| eprintln!("Fi/o audio input error: {err}"),
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let mut scratch = [0.0_f32; 4096];
                device.build_input_stream(
                    config.into(),
                    move |data: &[u16], _| {
                        for chunk in data.chunks(scratch.len()) {
                            for (dst, &src) in scratch[..chunk.len()].iter_mut().zip(chunk.iter()) {
                                *dst = (src as f32 - 32768.0) / 32768.0;
                            }
                            let _ = producer.push_slice(&scratch[..chunk.len()]);
                        }
                    },
                    |err| eprintln!("Fi/o audio input error: {err}"),
                    None,
                )
            }
            cpal::SampleFormat::F64 => {
                let mut scratch = [0.0_f32; 4096];
                device.build_input_stream(
                    config.into(),
                    move |data: &[f64], _| {
                        for chunk in data.chunks(scratch.len()) {
                            for (dst, &src) in scratch[..chunk.len()].iter_mut().zip(chunk.iter()) {
                                *dst = src as f32;
                            }
                            let _ = producer.push_slice(&scratch[..chunk.len()]);
                        }
                    },
                    |err| eprintln!("Fi/o audio input error: {err}"),
                    None,
                )
            }
            other => {
                stop_flag.store(true, Ordering::Release);
                if let Some(w) = worker.take() {
                    let _ = w.join();
                }
                return Err(FiloError::Audio(format!(
                    "unsupported microphone sample format: {other:?}"
                )));
            }
        }
        .map_err(|e| {
            stop_flag.store(true, Ordering::Release);
            if let Some(w) = worker.take() {
                let _ = w.join();
            }
            FiloError::Audio(format!("failed to build input stream: {e}"))
        })?;

        if let Err(e) = stream.play() {
            stop_flag.store(true, Ordering::Release);
            drop(stream);
            if let Some(w) = worker.take() {
                let _ = w.join();
            }
            return Err(FiloError::Audio(format!(
                "failed to start audio capture: {e}"
            )));
        }

        Ok(Self {
            device_name,
            stop_flag,
            auto_stop_flag,
            stream: Some(stream),
            worker,
        })
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn set_auto_stop(&self, auto_stop: bool) {
        self.auto_stop_flag.store(auto_stop, Ordering::Release);
    }

    pub fn stop(&mut self) {
        drop(self.stream.take());
        self.stop_flag.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            if handle.thread().id() != std::thread::current().id() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for AudioCaptureStream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Active lock-free `cpal` microphone capture with `earshot` VAD auto-stop and optional zero-gap pre-roll.
pub struct FallbackCaptureSession {
    buffer: Arc<Mutex<Vec<f32>>>,
    capture: AudioCaptureStream,
    completed: Arc<AtomicBool>,
}

impl FallbackCaptureSession {
    pub fn start<L, A>(on_level: L, on_auto_stop: A) -> Result<Self>
    where
        L: FnMut(f32) + Send + 'static,
        A: FnMut(Vec<f32>) + Send + 'static,
    {
        Self::start_with_mode(true, on_level, on_auto_stop)
    }

    pub fn start_with_mode<L, A>(auto_stop: bool, on_level: L, on_auto_stop: A) -> Result<Self>
    where
        L: FnMut(f32) + Send + 'static,
        A: FnMut(Vec<f32>) + Send + 'static,
    {
        Self::start_for_device(None, auto_stop, on_level, on_auto_stop)
    }

    pub fn start_for_device<L, A>(
        preferred_mic: Option<&str>,
        auto_stop: bool,
        on_level: L,
        on_auto_stop: A,
    ) -> Result<Self>
    where
        L: FnMut(f32) + Send + 'static,
        A: FnMut(Vec<f32>) + Send + 'static,
    {
        Self::start_for_device_with_preroll(preferred_mic, auto_stop, None, on_level, on_auto_stop)
    }

    pub fn start_for_device_with_preroll<L, A>(
        preferred_mic: Option<&str>,
        auto_stop: bool,
        preroll_16k: Option<&[f32]>,
        on_level: L,
        on_auto_stop: A,
    ) -> Result<Self>
    where
        L: FnMut(f32) + Send + 'static,
        A: FnMut(Vec<f32>) + Send + 'static,
    {
        const MAX_PTT_SAMPLES: usize = SAMPLE_RATE_16K as usize * 30;
        let mut initial = Vec::<f32>::with_capacity(SAMPLE_RATE_16K as usize * 10);
        if let Some(pre) = preroll_16k {
            let start = pre.len().saturating_sub(MAX_PTT_SAMPLES);
            initial.extend_from_slice(&pre[start..]);
        }
        let buffer = Arc::new(Mutex::new(initial));
        let completed = Arc::new(AtomicBool::new(false));
        let auto_completed = Arc::clone(&completed);
        let mut on_level = on_level;
        let on_auto_stop = Arc::new(Mutex::new(on_auto_stop));
        let buf_ref = Arc::clone(&buffer);

        let capture = AudioCaptureStream::start_dual_for_device(
            preferred_mic,
            auto_stop,
            move |_native, _rate, mono_16k, vad_step| {
                if !mono_16k.is_empty() {
                    if let Ok(mut buf) = buf_ref.lock() {
                        let remaining = MAX_PTT_SAMPLES.saturating_sub(buf.len());
                        if remaining > 0 {
                            buf.extend_from_slice(&mono_16k[..mono_16k.len().min(remaining)]);
                        }
                    }
                }
                on_level(vad_step.level);
                if vad_step.end_of_utterance && !auto_completed.swap(true, Ordering::SeqCst) {
                    let audio = buf_ref.lock().map(|g| g.clone()).unwrap_or_default();
                    let cb_arc = Arc::clone(&on_auto_stop);
                    std::thread::spawn(move || {
                        if let Ok(mut cb) = cb_arc.lock() {
                            cb(audio);
                        }
                    });
                }
            },
        )?;

        Ok(Self {
            buffer,
            capture,
            completed,
        })
    }

    pub fn device_name(&self) -> &str {
        self.capture.device_name()
    }

    pub fn set_auto_stop(&self, auto_stop: bool) {
        self.capture.set_auto_stop(auto_stop);
    }

    pub fn stop(mut self) -> Vec<f32> {
        self.capture.stop();
        if self.completed.swap(true, Ordering::SeqCst) {
            return Vec::new();
        }
        self.buffer.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48k_stereo_to_16k_mono() {
        let stereo_48k = vec![0.5_f32; 48_000 * 2];
        let mono_16k = resample_to_16k_mono(&stereo_48k, 2, 48_000);
        assert!((mono_16k.len() as isize - 16_000).abs() <= 4);
        assert!((mono_16k[8_000] - 0.5).abs() < 2e-2);
    }

    #[test]
    fn vad_endpointer_auto_stops_after_trailing_silence() {
        let mut ep = VoiceEndpointer::new(16_000);
        if !std::path::Path::new("/usr/bin/say").exists() {
            return;
        }
        let tmp = tempfile::tempdir().expect("tempdir");
        let aiff = tmp.path().join("vad.aiff");
        let wav = tmp.path().join("vad.wav");
        assert!(std::process::Command::new("/usr/bin/say")
            .args(["-o", aiff.to_str().unwrap(), "find invoice"])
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
                wav.to_str().unwrap(),
            ])
            .status()
            .expect("afconvert")
            .success());
        let bytes = std::fs::read(&wav).expect("read wav");
        let data_pos = bytes.windows(4).position(|w| w == b"data").expect("data");
        let speech: Vec<f32> = bytes[data_pos + 8..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();

        let (_, _) = ep.push_interleaved(&speech, 1);
        assert!(ep.speech_started(), "expected earshot to detect speech");

        // 800ms of silence -> triggers end_of_utterance after hangover + grace window
        let silence = vec![0.0_f32; 12_800];
        let (_, step2) = ep.push_interleaved(&silence, 1);
        assert!(step2.end_of_utterance);

        // Push-to-talk mode (`auto_stop = false`) must never auto-stop on silence pauses
        let mut ptt = VoiceEndpointer::new_with_mode(16_000, false);
        let (_, _) = ptt.push_interleaved(&speech, 1);
        let (_, ptt_step) = ptt.push_interleaved(&silence, 1);
        assert!(!ptt_step.end_of_utterance);
    }

    #[test]
    fn asr_engine_respects_unloaded_idle_state() {
        let dir = tempfile::tempdir().expect("tempdir");
        let engine = LocalAsrEngine::new(dir.path());
        assert!(!engine.is_available());
        assert!(!engine.is_loaded());
        assert!(!engine.maybe_unload_idle());
    }

    #[test]
    fn streaming_resampler_preserves_sample_continuity_across_512_frame_callbacks() {
        let mut resamp_48k = StreamingResampler::new(48_000, 16_000);
        let one_sec_48k: Vec<f32> = (0..48_000)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32 / 48_000.0)).sin())
            .collect();
        let mut out = Vec::new();
        for chunk in one_sec_48k.chunks(512) {
            out.extend_from_slice(&resamp_48k.push_mono(chunk));
        }
        out.extend_from_slice(&resamp_48k.flush());
        assert!((out.len() as isize - 16_000).abs() <= 4);

        let mut resamp_44k = StreamingResampler::new(44_100, 16_000);
        let one_sec_44k = vec![0.4_f32; 44_100];
        let mut out44 = Vec::new();
        for chunk in one_sec_44k.chunks(512) {
            out44.extend_from_slice(&resamp_44k.push_mono(chunk));
        }
        out44.extend_from_slice(&resamp_44k.flush());
        assert!((out44.len() as isize - 16_000).abs() <= 8);

        let quiet: Vec<f32> = std::iter::repeat_n(0.0, 8_000)
            .chain(std::iter::repeat_n(0.015, 8_000))
            .chain(std::iter::repeat_n(0.0, 16_000))
            .collect();
        let trimmed = trim_and_normalize_speech(&quiet);
        assert!(trimmed.len() < quiet.len());
        let peak = trimmed.iter().fold(0.0_f32, |m, &x| m.max(x.abs()));
        assert!(peak > 0.08 && peak <= 0.91);
    }

    #[test]
    #[ignore = "downloads Parakeet 110M INT8 weights (~100 MB) and benchmarks live speech & RSS"]
    fn live_asr_transcribes_spoken_audio() {
        let models_dir = dirs::data_dir()
            .expect("data_dir")
            .join(crate::BUNDLE_ID)
            .join("models");
        crate::models::download_missing_models(&models_dir, |_| {}).expect("download models");

        let engine = LocalAsrEngine::new(&models_dir);
        assert!(engine.is_available());
        assert_eq!(engine.active_model_label(), "parakeet-tdt-ctc-110m");

        let rss_before = current_rss_mb_for_test();
        // Verify official NVIDIA/sherpa-onnx bundled test_wavs if present in /tmp/p110m_inspect
        for wav_rel in ["0.wav", "1.wav"] {
            let p = Path::new(
                "/tmp/p110m_inspect/sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000-int8/test_wavs",
            )
            .join(wav_rel);
            if p.exists() {
                if let Ok(bytes) = std::fs::read(&p) {
                    if let Some(pos) = bytes.windows(4).position(|w| w == b"data") {
                        let pcm16: Vec<f32> = bytes[pos + 8..]
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|c| i16::from_le_bytes(*c) as f32 / 32768.0)
                            .collect();
                        let t0 = Instant::now();
                        let out = engine.transcribe(&pcm16).expect("transcribe ref wav");
                        eprintln!(
                            "Official ref {wav_rel} -> '{out}' in {:?} (rss={:.1}MB, base={:.1}MB)",
                            t0.elapsed(),
                            current_rss_mb_for_test(),
                            rss_before
                        );
                    }
                }
            }
        }

        let tmp = tempfile::tempdir().expect("tempdir");
        let hints = vec![
            "Q4_Vendor_Ledger.xlsx".to_string(),
            "Signed_Vendor_Agreement_2026.pdf".to_string(),
            "guardrails.md".to_string(),
            "tech.md".to_string(),
        ];

        for (idx, (phrase, expect_any)) in [
            (
                "Can you find the last excel file I edited",
                &["excel", "last", "edited"][..],
            ),
            (
                "signed vendor agreement",
                &["signed", "vendor", "agreement"][..],
            ),
            (
                "guardrails markdown",
                &["guardrails", "guardrail", "rails", "markdown"][..],
            ),
            ("tech markdown", &["tech", "markdown"][..]),
        ]
        .iter()
        .enumerate()
        {
            let raw_48k = synth_say_48k(tmp.path(), &format!("u_{idx}"), None, phrase);

            // Feed through realistic chunked 512-frame RNNoise + rubato resampling at quiet laptop gain (0.10x)
            let mut ep = VoiceEndpointer::new(48_000);
            let mut samples = Vec::new();
            for chunk in raw_48k.chunks(512) {
                let quiet: Vec<f32> = chunk.iter().map(|&x| x * 0.10).collect();
                let (m16, _) = ep.push_mono(&quiet);
                samples.extend_from_slice(&m16);
            }
            samples.extend_from_slice(&ep.flush_16k());

            let t0 = Instant::now();
            let transcript = engine
                .transcribe_with_hints(&samples, &hints)
                .expect("transcribe");
            let elapsed = t0.elapsed();
            let rss_now = current_rss_mb_for_test();
            eprintln!(
                "Live {} ASR [{}]: '{phrase}' -> '{transcript}' in {:?} (rss={:.1}MB, base={:.1}MB)",
                engine.active_model_label(),
                if idx == 0 { "cold" } else { "warm" },
                elapsed,
                rss_now,
                rss_before
            );
            let lower = transcript.to_ascii_lowercase();
            assert!(
                expect_any.iter().any(|k| lower.contains(k)),
                "unexpected transcript for '{phrase}': {transcript}"
            );
        }

        // Crowded-room multi-speaker test: user speaks near-field while 2 other voices + room noise
        // chatter continuously before, during, and after the user's phrase, plus a Tab key click.
        let crowded_48k = build_crowded_room_mix_48k(tmp.path());
        let mut ep = VoiceEndpointer::new(48_000);
        let mut captured_16k = Vec::new();
        let mut stopped_at_sample = None;
        for (chunk_idx, chunk) in crowded_48k.chunks(512).enumerate() {
            let (m16, step) = ep.push_mono(chunk);
            captured_16k.extend_from_slice(&m16);
            if step.end_of_utterance {
                stopped_at_sample = Some((chunk_idx + 1) * 512);
                break;
            }
        }
        assert!(
            stopped_at_sample.is_some(),
            "VoiceEndpointer should auto-stop once foreground speaker stops despite 2 background talkers"
        );
        captured_16k.extend_from_slice(&ep.flush_16k());

        let t_crowd = Instant::now();
        let crowded_tx = engine
            .transcribe_with_hints(&captured_16k, &hints)
            .expect("crowded room transcribe");
        eprintln!(
            "Crowded-room (2 bg speakers + noise + key click) ASR -> '{crowded_tx}' in {:?} (stopped at {:.2}s of {:.2}s)",
            t_crowd.elapsed(),
            stopped_at_sample.unwrap_or(0) as f32 / 48_000.0,
            crowded_48k.len() as f32 / 48_000.0
        );
        let crowd_lower = crowded_tx.to_ascii_lowercase();
        assert!(
            crowd_lower.contains("excel") || crowd_lower.contains("last"),
            "crowded-room ASR failed to recover excel/last intent: {crowded_tx}"
        );
    }

    #[test]
    fn crowded_room_endpointer_auto_stops_with_two_background_speakers() {
        if !std::path::Path::new("/usr/bin/say").exists() {
            return;
        }
        let tmp = tempfile::tempdir().expect("tempdir");
        let mix_48k = build_crowded_room_mix_48k(tmp.path());
        let mut ep = VoiceEndpointer::new(48_000);
        let mut stopped = false;
        let mut processed_samples = 0usize;
        for chunk in mix_48k.chunks(512) {
            processed_samples += chunk.len();
            let (_m16, step) = ep.push_mono(chunk);
            if step.end_of_utterance {
                stopped = true;
                break;
            }
        }
        assert!(ep.speech_started(), "expected near-field user speech onset");
        assert!(
            stopped,
            "expected VoiceEndpointer to auto-stop cleanly when user stops even with 2 ongoing background speakers"
        );
        // Should stop before hitting the full 14s ceiling because background chatter is attenuated
        assert!(
            processed_samples < mix_48k.len(),
            "stopped only at buffer end ({processed_samples} vs {})",
            mix_48k.len()
        );
    }

    fn synth_say_48k(dir: &Path, tag: &str, voice: Option<&str>, text: &str) -> Vec<f32> {
        let aiff_path = dir.join(format!("{tag}.aiff"));
        let wav_path = dir.join(format!("{tag}.wav"));
        let mut cmd = std::process::Command::new("/usr/bin/say");
        if let Some(v) = voice {
            cmd.args(["-v", v]);
        }
        assert!(cmd
            .args(["-o", aiff_path.to_str().unwrap(), text])
            .status()
            .expect("run say")
            .success());
        assert!(std::process::Command::new("/usr/bin/afconvert")
            .args([
                "-f",
                "WAVE",
                "-d",
                "LEF32@48000",
                "-c",
                "1",
                aiff_path.to_str().unwrap(),
                wav_path.to_str().unwrap(),
            ])
            .status()
            .expect("run afconvert")
            .success());

        let bytes = std::fs::read(&wav_path).expect("read wav");
        let data_pos = bytes
            .windows(4)
            .position(|w| w == b"data")
            .expect("data chunk");
        bytes[data_pos + 8..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    }

    fn build_crowded_room_mix_48k(dir: &Path) -> Vec<f32> {
        let fg = synth_say_48k(
            dir,
            "fg_user",
            None,
            "Can you find the last excel file I edited",
        );
        let bg1 = synth_say_48k(
            dir,
            "bg_one",
            None,
            "Let us review the quarterly schedule after lunch and check who joined the meeting",
        );
        let bg2 = synth_say_48k(
            dir,
            "bg_two",
            None,
            "Sounds good remember to grab coffee on the second floor before two thirty",
        );

        let lead_silence = 48_000 / 2; // 0.5s background chatter before user speaks
        let trail_silence = 48_000 * 3; // 3.0s ongoing background chatter after user finishes
        let total = lead_silence + fg.len() + trail_silence;
        let mut mix = vec![0.0_f32; total];

        // Pseudo-random HVAC/cafe noise floor + 2 simultaneous distant speakers (~0.012 RMS vs ~0.07 user)
        let mut seed: u32 = 0x1357_2468;
        for (i, slot) in mix.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
            let b1 = bg1.get(i % bg1.len().max(1)).copied().unwrap_or(0.0) * 0.045;
            let b2 = bg2
                .get((i + 17_000) % bg2.len().max(1))
                .copied()
                .unwrap_or(0.0)
                * 0.040;
            *slot = white * 0.004 + b1 + b2;
        }
        // Inject a sharp mechanical Tab key click transient near mic open (t = 12ms)
        if mix.len() > 700 {
            mix[576] += 0.55;
            mix[577] -= 0.42;
            mix[578] += 0.25;
        }
        // Overlay near-field user speech (~0.32x amplitude) starting at t = 0.5s
        for (i, &s) in fg.iter().enumerate() {
            mix[lead_silence + i] += s * 0.32;
        }
        mix
    }

    #[test]
    #[ignore = "benchmarks 20-utterance voice accuracy, end-to-end search latency, and RSS"]
    fn strict_voice_benchmark_audit() {
        use crate::db::{Database, FileMetadata};
        use crate::parsers::ParsedDocument;
        use crate::search::{search_fts_at, top_voice_context_hints, SourceType};

        let models_dir = dirs::data_dir()
            .expect("data_dir")
            .join(crate::BUNDLE_ID)
            .join("models");
        let engine = LocalAsrEngine::new(&models_dir);
        assert!(engine.is_available(), "local ASR models missing");

        // Seed realistic local files matching all benchmark queries
        let mut db = Database::open_in_memory().expect("open db");
        let now = 1_797_595_200_i64; // Friday noon UTC
        let yday = now - 86_400;
        let last_tue = now - 3 * 86_400;
        let last_mon = now - 4 * 86_400;
        let last_wk = now - 7 * 86_400;

        let files = [
            (
                "/Users/sakar/Documents/Q4_Forecast_Model.xlsx",
                "Q4_Forecast_Model.xlsx",
                "xlsx",
                now - 600,
                "Spreadsheet sheet Forecast Q4 Revenue Projection quarterly revenue.",
            ),
            (
                "/Users/sakar/Documents/Q3_Old_Budget.xlsx",
                "Q3_Old_Budget.xlsx",
                "xlsx",
                last_wk - 86_400,
                "Old spreadsheet Q3 archive.",
            ),
            (
                "/Users/sakar/Documents/Signed_Vendor_Agreement_2026.pdf",
                "Signed_Vendor_Agreement_2026.pdf",
                "pdf",
                last_wk,
                "Executed signed vendor agreement for Northwind logistics.",
            ),
            (
                "/Users/sakar/Filo/guardrails.md",
                "guardrails.md",
                "md",
                now - 3600,
                "Engineering guardrails markdown checklist.",
            ),
            (
                "/Users/sakar/Filo/tech.md",
                "tech.md",
                "md",
                now - 7200,
                "Architecture and tech markdown specification.",
            ),
            (
                "/Users/sakar/Downloads/Northwind_Tuesday_Bill.pdf",
                "Northwind_Tuesday_Bill.pdf",
                "pdf",
                last_tue,
                "Invoice 9941 from last Tuesday.",
            ),
            (
                "/Users/sakar/Downloads/Screenshot_2026_12_17.png",
                "Screenshot_2026_12_17.png",
                "png",
                yday,
                "Dashboard export screenshot.",
            ),
            (
                "/Users/sakar/Documents/Annual_Budget_Report_2026.pdf",
                "Annual_Budget_Report_2026.pdf",
                "pdf",
                last_wk,
                "Company annual budget report financial breakdown.",
            ),
            (
                "/Users/sakar/Documents/Weekly_Notes_Recap.md",
                "Weekly_Notes_Recap.md",
                "md",
                last_wk + 3600,
                "Weekly product notes recap from last week.",
            ),
            (
                "/Users/sakar/Desktop/Client_Contract_Final.pdf",
                "Client_Contract_Final.pdf",
                "pdf",
                last_wk,
                "Final client service contract on Desktop.",
            ),
            (
                "/Users/sakar/Documents/Q4_Vendor_Ledger.csv",
                "Q4_Vendor_Ledger.csv",
                "csv",
                last_wk,
                "Invoice 8849 vendor ledger payout.",
            ),
            (
                "/Users/sakar/Downloads/Starbucks_Coffee_Receipt.png",
                "Starbucks_Coffee_Receipt.png",
                "png",
                yday,
                "STARBUCKS COFFEE RECEIPT 6194 TOTAL 18.40.",
            ),
            (
                "/Users/sakar/Documents/Project_Planning_Doc.docx",
                "Project_Planning_Doc.docx",
                "docx",
                last_wk,
                "Project planning milestone roadmap document.",
            ),
            (
                "/Users/sakar/Documents/Resume_Sakar_2026.pdf",
                "Resume_Sakar_2026.pdf",
                "pdf",
                now - 1800,
                "Updated resume curriculum vitae.",
            ),
            (
                "/Users/sakar/Documents/Monday_Standup_Notes.md",
                "Monday_Standup_Notes.md",
                "md",
                last_mon,
                "Engineering meeting notes from Monday standup.",
            ),
            (
                "/Users/sakar/Documents/Architecture_Overview.pdf",
                "Architecture_Overview.pdf",
                "pdf",
                last_wk,
                "Local file search overview and design.",
            ),
        ];
        for (idx, (uri, fname, ext, mtime, body)) in files.iter().enumerate() {
            db.upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri: (*uri).to_string(),
                    filename: (*fname).to_string(),
                    extension: (*ext).to_string(),
                    size_bytes: 2048,
                    modified_at: *mtime,
                    content_hash: Some(format!("h_{idx}")),
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec![(*body).to_string()],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
        }
        let hints = top_voice_context_hints(db.conn(), 80);

        let cases: &[(&str, &str, bool)] = &[
            (
                "Can you find the last excel file I edited",
                "Q4_Forecast_Model.xlsx",
                false,
            ),
            (
                "signed vendor agreement",
                "Signed_Vendor_Agreement_2026.pdf",
                false,
            ),
            ("guardrails markdown", "guardrails.md", false),
            ("tech markdown", "tech.md", false),
            (
                "Find that invoice from last Tuesday",
                "Northwind_Tuesday_Bill.pdf",
                false,
            ),
            (
                "screenshots from yesterday in Downloads",
                "Screenshot_2026_12_17.png",
                false,
            ),
            (
                "quarterly revenue spreadsheet",
                "Q4_Forecast_Model.xlsx",
                false,
            ),
            (
                "open the budget report pdf",
                "Annual_Budget_Report_2026.pdf",
                false,
            ),
            (
                "show me notes from last week",
                "Weekly_Notes_Recap.md",
                false,
            ),
            (
                "find the contract on desktop",
                "Client_Contract_Final.pdf",
                false,
            ),
            (
                "invoice 8849 in vendor ledger",
                "Q4_Vendor_Ledger.csv",
                false,
            ),
            (
                "starbucks coffee receipt from yesterday",
                "Starbucks_Coffee_Receipt.png",
                false,
            ),
            (
                "project planning document",
                "Project_Planning_Doc.docx",
                false,
            ),
            (
                "latest resume pdf in documents",
                "Resume_Sakar_2026.pdf",
                false,
            ),
            (
                "meeting notes from Monday",
                "Monday_Standup_Notes.md",
                false,
            ),
            (
                "architecture overview pdf",
                "Architecture_Overview.pdf",
                false,
            ),
            // 4 noisy crowded-room cases (2 background speakers + room noise + Tab click)
            (
                "Can you find the last excel file I edited",
                "Q4_Forecast_Model.xlsx",
                true,
            ),
            (
                "Find that invoice from last Tuesday",
                "Northwind_Tuesday_Bill.pdf",
                true,
            ),
            (
                "open the budget report pdf",
                "Annual_Budget_Report_2026.pdf",
                true,
            ),
            ("meeting notes from Monday", "Monday_Standup_Notes.md", true),
        ];

        let tmp = tempfile::tempdir().expect("tempdir");
        let rss_base = current_rss_mb_for_test();
        let mut rss_cold = 0.0_f64;
        let mut rss_peak = 0.0_f64;
        let mut cold_ms = 0.0_f64;
        let mut warm_ms: Vec<f64> = Vec::new();

        let mut total_ref_words = 0usize;
        let mut total_word_edits = 0usize;
        let mut exact_utterances = 0usize;
        let mut top1_search_hits = 0usize;

        for (i, &(phrase, expected_file, crowded)) in cases.iter().enumerate() {
            let audio_48k = if crowded {
                let fg = synth_say_48k(tmp.path(), &format!("fg_{i}"), None, phrase);
                let bg1 = synth_say_48k(
                    tmp.path(),
                    &format!("b1_{i}"),
                    None,
                    "Let us review the schedule later",
                );
                let bg2 = synth_say_48k(
                    tmp.path(),
                    &format!("b2_{i}"),
                    None,
                    "Grab coffee on the second floor",
                );
                let lead = 24_000;
                let trail = 96_000;
                let mut mix = vec![0.0_f32; lead + fg.len() + trail];
                let mut seed: u32 = 0x1357_2468 ^ (i as u32);
                for (k, slot) in mix.iter_mut().enumerate() {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
                    *slot = white * 0.004
                        + bg1.get(k % bg1.len().max(1)).copied().unwrap_or(0.0) * 0.045
                        + bg2
                            .get((k + 12000) % bg2.len().max(1))
                            .copied()
                            .unwrap_or(0.0)
                            * 0.040;
                }
                mix[576] += 0.55;
                for (k, &s) in fg.iter().enumerate() {
                    mix[lead + k] += s * 0.32;
                }
                mix
            } else {
                synth_say_48k(tmp.path(), &format!("c_{i}"), None, phrase)
                    .into_iter()
                    .map(|x| x * 0.10)
                    .collect()
            };

            let t_all = Instant::now();
            let mut ep = VoiceEndpointer::new(48_000);
            let mut captured = Vec::new();
            for chunk in audio_48k.chunks(512) {
                let (m16, step) = ep.push_mono(chunk);
                captured.extend_from_slice(&m16);
                if crowded && step.end_of_utterance {
                    break;
                }
            }
            captured.extend_from_slice(&ep.flush_16k());

            let tx = engine
                .transcribe_with_hints(&captured, &hints)
                .unwrap_or_default();
            let hits = search_fts_at(db.conn(), &tx, 3, now).unwrap_or_default();
            let e2e_ms = t_all.elapsed().as_secs_f64() * 1000.0;

            let rss_now = current_rss_mb_for_test();
            rss_peak = rss_peak.max(rss_now);
            if i == 0 {
                cold_ms = e2e_ms;
                rss_cold = rss_now;
            } else {
                warm_ms.push(e2e_ms);
            }

            let ref_words: Vec<String> = phrase
                .split_whitespace()
                .map(|w| w.to_ascii_lowercase())
                .collect();
            let hyp_words: Vec<String> = tx
                .split_whitespace()
                .map(|w| {
                    w.trim_matches(|c: char| !c.is_alphanumeric())
                        .to_ascii_lowercase()
                })
                .filter(|w| !w.is_empty())
                .collect();
            let edits = word_levenshtein(&ref_words, &hyp_words);
            total_ref_words += ref_words.len();
            total_word_edits += edits;
            if edits == 0 {
                exact_utterances += 1;
            }
            let top1_name = hits
                .first()
                .map(|h| h.filename.as_str())
                .unwrap_or("<none>");
            let hit_ok = top1_name == expected_file;
            if hit_ok {
                top1_search_hits += 1;
            }
            eprintln!(
                "[{:02}][{}] e2e={:.1}ms edits={} top1={} ({}) | ref='{}' -> hyp='{}'",
                i + 1,
                if crowded { "CROWD" } else { "CLEAN" },
                e2e_ms,
                edits,
                top1_name,
                if hit_ok { "OK" } else { "MISS" },
                phrase,
                tx
            );
        }

        engine.unload();
        let rss_after_unload = current_rss_mb_for_test();
        warm_ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p50 = warm_ms[warm_ms.len() / 2];
        let p95 = warm_ms[(warm_ms.len() * 95) / 100];
        let word_acc = (total_ref_words.saturating_sub(total_word_edits) as f64
            / total_ref_words as f64)
            * 100.0;
        let top1_pct = (top1_search_hits as f64 / cases.len() as f64) * 100.0;

        eprintln!(
            "=== STRICT VOICE AUDIT === cases={} exact_utterances={}/{} word_accuracy={:.2}% (edits={}/{}) top1_search={:.1}% ({}/{}) | cold_ms={:.1}ms warm_p50={:.1}ms warm_p95={:.1}ms | rss_base={:.1}MB rss_cold={:.1}MB rss_peak={:.1}MB rss_unload={:.1}MB",
            cases.len(),
            exact_utterances,
            cases.len(),
            word_acc,
            total_word_edits,
            total_ref_words,
            top1_pct,
            top1_search_hits,
            cases.len(),
            cold_ms,
            p50,
            p95,
            rss_base,
            rss_cold,
            rss_peak,
            rss_after_unload
        );
    }

    fn word_levenshtein(a: &[String], b: &[String]) -> usize {
        let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
        for (i, row) in dp.iter_mut().enumerate() {
            row[0] = i;
        }
        for (j, cell) in dp[0].iter_mut().enumerate() {
            *cell = j;
        }
        for i in 1..=a.len() {
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                dp[i][j] = (dp[i - 1][j] + 1)
                    .min(dp[i][j - 1] + 1)
                    .min(dp[i - 1][j - 1] + cost);
            }
        }
        dp[a.len()][b.len()]
    }

    #[test]
    fn endpointer_detects_quiet_laptop_speech_after_tab_click_and_long_lead_silence() {
        if !std::path::Path::new("/usr/bin/say").exists() {
            return;
        }
        let tmp = tempfile::tempdir().expect("tempdir");
        let speech_48k = synth_say_48k(tmp.path(), "quiet_laptop", None, "ledger flight");
        // Simulate Tab click at t=8ms + 1.2s pause + very quiet 0.04x MacBook Air speech
        let mut buf = vec![0.0002_f32; 48_000 + 24_000];
        buf[384] += 0.60;
        buf[385] -= 0.45;
        let speech_start = 48_000 + 12_000;
        let mut padded = Vec::with_capacity(speech_start + speech_48k.len() + 48_000);
        padded.extend_from_slice(&buf[..speech_start]);
        for s in speech_48k {
            padded.push(s * 0.04);
        }
        padded.extend(std::iter::repeat_n(0.0001_f32, 48_000));

        let mut ep = VoiceEndpointer::new(48_000);
        let mut captured_16k = Vec::new();
        let mut stopped = false;
        for chunk in padded.chunks(512) {
            let (m16, step) = ep.push_mono(chunk);
            captured_16k.extend_from_slice(&m16);
            if step.end_of_utterance {
                stopped = true;
                break;
            }
        }
        assert!(
            ep.speech_started(),
            "Tab click must not lock out quiet speech"
        );
        assert!(
            stopped,
            "endpointer should auto-stop cleanly after quiet speech"
        );
        let max_win_rms = captured_16k
            .chunks(320)
            .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
            .fold(0.0_f32, f32::max);
        assert!(
            max_win_rms >= 0.0018,
            "captured quiet laptop speech window RMS {max_win_rms} should pass ASR gate"
        );
    }

    #[test]
    fn empty_noisy_room_does_not_false_trigger_or_cut_off_speech() {
        let mut ep = VoiceEndpointer::new(48_000);
        // Simulate 2.2 seconds of realistic laptop room ambience (~0.006 RMS fan + HVAC gusts)
        let mut seed: u32 = 0x517cc1b7;
        let mut room_only = vec![0.0_f32; 48_000 * 2 + 9_600];
        for (i, s) in room_only.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
            let hum = (2.0 * std::f32::consts::PI * 115.0 * (i as f32 / 48_000.0)).sin() * 0.003;
            *s = white * 0.0055 + hum;
        }
        for ch in room_only.chunks(512) {
            let (_m16, st) = ep.push_mono(ch);
            assert!(
                !st.speech_detected,
                "steady ambient room noise must not false-trigger speech_detected"
            );
            assert!(
                !st.end_of_utterance,
                "ambient room noise must not prematurely auto-stop mic before user speaks"
            );
        }
        let devices = list_audio_input_devices();
        assert!(devices.iter().all(|d| !d.name.is_empty()));
    }

    fn current_rss_mb_for_test() -> f64 {
        let pid = std::process::id().to_string();
        if let Ok(out) = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid])
            .output()
        {
            if let Ok(s) = std::str::from_utf8(&out.stdout) {
                if let Ok(kb) = s.trim().parse::<f64>() {
                    return kb / 1024.0;
                }
            }
        }
        0.0
    }

    #[test]
    #[ignore = "probes live cpal audio devices and compares inline RNNoise vs clean dual-path ASR"]
    fn live_voice_pipeline_diagnostic() {
        let host = cpal::default_host();
        let def_name = host
            .default_input_device()
            .and_then(|d| d.description().ok().map(|desc| desc.name().to_string()))
            .unwrap_or_else(|| "<none>".to_string());
        eprintln!("=== CPAL INPUT DEVICES (default={def_name}) ===");
        if let Ok(devs) = host.input_devices() {
            for d in devs {
                let name = d
                    .description()
                    .map(|desc| desc.name().to_string())
                    .unwrap_or_else(|_| "?".to_string());
                let cfg = d.default_input_config();
                eprintln!("  device='{name}' cfg={cfg:?}");
                if let Ok(c) = cfg {
                    let ch = c.channels() as usize;
                    let rate = c.sample_rate();
                    let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
                    let buf_c = Arc::clone(&buf);
                    let err_name1 = name.clone();
                    let err_name2 = name.clone();
                    let stream = match c.sample_format() {
                        cpal::SampleFormat::F32 => d.build_input_stream(
                            c.into(),
                            move |data: &[f32], _| {
                                if let Ok(mut g) = buf_c.lock() {
                                    for f in data.chunks_exact(ch) {
                                        g.push(f.iter().copied().sum::<f32>() / ch as f32);
                                    }
                                }
                            },
                            move |e| eprintln!("  cpal err on '{err_name1}': {e}"),
                            None,
                        ),
                        cpal::SampleFormat::I16 => d.build_input_stream(
                            c.into(),
                            move |data: &[i16], _| {
                                if let Ok(mut g) = buf_c.lock() {
                                    for f in data.chunks_exact(ch) {
                                        g.push(
                                            f.iter().map(|&x| x as f32 / 32768.0).sum::<f32>()
                                                / ch as f32,
                                        );
                                    }
                                }
                            },
                            move |e| eprintln!("  cpal err on '{err_name2}': {e}"),
                            None,
                        ),
                        fmt => {
                            eprintln!("  unsupported format {fmt:?} for '{name}'");
                            continue;
                        }
                    };
                    if let Ok(st) = stream {
                        let _ = st.play();
                        std::thread::sleep(Duration::from_millis(800));
                        drop(st);
                        let samples = buf.lock().map(|g| g.clone()).unwrap_or_default();
                        let nonzero = samples.iter().filter(|&&s| s.abs() > 1e-6).count();
                        let rms = if samples.is_empty() {
                            0.0
                        } else {
                            (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32)
                                .sqrt()
                        };
                        let peak = samples.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
                        eprintln!(
                            "  captured 800ms @ {rate}Hz {ch}ch -> samples={} nonzero={} rms={:.6} peak={:.6}",
                            samples.len(),
                            nonzero,
                            rms,
                            peak
                        );
                    }
                }
            }
        }

        // Compare RNNoise inline vs clean high-pass across realistic mic amplitudes & 16kHz BT HFP
        let Some(home) = dirs::home_dir() else {
            return;
        };
        let models_dir = home.join("Library/Application Support/com.filo.app/models");
        let engine = LocalAsrEngine::new(models_dir);
        if !engine.is_available() {
            return;
        }
        let tmp = tempfile::tempdir().expect("tempdir");
        let say_48k = synth_say_48k(
            tmp.path(),
            "diag",
            None,
            "Can you find the last excel file I edited",
        );

        // Capture 2.5s of REAL MacBook Air Microphone ambient room audio to test real-world VAD & RNNoise behavior
        let mut real_room_48k = Vec::<f32>::new();
        if let Ok(devs) = host.input_devices() {
            if let Some(mb_mic) = devs.into_iter().find(|d| {
                d.description()
                    .map(|desc| desc.name().contains("MacBook"))
                    .unwrap_or(false)
            }) {
                if let Ok(cfg) = mb_mic.default_input_config() {
                    let ch = cfg.channels() as usize;
                    let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
                    let buf_c = Arc::clone(&buf);
                    if let Ok(st) = mb_mic.build_input_stream(
                        cfg.into(),
                        move |data: &[f32], _| {
                            if let Ok(mut g) = buf_c.lock() {
                                for f in data.chunks_exact(ch) {
                                    g.push(f.iter().copied().sum::<f32>() / ch as f32);
                                }
                            }
                        },
                        |_| {},
                        None,
                    ) {
                        let _ = st.play();
                        std::thread::sleep(Duration::from_millis(2500));
                        drop(st);
                        real_room_48k = buf.lock().map(|g| g.clone()).unwrap_or_default();
                    }
                }
            }
        }
        if !real_room_48k.is_empty() {
            let mut ep_noise = VoiceEndpointer::new(48_000);
            let mut false_onsets = 0usize;
            let mut premature_stop_ms = None;
            let mut max_raw_r = 0.0_f32;
            let mut max_rnn_r = 0.0_f32;
            let mut r_frontend = RnnoiseFrontend::new(48_000);
            let mut r_det = Detector::default();
            let mut high_ear = 0usize;
            let mut high_rnn = 0usize;
            for (ci, ch) in real_room_48k.chunks(512).enumerate() {
                let raw_r = (ch.iter().map(|s| s * s).sum::<f32>() / ch.len() as f32).sqrt();
                max_raw_r = max_raw_r.max(raw_r);
                let (m16, probs) = r_frontend.push_mono(ch);
                if !m16.is_empty() {
                    let rnn_r = (m16.iter().map(|s| s * s).sum::<f32>() / m16.len() as f32).sqrt();
                    max_rnn_r = max_rnn_r.max(rnn_r);
                    let max_p = probs.iter().copied().fold(0.0_f32, f32::max);
                    if max_p >= 0.50 {
                        high_rnn += 1;
                    }
                    if m16.len() >= FRAME_SIZE {
                        let es = r_det.predict(&m16[..FRAME_SIZE]).as_f32();
                        if es >= 0.50 {
                            high_ear += 1;
                        }
                    }
                }
                let (_m16, st) = ep_noise.push_mono(ch);
                if st.speech_detected {
                    false_onsets += 1;
                }
                if st.end_of_utterance && premature_stop_ms.is_none() {
                    premature_stop_ms = Some((ci * 512) as f32 / 48.0);
                }
            }
            eprintln!(
                "[REAL_ROOM_ONLY 2.5s] false_onsets={false_onsets} stop_ms={premature_stop_ms:?} max_raw_r={max_raw_r:.5} max_rnn_r={max_rnn_r:.5} high_rnn_chunks={high_rnn} high_ear_chunks={high_ear}"
            );

            // Compare FULL utterance RNN vs CLEAN (high-passed) over REAL MacBook Air room noise
            for &(scale, label) in &[
                (0.025_f32, "real_room_quiet_0.025x"),
                (0.060_f32, "real_room_normal_0.060x"),
                (0.150_f32, "real_room_close_0.150x"),
            ] {
                let mut mix = Vec::with_capacity(48_000 * 5);
                for k in 0..(48_000 * 5) {
                    mix.push(real_room_48k[k % real_room_48k.len()]);
                }
                let start = 48_000 + 9_600; // 1.2s pause before talking
                for (k, &s) in say_48k.iter().enumerate() {
                    if start + k < mix.len() {
                        mix[start + k] += s * scale;
                    }
                }
                let mut hp = BiquadHighPass::new(48_000.0, 80.0);
                let mix_hp: Vec<f32> = mix.iter().map(|&s| hp.process(s)).collect();
                let clean_hp_16k = resample_to_16k_mono(&mix_hp, 1, 48_000);
                let mut fe = RnnoiseFrontend::new(48_000);
                let mut rnn_full_16k = Vec::new();
                for ch in mix.chunks(512) {
                    let (m16, _) = fe.push_mono(ch);
                    rnn_full_16k.extend_from_slice(&m16);
                }
                rnn_full_16k.extend_from_slice(&fe.flush().0);

                let tx_rnn = engine.transcribe(&rnn_full_16k).unwrap_or_default();
                let tx_clean = engine.transcribe(&clean_hp_16k).unwrap_or_default();
                eprintln!("[{label}] FULL_RNN->'{tx_rnn}' | FULL_CLEAN_HP->'{tx_clean}'");
            }
        }
        for &(scale, label) in &[
            (0.008_f32, "very_quiet_laptop_0.008x"),
            (0.020_f32, "quiet_laptop_0.020x"),
            (0.050_f32, "normal_laptop_0.050x"),
            (0.150_f32, "close_mic_0.150x"),
        ] {
            let mut pad = vec![0.0_f32; 24_000];
            pad.extend(say_48k.iter().map(|&x| x * scale));
            pad.extend(std::iter::repeat_n(0.0_f32, 24_000));

            let raw_16k = resample_to_16k_mono(&pad, 1, 48_000);
            let mut ep = VoiceEndpointer::new(48_000);
            let mut rnn_16k = Vec::new();
            let mut vad_started = false;
            for ch in pad.chunks(512) {
                let (m16, st) = ep.push_mono(ch);
                rnn_16k.extend_from_slice(&m16);
                vad_started |= st.speech_detected;
            }
            rnn_16k.extend_from_slice(&ep.flush_16k());

            let raw_rms =
                (raw_16k.iter().map(|s| s * s).sum::<f32>() / raw_16k.len() as f32).sqrt();
            let rnn_rms =
                (rnn_16k.iter().map(|s| s * s).sum::<f32>() / rnn_16k.len().max(1) as f32).sqrt();
            let tx_rnn = engine.transcribe(&rnn_16k).unwrap_or_default();
            let tx_raw = engine.transcribe(&raw_16k).unwrap_or_default();
            eprintln!(
                "[{label}] vad_started={vad_started} raw_rms={raw_rms:.5} rnn_rms={rnn_rms:.5} | RNN->'{tx_rnn}' | CLEAN->'{tx_raw}'"
            );
        }
    }

    #[test]
    fn whisper_level_speech_triggers_onset_and_normalizes_cleanly() {
        let mut ep = VoiceEndpointer::new(48_000);
        // Simulate soft whispered speech (~0.0008 RMS) inside a calm room (~0.00018 ambient).
        let mut frames = Vec::with_capacity(48_000 * 2);
        for i in 0..24_000 {
            frames.push(((i as f32 * 0.031).sin() + (i as f32 * 0.071).cos()) * 0.00012);
        }
        for i in 0..48_000 {
            let t = i as f32 / 48_000.0;
            let voice = (2.0 * std::f32::consts::PI * 190.0 * t).sin() * 0.55
                + (2.0 * std::f32::consts::PI * 380.0 * t).sin() * 0.30
                + (2.0 * std::f32::consts::PI * 760.0 * t).sin() * 0.15;
            frames.push(voice * 0.0014);
        }
        let mut clean_16k = Vec::new();
        let mut started = false;
        for chunk in frames.chunks(512) {
            let (out, st) = ep.push_mono(chunk);
            clean_16k.extend_from_slice(&out);
            started |= st.speech_detected;
        }
        assert!(
            started,
            "whisper-level speech in calm room should trigger onset"
        );
        let normalized = trim_and_normalize_speech(&clean_16k);
        let rms =
            (normalized.iter().map(|s| s * s).sum::<f32>() / normalized.len().max(1) as f32).sqrt();
        assert!(
            rms > 0.008,
            "normalized whisper amplitude should boost cleanly above baseline, got {rms}"
        );
    }

    #[test]
    fn clip_15s_start_preserves_beginning_of_utterance() {
        let total = SAMPLE_RATE_16K as usize * 18;
        let samples: Vec<f32> = (0..total).map(|i| i as f32).collect();
        let clipped = LocalAsrEngine::clip_15s_start(&samples);
        assert_eq!(clipped.len(), SAMPLE_RATE_16K as usize * 15);
        assert_eq!(clipped[0], 0.0);
        assert_eq!(
            *clipped.last().expect("non-empty"),
            (SAMPLE_RATE_16K as usize * 15 - 1) as f32
        );
    }

    #[test]
    fn unvoiced_whisper_over_laptop_room_noise_preserves_syllables() {
        // Simulate unvoiced whispered syllables (~0.0045 breath formant bursts over 0.0045 laptop air)
        let mut seed: u32 = 0x3344_5566;
        let mut frames = Vec::with_capacity(48_000 * 2);
        let mut lp = 0.0_f32;
        for i in 0..48_000 * 2 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = ((seed >> 9) as f32 / ((1u32 << 23) as f32)) * 2.0 - 1.0;
            // Band-shape breath without any periodic fundamental pitch
            lp = lp * 0.65 + white * 0.35;
            let ambient = white * 0.0042;
            let in_whisper = (24_000..67_200).contains(&i);
            let syllable_env = if in_whisper {
                let syll = ((i - 24_000) as f32 / 9_600.0 * std::f32::consts::PI)
                    .sin()
                    .abs();
                0.002 + 0.011 * syll
            } else {
                0.0
            };
            frames.push(ambient + (white - lp) * syllable_env);
        }

        let clean_16k = resample_to_16k_mono(&frames, 1, 48_000);
        let norm = trim_and_normalize_speech(&clean_16k);
        assert!(norm.len() >= 1_800, "normalized whisper buffer too short");
        let norm_rms = (norm.iter().map(|s| s * s).sum::<f32>() / norm.len().max(1) as f32).sqrt();
        assert!(
            norm_rms > 0.04,
            "normalized unvoiced whisper in real laptop room noise should stay rich for ASR, got rms={norm_rms:.4}"
        );
    }

    #[test]
    #[ignore = "benchmarks live Parakeet ASR on quiet/whisper speech + real MacBook Air ambient air"]
    fn live_whisper_pipeline_audit() {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        let models_dir =
            std::path::PathBuf::from(home).join("Library/Application Support/com.filo.app/models");
        let engine = LocalAsrEngine::new(models_dir);
        if !engine.is_available() || !std::path::Path::new("/usr/bin/say").exists() {
            eprintln!("Skipping live_whisper_pipeline_audit: models or say missing");
            return;
        }
        // Capture real ambient noise from MacBook Air Microphone
        let mut ambient_16k = Vec::new();
        let host = cpal::default_host();
        if let Some(dev) = host.default_input_device() {
            if let Ok(cfg) = dev.default_input_config() {
                let rate = cfg.sample_rate();
                let ch = cfg.channels() as usize;
                let stream_cfg: cpal::StreamConfig = cfg.into();
                let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
                let b2 = Arc::clone(&buf);
                if let Ok(st) = dev.build_input_stream(
                    stream_cfg,
                    move |data: &[f32], _| {
                        if let Ok(mut g) = b2.lock() {
                            for f in data.chunks(ch.max(1)) {
                                g.push(f.iter().copied().sum::<f32>() / ch.max(1) as f32);
                            }
                        }
                    },
                    |_| {},
                    None,
                ) {
                    let _ = st.play();
                    std::thread::sleep(Duration::from_millis(1_500));
                    drop(st);
                    let mono = buf.lock().unwrap().clone();
                    ambient_16k = resample_to_16k_mono(&mono, 1, rate);
                }
            }
        }
        let amb_rms = (ambient_16k.iter().map(|s| s * s).sum::<f32>()
            / ambient_16k.len().max(1) as f32)
            .sqrt();
        eprintln!(
            "LIVE AMBIENT SAMPLES={} rms={amb_rms:.5}",
            ambient_16k.len()
        );

        let tmp = tempfile::tempdir().expect("tempdir");
        for (phrase, scale) in [
            ("Find the latest budget report PDF", 0.012_f32),
            ("Find the latest budget report PDF", 0.025_f32),
            ("Open the invoice from last Tuesday", 0.015_f32),
            ("Open the invoice from last Tuesday", 0.045_f32),
        ] {
            let aiff = tmp.path().join("w.aiff");
            let wav = tmp.path().join("w.wav");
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
            let speech: Vec<f32> = bytes[pos + 8..]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c) * scale)
                .collect();
            let lead = 8_000usize;
            let trail = 8_000usize;
            let total = lead + speech.len() + trail;
            let mut mix = vec![0.0_f32; total];
            for (i, slot) in mix.iter_mut().enumerate() {
                let amb = if ambient_16k.is_empty() {
                    0.0
                } else {
                    ambient_16k[i % ambient_16k.len()]
                };
                let sp = if i >= lead && i < lead + speech.len() {
                    speech[i - lead]
                } else {
                    0.0
                };
                *slot = amb + sp;
            }
            let tx_auto = engine
                .transcribe_with_hints_and_mode(&mix, &[], "auto")
                .unwrap_or_default();
            let tx_rnn = engine
                .transcribe_with_hints_and_mode(&mix, &[], "always")
                .unwrap_or_default();
            eprintln!("  scale={scale:.3} ref='{phrase}' | AUTO='{tx_auto}' | RNN='{tx_rnn}'");
        }
    }
}
