//! Local quantized `bge-small-en-v1.5` embedding engine with Option A 90s idle TTL.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::Tensor;
use tokenizers::{EncodeOptions, Tokenizer};

use crate::models::models_status;
use crate::shared_ort_env;
use crate::voice::ONNX_IDLE_TTL_SECS;
use crate::worker::MlWorkerClient;
use crate::{FiloError, Result};

/// Fixed output dimension for `bge-small-en-v1.5`.
pub const EMBEDDING_DIMS: usize = 384;

/// Official BGE v1.5 asymmetric retrieval prefix applied to search queries only (never passages).
pub const BGE_QUERY_PREFIX: &str = "Represent this sentence for searching relevant passages: ";

struct LoadedEmbedder {
    session: Session,
    tokenizer: Tokenizer,
    last_used: Instant,
}

/// Lazy-loading local ONNX embedding engine that unloads (or exits its isolated
/// `--ml-worker` child process) after idle TTL so 100% of ONNX memory returns to macOS.
pub struct EmbeddingEngine {
    models_dir: PathBuf,
    state: Mutex<Option<LoadedEmbedder>>,
    worker: Option<Arc<MlWorkerClient>>,
    ttl: Duration,
    search_active: AtomicBool,
    warming: AtomicBool,
}

impl EmbeddingEngine {
    pub fn new(models_dir: impl AsRef<Path>) -> Self {
        Self {
            models_dir: models_dir.as_ref().to_path_buf(),
            state: Mutex::new(None),
            worker: None,
            ttl: Duration::from_secs(ONNX_IDLE_TTL_SECS),
            search_active: AtomicBool::new(false),
            warming: AtomicBool::new(false),
        }
    }

    /// Run `bge-small-en-v1.5` inside an ephemeral child process (`worker_exe --ml-worker`)
    /// that exits automatically after idle TTL so ONNX Runtime arenas never linger in main RAM.
    pub fn with_worker(models_dir: impl AsRef<Path>, worker_exe: impl AsRef<Path>) -> Self {
        let dir = models_dir.as_ref().to_path_buf();
        let worker = Arc::new(MlWorkerClient::new(worker_exe, &dir, ONNX_IDLE_TTL_SECS));
        Self {
            models_dir: dir,
            state: Mutex::new(None),
            worker: Some(worker),
            ttl: Duration::from_secs(ONNX_IDLE_TTL_SECS),
            search_active: AtomicBool::new(false),
            warming: AtomicBool::new(false),
        }
    }

    /// Pre-warm ONNX session on overlay wake so first semantic search hits zero cold delay.
    pub fn warm_async(self: &Arc<Self>) {
        if let Some(ref w) = self.worker {
            if self.is_available() {
                w.warm_async(false);
            }
            return;
        }
        if self.is_loaded() || !self.is_available() || self.warming.swap(true, Ordering::AcqRel) {
            return;
        }
        let engine = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("filo-embed-warm".to_string())
            .spawn(move || {
                if let Ok(mut guard) = engine.state.lock() {
                    if guard.is_none() {
                        if let Ok(loaded) = engine.load_session() {
                            *guard = Some(loaded);
                        }
                    }
                }
                engine.warming.store(false, Ordering::Release);
            });
    }

    pub fn set_search_active(&self, active: bool) {
        self.search_active.store(active, Ordering::Relaxed);
    }

    pub fn is_search_active(&self) -> bool {
        self.search_active.load(Ordering::Relaxed)
    }

    /// Returns `true` if `bge-small-en-v1.5` ONNX files exist locally on disk.
    pub fn is_available(&self) -> bool {
        models_status(&self.models_dir).embeddings_ready
    }

