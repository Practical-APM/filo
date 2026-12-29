//! Ephemeral subprocess isolation for ONNX Runtime ML workloads (`bge-small-en-v1.5` &
//! `parakeet-tdt-ctc-110m`).
//!
//! Keeping ONNX sessions inside an on-demand child process (`filo --ml-worker`) that exits
//! after its idle TTL guarantees 100% of C++ ONNX Runtime arena memory is returned to macOS
//! rather than lingering resident inside the main Filo menu-bar process.

use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};

use crate::embeddings::EmbeddingEngine;
use crate::voice::LocalAsrEngine;
use crate::{FiloError, Result};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum WorkerRequest {
    WarmEmbed,
    WarmAsr,
    Embed {
        text: String,
    },
    Transcribe {
        audio_b64: String,
        hints: Vec<String>,
        #[serde(default)]
        already_conditioned: bool,
    },
    Shutdown,
}

#[derive(Debug, Serialize, Deserialize)]
struct WorkerResponse {
    ok: bool,
    #[serde(default)]
    vec: Option<Vec<f32>>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

struct LiveWorkerChild {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout_rx: mpsc::Receiver<std::io::Result<String>>,
    stderr_tail: Arc<Mutex<String>>,
    last_used: Instant,
}

impl LiveWorkerChild {
    fn kill_and_reap(mut self) {
        drop(self.stdin);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn shutdown_and_reap(mut self) {
        let _ = writeln!(self.stdin, r#"{{"op":"shutdown"}}"#);
        let _ = self.stdin.flush();
        drop(self.stdin);
        let deadline = Instant::now() + Duration::from_millis(250);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(15));
                }
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    return;
                }
            }
        }
    }
}

/// Client handle managing an isolated `--ml-worker` child process with idle auto-reclaim.
pub struct MlWorkerClient {
    exe: PathBuf,
    models_dir: PathBuf,
    ttl: Duration,
    call_timeout: Duration,
    #[cfg(all(test, unix))]
    test_args: Option<Vec<String>>,
    state: Mutex<Option<LiveWorkerChild>>,
    warming: AtomicBool,
}

impl MlWorkerClient {
    pub fn new(exe: impl AsRef<Path>, models_dir: impl AsRef<Path>, idle_ttl_secs: u64) -> Self {
        Self {
            exe: exe.as_ref().to_path_buf(),
            models_dir: models_dir.as_ref().to_path_buf(),
            ttl: Duration::from_secs(idle_ttl_secs.max(5)),
            call_timeout: Duration::from_secs(15),
            #[cfg(all(test, unix))]
            test_args: None,
            state: Mutex::new(None),
            warming: AtomicBool::new(false),
        }
    }

    #[cfg(all(test, unix))]
    fn with_call_timeout(mut self, timeout: Duration) -> Self {
        self.call_timeout = timeout;
        self
    }

    #[cfg(all(test, unix))]
    fn with_test_args(mut self, args: Vec<String>) -> Self {
        self.test_args = Some(args);
        self
    }

    pub fn is_alive(&self) -> bool {
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        if let Some(live) = guard.as_mut() {
            match live.child.try_wait() {
                Ok(None) => return true,
                _ => {
                    *guard = None;
                }
            }
        }
        false
    }

    pub fn maybe_unload_idle(&self) -> bool {
        let expired = {
            let Ok(mut guard) = self.state.lock() else {
                return false;
            };
            let should_drop = match guard.as_mut() {
                Some(live) => {
                    matches!(live.child.try_wait(), Ok(Some(_)))
                        || live.last_used.elapsed() >= self.ttl
                }
                None => false,
            };
            if should_drop {
                guard.take()
            } else {
                None
            }
        };
        if let Some(child) = expired {
            child.shutdown_and_reap();
            return true;
        }
        false
    }

    pub fn unload(&self) {
        let taken = self.state.lock().ok().and_then(|mut g| g.take());
        if let Some(child) = taken {
            child.shutdown_and_reap();
        }
    }

    pub fn warm_async(self: &Arc<Self>, is_asr: bool) {
        if self.is_alive() || self.warming.swap(true, Ordering::AcqRel) {
            return;
        }
        let client = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name(if is_asr {
                "filo-asr-worker-warm".to_string()
            } else {
                "filo-embed-worker-warm".to_string()
            })
            .spawn(move || {
                let req = if is_asr {
                    WorkerRequest::WarmAsr
                } else {
                    WorkerRequest::WarmEmbed
                };
                let _ = client.call(&req);
                client.warming.store(false, Ordering::Release);
            });
    }

