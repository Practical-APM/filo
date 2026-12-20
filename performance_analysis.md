# Fi/o Performance, Accuracy & Memory Analysis

Measured audit against the live index (`~/Library/Application Support/com.filo.app/filo.db`), running `Filo` process (`PID 10374`), and `bge-small-en-v1.5` benchmarks on Apple Silicon.

---

## 1. Baseline Telemetry Observed Before Optimization

| Metric | Observed Baseline | Target Gate | Root Cause Identified |
| :--- | :--- | :--- | :--- |
| **Idle App Memory (RSS)** | **25.9 MB** (`26,528 KB`) | `< 50 MB` | Hidden WKWebViews still wake on `1.6s`/`2.2s` JS poll timers; ONNX stays resident `90s`. |
| **On-Disk Database + WAL** | **1.47 GB** (`959 MB` `filo.db` + `510 MB` WAL) for **412 files** | `< 80 MB` | `tabular_cells` stores **2,724,063** duplicate rows (`1,364,795` from 1 workbook) never read by any query; no post-scan `wal_checkpoint(TRUNCATE)`. |
| **Semantic Corpus Purity** | **7,019 chunks** (~72% JSON/API dumps & lockfiles) | `> 95%` prose/summary chunks | `wallet_response_email_ids_empty.json` (1,303 chunks), `ps1.json` (1,075), `ps2.json` (1,075), `peoplestrong_response.json` (1,072), `package-lock.json` (199), `pnpm-lock.yaml` (160) drowned real documents. |
| **Vector Top-K Starvation** | `WHERE embedding MATCH ?1 AND k = 30` | Multi-file top-K diversity | One 1,451-chunk PDF (`ACKO Response Sept 2.pdf`) + JSON blobs fill all 30 raw chunk slots before dedup, returning 1–2 files and dropping relevant docs. |
| **Chunking & Grounding** | Brute `1,200`-char slices (`chunks` split mid-word), filename-only prefix | Word-boundary chunks + Folder & File grounding | Word-splitting degrades subword tokenization; chunks lack folder context; metadata-only files (`.png`, `.pptx`, `>50MB`) have zero semantic coverage. |
| **Typo & Fuzzy Resilience** | Strict FTS5 prefix (`"tok"*`) | Sub-millisecond typo matching | Typos (`invoce`, `agrement`) return 0 FTS hits; added pure-Rust `strsim` Jaro-Winkler filename scoring. |
| **Warm Embedding Speed** | `9.35 ms – 13.25 ms` CPU (`with_intra_threads(2)`) | `< 10 ms` warm, `0 ms` cold block | Missing `GraphOptimizationLevel::Level3`, `with_memory_pattern(true)`, 4 intra threads, and overlay-wake pre-warming. |

---

## 2. Crate & Architecture Decisions

1. **Keep `sqlite-vec` (`0.1.9`) + Clean Corpus + High-K Per-File Aggregation (No heavy C++ ANN bloat):**
   - Once non-prose JSON/lock chunks (`~5,000+` junk chunks) are excluded, clean prose + document-title vectors drop to `< 2,500` rows (~`3.8 MB` float32), where `sqlite-vec` SIMD scan executes in **< 2 ms** cleanly inside the same single ACID `filo.db` file with zero external index drift.
   - Raising `search_vec` inner fetch to `k = (limit * 20).max(160)` and aggregating top-2 chunks per `file_id` eliminates single-document chunk monopolization.
2. **Add `strsim` (`0.11`, zero-dependency pure Rust):**
   - Adds sub-millisecond typo-tolerant filename & path matching (Jaro-Winkler similarity across normalized filename tokens) when exact prefix search misses or partially matches.
3. **Keep Quantized `bge-small-en-v1.5` (`32 MB` ONNX) + Upgrade ORT Session & Retrieval Pipeline:**
   - Verified empirically (`sim_relevant=0.778`, `sim_paraphrase=0.712`, `sim_unrelated=0.450`) when grounded with `"Folder: <parent> | File: <filename> | <chunk>"` and whole-word chunking (`~720` chars / `96` char overlap).
   - Enable `GraphOptimizationLevel::Level3`, `with_memory_pattern(true)`, `with_intra_threads(4)`, non-blocking `warm_async()` on overlay wake (`Option+Space`), and faster `45s` idle TTL unload.
4. **Stop Writing Redundant `tabular_cells` Rows & Add Startup Bloat Cleanup:**
   - All Excel/CSV lookups execute sub-2ms queries against row-grouped `fts_index` (`entity_type = 'cell'`). Dropping duplicate per-cell inserts into `tabular_cells` (while keeping the DDL table intact for schema compatibility) and pruning legacy `tabular_cells` + non-prose `vec_chunks` on startup cuts disk footprint from **1.47 GB -> < 60 MB** and accelerates spreadsheet indexing dramatically.