    /// Returns `true` if the ONNX session (or worker process) is currently resident.
    pub fn is_loaded(&self) -> bool {
        if let Some(ref w) = self.worker {
            return w.is_alive();
        }
        self.state.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Unload the ONNX session (or terminate idle worker process) if idle past TTL.
    pub fn maybe_unload_idle(&self) -> bool {
        if let Some(ref w) = self.worker {
            return w.maybe_unload_idle();
        }
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        if let Some(ref loaded) = *guard {
            if loaded.last_used.elapsed() >= self.ttl {
                *guard = None;
                return true;
            }
        }
        false
    }

    /// Force-unload the ONNX session (or shut down the worker child) immediately.
    pub fn unload(&self) {
        if let Some(ref w) = self.worker {
            w.unload();
        }
        if let Ok(mut guard) = self.state.lock() {
            *guard = None;
        }
    }

    fn load_session(&self) -> Result<LoadedEmbedder> {
        let model_path = self
            .models_dir
            .join("bge-small-en-v1.5/model_quantized.onnx");
        let tok_path = self.models_dir.join("bge-small-en-v1.5/tokenizer.json");
        if !model_path.exists() || !tok_path.exists() {
            return Err(FiloError::Model(
                "embedding model not downloaded yet".to_string(),
            ));
        }

        let env = shared_ort_env()?;
        let session = Session::builder(env)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_memory_pattern(true)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .with_intra_threads(2)
            .map_err(|e| FiloError::Model(e.to_string()))?
            .commit_from_file(&model_path)
            .map_err(|e| FiloError::Model(e.to_string()))?;

        let tokenizer = tokenizers::from_file(&tok_path)
            .map_err(|e| FiloError::Model(format!("tokenizer load error: {e}")))?;

        Ok(LoadedEmbedder {
            session,
            tokenizer,
            last_used: Instant::now(),
        })
    }

    /// Compute a normalized 384-dimensional BGE query vector using the asymmetric search prefix.
    pub fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Err(FiloError::InvalidArgument(
                "cannot embed empty query".to_string(),
            ));
        }
        if trimmed.starts_with(BGE_QUERY_PREFIX) {
            return self.embed(trimmed);
        }
        self.embed(&format!("{BGE_QUERY_PREFIX}{trimmed}"))
    }

    /// Compute a normalized 384-dimensional embedding vector for a query or chunk.
    pub fn embed(&self, text: &str) -> Result<Vec<f32>> {
        if let Some(ref w) = self.worker {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Err(FiloError::InvalidArgument(
                    "cannot embed empty text".to_string(),
                ));
            }
            return w.embed(trimmed);
        }
        let mut guard = self
            .state
            .lock()
            .map_err(|_| FiloError::Model("embedding mutex poisoned".to_string()))?;
        self.embed_locked(&mut guard, text)
    }

    /// Non-blocking Stage 2 background embed: yields immediately if a user search is holding the mutex.
    pub fn embed_background(&self, text: &str) -> Result<Option<Vec<f32>>> {
        if self.is_search_active() {
            return Ok(None);
        }
        if let Some(ref w) = self.worker {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Err(FiloError::InvalidArgument(
                    "cannot embed empty text".to_string(),
                ));
            }
            return w.try_embed_nonblocking(trimmed);
        }
        let Ok(mut guard) = self.state.try_lock() else {
            return Ok(None);
        };
        self.embed_locked(&mut guard, text).map(Some)
    }

    fn embed_locked(&self, guard: &mut Option<LoadedEmbedder>, text: &str) -> Result<Vec<f32>> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(FiloError::InvalidArgument(
                "cannot embed empty text".to_string(),
            ));
        }

        if guard.is_none() {
            *guard = Some(self.load_session()?);
        }

        let loaded = guard.as_mut().expect("just loaded");
        loaded.last_used = Instant::now();

        let encodings = loaded
            .tokenizer
            .encode(trimmed, &EncodeOptions::default())
            .wait()
            .map_err(|e| FiloError::Model(format!("tokenize failed: {e}")))?;
        let encoding = encodings
            .first()
            .ok_or_else(|| FiloError::Model("empty tokenizer output".to_string()))?;

        let max_len = encoding.ids().len().min(512);
        let input_ids: Vec<i64> = encoding.ids()[..max_len]
            .iter()
            .map(|&v| v as i64)
            .collect();
        let attention_mask: Vec<i64> = match encoding.attention_mask() {
            Some(mask) => mask[..max_len].iter().map(|&v| v as i64).collect(),
            None => vec![1; max_len],
        };
        let token_type_ids: Vec<i64> = match encoding.type_ids() {
            Some(tids) => tids[..max_len].iter().map(|&v| v as i64).collect(),
            None => vec![0; max_len],
        };

        let wants_token_type_ids = loaded
            .session
            .inputs()
            .iter()
            .any(|i| i.name() == "token_type_ids");

        let ids_tensor = Tensor::from_array(([1, max_len], input_ids.into_boxed_slice()))
            .map_err(|e| FiloError::Model(e.to_string()))?;
        let mask_tensor = Tensor::from_array(([1, max_len], attention_mask.into_boxed_slice()))
            .map_err(|e| FiloError::Model(e.to_string()))?;

        let outputs = if wants_token_type_ids {
            let types_tensor =
                Tensor::from_array(([1, max_len], token_type_ids.into_boxed_slice()))
                    .map_err(|e| FiloError::Model(e.to_string()))?;
            loaded
                .session
                .run(ort::inputs![
                    "input_ids" => ids_tensor,
                    "attention_mask" => mask_tensor,
                    "token_type_ids" => types_tensor
                ])
                .map_err(|e| FiloError::Model(e.to_string()))?
        } else {
            loaded
                .session
                .run(ort::inputs![
                    "input_ids" => ids_tensor,
                    "attention_mask" => mask_tensor
                ])
                .map_err(|e| FiloError::Model(e.to_string()))?
        };

        let (shape, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| FiloError::Model(e.to_string()))?;

        // Extract CLS token (first token across hidden dims = 384) and L2-normalize.
        let hidden = shape.last().copied().unwrap_or(EMBEDDING_DIMS as i64) as usize;
        if hidden != EMBEDDING_DIMS || data.len() < EMBEDDING_DIMS {
            return Err(FiloError::Model(format!(
                "unexpected embedding shape: {:?}",
                shape
            )));
        }

        let mut vec = data[..EMBEDDING_DIMS].to_vec();
        l2_normalize(&mut vec);
        Ok(vec)
    }
}