    pub fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let resp = self.call(&WorkerRequest::Embed {
            text: text.to_string(),
        })?;
        resp.vec
            .ok_or_else(|| FiloError::Model("worker returned no embedding vector".to_string()))
    }

    pub fn try_embed_nonblocking(&self, text: &str) -> Result<Option<Vec<f32>>> {
        let Ok(mut guard) = self.state.try_lock() else {
            return Ok(None);
        };
        let resp = self.call_locked(
            &mut guard,
            &WorkerRequest::Embed {
                text: text.to_string(),
            },
        )?;
        Ok(Some(resp.vec.ok_or_else(|| {
            FiloError::Model("worker returned no embedding vector".to_string())
        })?))
    }

    pub fn transcribe_with_hints(&self, audio_16k: &[f32], hints: &[String]) -> Result<String> {
        self.transcribe_impl(audio_16k, hints, false)
    }

    /// Forward already-trimmed / already-denoised 16 kHz audio to the isolated worker so
    /// `--ml-worker` skips a redundant second pass of trimming and neural denoising.
    pub fn transcribe_conditioned_with_hints(
        &self,
        audio_16k: &[f32],
        hints: &[String],
    ) -> Result<String> {
        self.transcribe_impl(audio_16k, hints, true)
    }

    fn transcribe_impl(
        &self,
        audio_16k: &[f32],
        hints: &[String],
        already_conditioned: bool,
    ) -> Result<String> {
        let mut bytes = Vec::with_capacity(audio_16k.len() * 4);
        for &s in audio_16k {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let resp = self.call(&WorkerRequest::Transcribe {
            audio_b64: B64.encode(&bytes),
            hints: hints.to_vec(),
            already_conditioned,
        })?;
        Ok(resp.text.unwrap_or_default())
    }

    fn spawn_child(&self) -> Result<LiveWorkerChild> {
        let mut cmd = Command::new(&self.exe);
        #[cfg(all(test, unix))]
        if let Some(ref custom) = self.test_args {
            cmd.args(custom);
        } else {
            cmd.arg("--ml-worker")
                .arg(&self.models_dir)
                .arg(self.ttl.as_secs().to_string());
        }
        #[cfg(not(all(test, unix)))]
        cmd.arg("--ml-worker")
            .arg(&self.models_dir)
            .arg(self.ttl.as_secs().to_string());
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| FiloError::Model(format!("failed to spawn ml-worker: {e}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| FiloError::Model("ml-worker missing stdin pipe".to_string()))?;
        let stdout: ChildStdout = child
            .stdout
            .take()
            .ok_or_else(|| FiloError::Model("ml-worker missing stdout pipe".to_string()))?;
        let stderr_tail = Arc::new(Mutex::new(String::new()));
        if let Some(stderr) = child.stderr.take() {
            let err_buf = Arc::clone(&stderr_tail);
            let _ = std::thread::Builder::new()
                .name("filo-worker-stderr".to_string())
                .spawn(move || {
                    let mut reader = BufReader::new(stderr);
                    let mut line = String::new();
                    while let Ok(n) = reader.read_line(&mut line) {
                        if n == 0 {
                            break;
                        }
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            if let Ok(mut buf) = err_buf.lock() {
                                if buf.len() > 2048 {
                                    let drain_len = buf.len() - 1024;
                                    buf.drain(..drain_len);
                                }
                                if !buf.is_empty() {
                                    buf.push('\n');
                                }
                                buf.push_str(trimmed);
                            }
                        }
                        line.clear();
                    }
                });
        }
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("filo-worker-stdout".to_string())
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                loop {
                    let mut line = String::new();
                    match reader.read_line(&mut line) {
                        Ok(0) => {
                            let _ = tx.send(Ok(String::new()));
                            break;
                        }
                        Ok(_) => {
                            if tx.send(Ok(line)).is_err() {
                                break;
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            break;
                        }
                    }
                }
            });
        Ok(LiveWorkerChild {
            child,
            stdin: BufWriter::new(stdin),
            stdout_rx: rx,
            stderr_tail,
            last_used: Instant::now(),
        })
    }

    fn call(&self, req: &WorkerRequest) -> Result<WorkerResponse> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| FiloError::Model("ml-worker mutex poisoned".to_string()))?;
        self.call_locked(&mut guard, req)
    }

    fn call_locked(
        &self,
        guard: &mut Option<LiveWorkerChild>,
        req: &WorkerRequest,
    ) -> Result<WorkerResponse> {
        let payload = serde_json::to_string(req)
            .map_err(|e| FiloError::Model(format!("worker serialize failed: {e}")))?;

        let mut last_stderr = String::new();
        for attempt in 0..2 {
            if let Some(live) = guard.as_mut() {
                if !matches!(live.child.try_wait(), Ok(None)) {
                    if let Some(dead) = guard.take() {
                        if let Ok(buf) = dead.stderr_tail.lock() {
                            if !buf.is_empty() {
                                last_stderr = buf.clone();
                            }
                        }
                        dead.shutdown_and_reap();
                    }
                }
            }
            if guard.is_none() {
                *guard = Some(self.spawn_child()?);
            }
            let live = guard.as_mut().expect("worker spawned");
            let write_ok = writeln!(live.stdin, "{payload}").is_ok() && live.stdin.flush().is_ok();
            if write_ok {
                match live.stdout_rx.recv_timeout(self.call_timeout) {
                    Ok(Ok(line)) if !line.is_empty() => {
                        live.last_used = Instant::now();
                        let resp: WorkerResponse =
                            serde_json::from_str(line.trim()).map_err(|e| {
                                FiloError::Model(format!("worker invalid JSON response: {e}"))
                            })?;
                        if resp.ok {
                            return Ok(resp);
                        }
                        return Err(FiloError::Model(
                            resp.error
                                .unwrap_or_else(|| "ml-worker returned error".to_string()),
                        ));
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if let Some(broken) = guard.take() {
                            broken.kill_and_reap();
                        }
                        return Err(FiloError::Model(
                            "ml-worker call timed out and was restarted".to_string(),
                        ));
                    }
                    _ => {}
                }
            }
            if let Some(broken) = guard.take() {
                if let Ok(buf) = broken.stderr_tail.lock() {
                    if !buf.is_empty() {
                        last_stderr = buf.clone();
                    }
                }
                broken.shutdown_and_reap();
            }
            if attempt == 1 {
                break;
            }
        }
        let msg = if last_stderr.is_empty() {
            "ml-worker closed connection unexpectedly".to_string()
        } else {
            format!("ml-worker closed connection unexpectedly: {last_stderr}")
        };
        Err(FiloError::Model(msg))
    }
}

impl Drop for MlWorkerClient {
    fn drop(&mut self) {
        self.unload();
    }
}

/// Entrypoint for `filo --ml-worker <models_dir> [idle_ttl_secs]`.
/// Serves embedding & ASR inference over line-delimited JSON on stdin/stdout and exits cleanly
/// when idle so macOS reclaims all ONNX Runtime memory.
pub fn run_ml_worker_stdio(models_dir: &Path, idle_ttl_secs: u64) -> Result<()> {
    let embeddings = EmbeddingEngine::new(models_dir);
    let asr = LocalAsrEngine::new(models_dir);
    let timeout = Duration::from_secs(idle_ttl_secs.max(5));

    let (tx, rx) = mpsc::channel::<String>();
    std::thread::Builder::new()
        .name("filo-worker-stdin".to_string())
        .spawn(move || {
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                match line {
                    Ok(l) => {
                        if tx.send(l).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| FiloError::Io(std::io::Error::other(e.to_string())))?;

    let mut out = BufWriter::new(std::io::stdout());
    while let Ok(line) = rx.recv_timeout(timeout) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: WorkerRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let err_resp = WorkerResponse {
                    ok: false,
                    vec: None,
                    text: None,
                    error: Some(format!("bad request: {e}")),
                };
                let _ = writeln!(
                    out,
                    "{}",
                    serde_json::to_string(&err_resp).unwrap_or_default()
                );
                let _ = out.flush();
                continue;
            }
        };

        let mut should_exit = false;
        let resp = match req {
            WorkerRequest::WarmEmbed => match embeddings.embed("warm up") {
                Ok(_) => WorkerResponse {
                    ok: true,
                    vec: None,
                    text: None,
                    error: None,
                },
                Err(e) => WorkerResponse {
                    ok: false,
                    vec: None,
                    text: None,
                    error: Some(e.to_string()),
                },
            },
            WorkerRequest::WarmAsr => match asr.warm_sync() {
                Ok(()) => WorkerResponse {
                    ok: true,
                    vec: None,
                    text: None,
                    error: None,
                },
                Err(e) => WorkerResponse {
                    ok: false,
                    vec: None,
                    text: None,
                    error: Some(e.to_string()),
                },
            },
            WorkerRequest::Embed { text } => match embeddings.embed(&text) {
                Ok(vec) => WorkerResponse {
                    ok: true,
                    vec: Some(vec),
                    text: None,
                    error: None,
                },
                Err(e) => WorkerResponse {
                    ok: false,
                    vec: None,
                    text: None,
                    error: Some(e.to_string()),
                },
            },
            WorkerRequest::Transcribe {
                audio_b64,
                hints,
                already_conditioned,
            } => match decode_pcm_b64(&audio_b64) {
                Ok(pcm) => {
                    let res = if already_conditioned {
                        asr.transcribe_conditioned_with_hints(&pcm, &hints)
                    } else {
                        asr.transcribe_with_hints(&pcm, &hints)
                    };
                    match res {
                        Ok(text) => WorkerResponse {
                            ok: true,
                            vec: None,
                            text: Some(text),
                            error: None,
                        },
                        Err(e) => WorkerResponse {
                            ok: false,
                            vec: None,
                            text: None,
                            error: Some(e.to_string()),
                        },
                    }
                }
                Err(e) => WorkerResponse {
                    ok: false,
                    vec: None,
                    text: None,
                    error: Some(e.to_string()),
                },
            },
            WorkerRequest::Shutdown => {
                should_exit = true;
                WorkerResponse {
                    ok: true,
                    vec: None,
                    text: None,
                    error: None,
                }
            }
        };

        if writeln!(out, "{}", serde_json::to_string(&resp).unwrap_or_default()).is_err()
            || out.flush().is_err()
            || should_exit
        {
            break;
        }
    }

    Ok(())
}