pub fn l2_normalize(vec: &mut [f32]) {
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-12 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_vectors_to_unit_length() {
        let mut v = vec![3.0_f32, 4.0_f32];
        l2_normalize(&mut v);
        let mag = (v[0] * v[0] + v[1] * v[1]).sqrt();
        assert!((mag - 1.0).abs() < 1e-5);
    }

    #[test]
    #[ignore = "downloads real ONNX weights from HuggingFace and benchmarks semantic embeddings"]
    fn live_bge_small_embeds_and_ranks_semantically() {
        let models_dir = dirs::data_dir()
            .expect("data_dir")
            .join(crate::BUNDLE_ID)
            .join("models");
        crate::models::download_missing_models(&models_dir, |_| {}).expect("download models");

        let engine = EmbeddingEngine::new(&models_dir);
        assert!(engine.is_available());

        let q = engine
            .embed("signed vendor agreement from last month")
            .expect("embed query");
        let q_prefixed = engine
            .embed("Represent this sentence for searching relevant passages: signed vendor agreement from last month")
            .expect("embed prefixed query");
        let t0 = Instant::now();
        let q_warm = engine
            .embed("Represent this sentence for searching relevant passages: signed vendor agreement from last month")
            .expect("embed warm");
        let q_elapsed = t0.elapsed();

        let relevant = engine
            .embed("Folder: Documents/Contracts | File: Signed_Vendor_Agreement_2026.pdf | Master Vendor Services Agreement executed with Northwind Logistics")
            .expect("embed relevant");
        let sem_rel = engine
            .embed("Folder: Documents/Legal | File: Northwind_MSA.docx | Executed supplier contract from November")
            .expect("embed semantic paraphrase");
        let unrelated = engine
            .embed("Folder: Recipes | File: cookies.txt | Chocolate chip cookie baking recipe with butter and brown sugar")
            .expect("embed unrelated");
        let json_noise = engine
            .embed(r#"File: wallet_response_email_ids_empty.json | {"status": "empty", "email_ids": [], "code": 200}"#)
            .expect("embed json noise");

        let dot = |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
        let sim_rel = dot(&q, &relevant);
        let sim_rel_pref = dot(&q_prefixed, &relevant);
        let sim_para = dot(&q, &sem_rel);
        let sim_para_pref = dot(&q_prefixed, &sem_rel);
        let sim_unrel = dot(&q, &unrelated);
        let sim_unrel_pref = dot(&q_prefixed, &unrelated);
        let sim_noise = dot(&q_prefixed, &json_noise);
        assert_eq!(q_warm.len(), EMBEDDING_DIMS);
        eprintln!(
            "Live BGE-small: warm_embed={:?} | raw(rel={sim_rel:.3}, para={sim_para:.3}, unrel={sim_unrel:.3}) | prefixed(rel={sim_rel_pref:.3}, para={sim_para_pref:.3}, unrel={sim_unrel_pref:.3}, json={sim_noise:.3})",
            q_elapsed
        );
        assert!(sim_rel_pref > sim_unrel_pref + 0.15);
        assert!(sim_para_pref > sim_unrel_pref + 0.15);
    }
}