fn decode_pcm_b64(encoded: &str) -> Result<Vec<f32>> {
    let raw = B64
        .decode(encoded.as_bytes())
        .map_err(|e| FiloError::InvalidArgument(format!("invalid audio_b64: {e}")))?;
    if !raw.len().is_multiple_of(4) {
        return Err(FiloError::InvalidArgument(
            "audio byte stream must be 4-byte aligned".to_string(),
        ));
    }
    Ok(raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_transcribe_request_preserves_already_conditioned_flag() {
        let req = WorkerRequest::Transcribe {
            audio_b64: B64.encode([0_u8; 8]),
            hints: vec!["invoice".to_string()],
            already_conditioned: true,
        };
        let encoded = serde_json::to_string(&req).expect("serialize request");
        let decoded: WorkerRequest = serde_json::from_str(&encoded).expect("deserialize request");
        match decoded {
            WorkerRequest::Transcribe {
                already_conditioned,
                hints,
                ..
            } => {
                assert!(already_conditioned);
                assert_eq!(hints, vec!["invoice".to_string()]);
            }
            other => panic!("unexpected variant: {other:?}"),
        }

        let legacy = r#"{"op":"transcribe","audio_b64":"","hints":[]}"#;
        let parsed: WorkerRequest = serde_json::from_str(legacy).expect("legacy defaults false");
        match parsed {
            WorkerRequest::Transcribe {
                already_conditioned,
                ..
            } => assert!(!already_conditioned),
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn hung_worker_times_out_cleanly_and_reaps_child() {
        // `/bin/sleep 5` ignores stdin and never writes to stdout, simulating a hung ONNX child.
        let client = MlWorkerClient::new("/bin/sleep", "/tmp", 30)
            .with_test_args(vec!["5".to_string()])
            .with_call_timeout(Duration::from_millis(80));
        let start = Instant::now();
        let err = client
            .embed("find last invoice")
            .expect_err("hung child must time out");
        let elapsed = start.elapsed();
        assert!(
            err.to_string().contains("timed out"),
            "unexpected error: {err}"
        );
        assert!(
            elapsed < Duration::from_secs(2),
            "timeout took too long: {elapsed:?}"
        );
        assert!(
            !client.is_alive(),
            "hung child must be reaped after timeout"
        );
    }
}
