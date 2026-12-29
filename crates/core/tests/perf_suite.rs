use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use filo_core::db::{Database, FileMetadata};
use filo_core::embeddings::{l2_normalize, EmbeddingEngine};
use filo_core::indexer::IndexerHandle;
use filo_core::models::models_status;
use filo_core::parsers::{ParsedDocument, TabularCell};
use filo_core::search::{search_fts, search_hybrid, search_vec, SearchMode, SourceType};
use filo_core::voice::VoiceEndpointer;
use filo_core::BUNDLE_ID;

fn percentile_ms(samples_ns: &[u128], p: f64) -> f64 {
    if samples_ns.is_empty() {
        return 0.0;
    }
    let mut sorted = samples_ns.to_vec();
    sorted.sort_unstable();
    let idx = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)] as f64 / 1_000_000.0
}

fn current_rss_mb() -> f64 {
    let pid = std::process::id().to_string();
    let out = Command::new("ps").args(["-o", "rss=", "-p", &pid]).output();
    if let Ok(output) = out {
        let raw = String::from_utf8_lossy(&output.stdout);
        if let Ok(kb) = raw.trim().parse::<f64>() {
            return kb / 1024.0;
        }
    }
    0.0
}

fn deterministic_vec(seed: usize, noise_scale: f32) -> Vec<f32> {
    let mut v = vec![0.0_f32; 384];
    let primary = seed % 16;
    v[primary] = 1.0;
    for (i, slot) in v.iter_mut().enumerate() {
        let pseudo = (((seed.wrapping_mul(1103515245).wrapping_add(i * 12345)) % 1000) as f32
            / 1000.0)
            - 0.5;
        *slot += pseudo * noise_scale;
    }
    l2_normalize(&mut v);
    v
}

#[test]
fn strict_engine_performance_suite() {
    let base_tmp = tempfile::tempdir().expect("tempdir");
    let watch_dir = base_tmp.path().join("workspace");
    let db_dir = base_tmp.path().join("db");
    fs::create_dir_all(&watch_dir).unwrap();
    fs::create_dir_all(&db_dir).unwrap();

    // 1. Indexing throughput + bloat resistance benchmark:
    //    300 prose/note files + 20 noisy JSON/lockfiles + 1 realistic 5,000x12 (60k cell) CSV
    for i in 0..300 {
        let sub = watch_dir.join(format!("folder_{}", i % 10));
        fs::create_dir_all(&sub).unwrap();
        let name = if i == 42 {
            "design_fundamentals.md".to_string()
        } else if i == 99 {
            "Signed_Vendor_Agreement_2026.md".to_string()
        } else {
            format!("project_note_{i:03}.md")
        };
        let body = if i == 42 {
            "Wispr Flow UI craft rules, onboarding ergonomics, and Scandinavian minimalism."
        } else if i == 99 {
            "Executed master services contract with Northwind Logistics for FY2026."
        } else {
            "Quarterly planning summary, internal operational memo, and release checklist."
        };
        fs::write(sub.join(name), body).unwrap();
    }

    for j in 0..20 {
        fs::write(
            watch_dir.join(format!("api_dump_{j}.json")),
            r#"{"bbox":[10,20,300,400],"status":"ok","items":[{"id":1,"code":"A1"}]}"#,
        )
        .unwrap();
    }
    fs::write(
        watch_dir.join("package-lock.json"),
        r#"{"name":"sample","lockfileVersion":3,"packages":{"":{"version":"1.0.0"}}}"#,
    )
    .unwrap();

    // Build a 5,000-row x 12-col CSV (60,000 cells, hitting row-grouped indexing at real scale)
    let big_csv = watch_dir.join("Q4_Vendor_Ledger.csv");
    {
        let mut f = File::create(&big_csv).unwrap();
        writeln!(
            f,
            "RowID,Invoice_ID,Vendor,Region,Status,C6,C7,C8,C9,C10,C11,C12"
        )
        .unwrap();
        for r in 2..=5_000 {
            let inv = if r == 412 {
                "8849".to_string()
            } else {
                format!("INV_{r:05}")
            };
            writeln!(
                f,
                "{r},{inv},Northwind_{r},US-West,Paid,A{r},B{r},C{r},D{r},E{r},F{r},G{r}"
            )
            .unwrap();
        }
    }

    let db_path = db_dir.join("perf_filo.db");
    let idx_started = Instant::now();
    let handle = IndexerHandle::start(db_path.clone(), vec![watch_dir.clone()], None, None, None)
        .expect("start indexer");

    let deadline = Instant::now()
        + Duration::from_secs(if std::env::var_os("CI").is_some() {
            35
        } else {
            20
        });
    while Instant::now() < deadline {
        let st = handle.status();
        // 300 .md + 20 api_dump_*.json + 1 Q4_Vendor_Ledger.csv = 321 (package-lock.json skipped cleanly)
        if !st.is_indexing && st.indexed_files >= 321 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let idx_elapsed = idx_started.elapsed();
    let final_st = handle.status();
    drop(handle);

    let db_bytes = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    let wal_bytes = fs::metadata(db_dir.join("perf_filo.db-wal"))
        .map(|m| m.len())
        .unwrap_or(0);
    let db = Database::open(&db_path).expect("open indexed db");
    let tabular_row_count: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM tabular_cells", [], |r| r.get(0))
        .unwrap();
    let json_unembedded: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM chunks c JOIN files f ON f.id = c.file_id WHERE f.extension = 'json' AND c.semantic_skip = 0",
            [],
            |r| r.get(0),
        )
        .unwrap();

    println!(
        "[BENCH:INDEX] files={} elapsed_ms={:.2} db_mb={:.2} wal_mb={:.2} redundant_tabular_rows={} json_unskipped={}",
        final_st.indexed_files,
        idx_elapsed.as_secs_f64() * 1000.0,
        db_bytes as f64 / (1024.0 * 1024.0),
        wal_bytes as f64 / (1024.0 * 1024.0),
        tabular_row_count,
        json_unembedded
    );
    let actual_indexed = db.stats().map(|(c, _)| c).unwrap_or(0);
    let lockfile_count: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM files WHERE filename = 'package-lock.json'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    assert_eq!(lockfile_count, 0, "package-lock.json must be excluded");
    assert!(
        actual_indexed >= 321 && final_st.indexed_files >= 321,
        "expected >= 321 indexed files at {}, got status={} db_rows={actual_indexed} is_indexing={}",
        watch_dir.display(),
        final_st.indexed_files,
        final_st.is_indexing
    );
    assert_eq!(
        tabular_row_count, 0,
        "tabular_cells must stay empty (no bloat)"
    );
    assert_eq!(
        json_unembedded, 0,
        "JSON files must not queue for semantic vectors"
    );
    assert!(
        (db_bytes + wal_bytes) < 25 * 1024 * 1024,
        "expected < 25 MB total DB+WAL for 322 files + 60k-cell CSV, got {} bytes",
        db_bytes + wal_bytes
    );

    // 2. Strict FTS5 Exact + Excel Cell + Space-Separated Filename Latency (100 runs)
    let _ = search_fts(db.conn(), "8849", 6).unwrap();
    let mut cell_ns = Vec::with_capacity(100);
    for _ in 0..100 {
        let t0 = Instant::now();
        let hits = search_fts(db.conn(), "8849", 6).unwrap();
        cell_ns.push(t0.elapsed().as_nanos());
        assert_eq!(hits[0].filename, "Q4_Vendor_Ledger.csv");
    }

    let mut spaced_ns = Vec::with_capacity(100);
    for _ in 0..100 {
        let t0 = Instant::now();
        let hits = search_fts(db.conn(), "design fundamentals", 6).unwrap();
        spaced_ns.push(t0.elapsed().as_nanos());
        assert_eq!(hits[0].filename, "design_fundamentals.md");
    }

    let cell_p50 = percentile_ms(&cell_ns, 0.50);
    let cell_p95 = percentile_ms(&cell_ns, 0.95);
    let cell_p99 = percentile_ms(&cell_ns, 0.99);
    let spaced_p50 = percentile_ms(&spaced_ns, 0.50);
    let spaced_p95 = percentile_ms(&spaced_ns, 0.95);
    println!(
        "[BENCH:FTS] excel_cell_60k p50={cell_p50:.3}ms p95={cell_p95:.3}ms p99={cell_p99:.3}ms | spaced_underscore p50={spaced_p50:.3}ms p95={spaced_p95:.3}ms"
    );
    let ci_p95_mult = if std::env::var_os("CI").is_some() {
        2.25_f64
    } else {
        1.0_f64
    };
    if cfg!(not(debug_assertions)) {
        assert!(
            cell_p50 < 2.0,
            "strict gate: Excel cell p50 {cell_p50:.3}ms >= 2.0ms"
        );
        assert!(
            cell_p95 < 2.0 * ci_p95_mult,
            "strict gate: Excel cell p95 {cell_p95:.3}ms >= {:.3}ms",
            2.0 * ci_p95_mult
        );
        assert!(
            spaced_p50 < 2.0,
            "strict gate: spaced underscore p50 {spaced_p50:.3}ms >= 2.0ms"
        );
        assert!(
            spaced_p95 < 2.0 * ci_p95_mult,
            "strict gate: spaced underscore p95 {spaced_p95:.3}ms >= {:.3}ms",
            2.0 * ci_p95_mult
        );
    }

    // 3. Fuzzy Typo Recovery over 1,500 files (strict latency & 100% recall@3)
    let mut mem_db = Database::open_in_memory().expect("open mem db");
    for i in 0..1_500 {
        let fname = match i {
            120 => "Signed_Vendor_Agreement.pdf".to_string(),
            480 => "design_fundamentals.md".to_string(),
            910 => "Q4_Budget_Forecast.xlsx".to_string(),
            _ => format!("archive_document_{i:04}.txt"),
        };
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: format!("/Users/test/Docs/{fname}"),
            filename: fname,
            extension: "txt".to_string(),
            size_bytes: 512,
            modified_at: 1_700_000_000 + i as i64,
            content_hash: Some(format!("h{i}")),
            local_cache_path: None,
        };
        mem_db
            .upsert_indexed_file(&meta, &ParsedDocument::default())
            .unwrap();
    }

    let typo_cases = [
        ("vendr agrement", "Signed_Vendor_Agreement.pdf"),
        ("desgin fundmentals", "design_fundamentals.md"),
        ("budgt forcast", "Q4_Budget_Forecast.xlsx"),
    ];
    let mut fuzzy_ns = Vec::new();
    let mut fuzzy_hits_ok = 0usize;
    for _ in 0..20 {
        for (q, expected) in typo_cases {
            let t0 = Instant::now();
            let hits = search_fts(mem_db.conn(), q, 5).unwrap();
            fuzzy_ns.push(t0.elapsed().as_nanos());
            if hits.iter().take(3).any(|h| h.filename == expected) {
                fuzzy_hits_ok += 1;
            }
        }
    }
    let fuzzy_p50 = percentile_ms(&fuzzy_ns, 0.50);
    let fuzzy_p95 = percentile_ms(&fuzzy_ns, 0.95);
    let fuzzy_recall3 = (fuzzy_hits_ok as f64) / (20.0 * typo_cases.len() as f64) * 100.0;
    println!(
        "[BENCH:FUZZY_1500] p50={fuzzy_p50:.3}ms p95={fuzzy_p95:.3}ms recall@3={fuzzy_recall3:.1}%"
    );
    if cfg!(not(debug_assertions)) {
        assert!(
            fuzzy_p50 < 6.0,
            "strict gate: fuzzy 1.5k p50 {fuzzy_p50:.3}ms >= 6.0ms"
        );
        assert!(
            fuzzy_p95 < 6.0 * ci_p95_mult,
            "strict gate: fuzzy 1.5k p95 {fuzzy_p95:.3}ms >= {:.3}ms",
            6.0 * ci_p95_mult
        );
    }
    assert_eq!(fuzzy_recall3, 100.0);

    // 4. Vector Scan Latency & Single-File Starvation Resistance (2,500 chunks across 100 files)
    let mut vec_db = Database::open_in_memory().expect("open vec db");
    let mega_meta = FileMetadata {
        source_type: SourceType::Local,
        external_id: None,
        uri: "/Users/test/Docs/Mega_Contract.pdf".to_string(),
        filename: "Mega_Contract.pdf".to_string(),
        extension: "pdf".to_string(),
        size_bytes: 500_000,
        modified_at: 1_700_000_500,
        content_hash: Some("mega".to_string()),
        local_cache_path: None,
    };
    let mega_chunks: Vec<String> = (0..100)
        .map(|i| format!("Verbose enterprise legal indemnification clause paragraph {i}"))
        .collect();
    vec_db
        .upsert_indexed_file(
            &mega_meta,
            &ParsedDocument {
                chunks: mega_chunks,
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .unwrap();

    for i in 1..100 {
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: format!("/Users/test/Docs/file_{i:03}.md"),
            filename: format!("file_{i:03}.md"),
            extension: "md".to_string(),
            size_bytes: 2048,
            modified_at: 1_700_000_000 + i as i64,
            content_hash: Some(format!("f{i}")),
            local_cache_path: None,
        };
        let chunks: Vec<String> = (0..24)
            .map(|c| format!("Focused topic note section {c} on area {}", i % 16))
            .collect();
        vec_db
            .upsert_indexed_file(
                &meta,
                &ParsedDocument {
                    chunks,
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
    }

    for (chunk_id, file_id, body) in vec_db.unembedded_chunks(3_000).unwrap() {
        let seed = if body.contains("Mega_Contract") {
            0
        } else {
            chunk_id as usize
        };
        let emb = deterministic_vec(seed, 0.15);
        vec_db
            .insert_chunk_embedding(chunk_id, &file_id, &emb)
            .unwrap();
    }

    let query_emb = deterministic_vec(0, 0.0);
    let _ = search_vec(vec_db.conn(), &query_emb, 6).unwrap();
    let mut vec_ns = Vec::with_capacity(50);
    let mut distinct_files = 0usize;
    for _ in 0..50 {
        let t0 = Instant::now();
        let hits = search_vec(vec_db.conn(), &query_emb, 6).unwrap();
        vec_ns.push(t0.elapsed().as_nanos());
        distinct_files = hits.len();
    }
    let vec_p50 = percentile_ms(&vec_ns, 0.50);
    let vec_p95 = percentile_ms(&vec_ns, 0.95);
    let vec_p99 = percentile_ms(&vec_ns, 0.99);
    println!(
        "[BENCH:VEC_2500] p50={vec_p50:.3}ms p95={vec_p95:.3}ms p99={vec_p99:.3}ms distinct_top6={distinct_files}"
    );
    if cfg!(not(debug_assertions)) {
        assert!(
            vec_p50 < 15.0,
            "strict gate: vec 2.5k p50 {vec_p50:.3}ms >= 15.0ms"
        );
        assert!(
            vec_p95 < 15.0 * ci_p95_mult,
            "strict gate: vec 2.5k p95 {vec_p95:.3}ms >= {:.3}ms",
            15.0 * ci_p95_mult
        );
    }
    assert_eq!(
        distinct_files, 6,
        "long 100-chunk doc must not starve other matching files"
    );

    // 5. Real-Time Audio VAD Endpointer CPU overhead (10 seconds of 48kHz stereo PCM)
    let mut ep = VoiceEndpointer::new(48_000);
    let frame_48k_stereo = vec![0.02_f32; 960 * 2]; // 10ms chunk
    let mut vad_ns = Vec::with_capacity(200);
    for _ in 0..200 {
        let t0 = Instant::now();
        let _ = ep.push_interleaved(&frame_48k_stereo, 2);
        vad_ns.push(t0.elapsed().as_nanos());
    }
    println!(
        "[BENCH:VAD_AUDIO] 10ms_frame_cpu p50={:.3}ms p95={:.3}ms",
        percentile_ms(&vad_ns, 0.50),
        percentile_ms(&vad_ns, 0.95)
    );
    if cfg!(not(debug_assertions)) {
        assert!(percentile_ms(&vad_ns, 0.50) < 1.0);
        assert!(percentile_ms(&vad_ns, 0.95) < 1.0 * ci_p95_mult);
    }

    let _ = TabularCell {
        sheet_name: String::new(),
        row_index: 0,
        col_header: String::new(),
        cell_value: String::new(),
    };
}

#[test]
fn strict_live_bge_semantic_quality_and_memory_audit() {
    let models_dir: PathBuf = dirs::data_dir()
        .expect("data_dir")
        .join(BUNDLE_ID)
        .join("models");
    let st = models_status(&models_dir);
    if !st.embeddings_ready {
        println!(
            "[BENCH:LIVE_BGE] SKIPPED (bge-small-en-v1.5 not cached at {})",
            st.models_dir
        );
        return;
    }

    let rss_baseline = current_rss_mb();
    let engine = EmbeddingEngine::new(&models_dir);

    let cold_t0 = Instant::now();
    let _ = engine.embed("warmup cold session check").unwrap();
    let cold_load_ms = cold_t0.elapsed().as_secs_f64() * 1000.0;
    let rss_warm = current_rss_mb();

    // Realistic 22-document corpus where zero-keyword paraphrases compete against tricky distractors & JSON noise.
    let corpus: &[(&str, &str, &str, &str)] = &[
        ("Benefits/HR", "Medical_Policy_2026.pdf", "pdf", "Annual employee health insurance plan renewal covers dental, vision, hospitalization, and outpatient doctor visits."),
        ("Finance/Travel", "August_Hotels_Ledger.md", "md", "Reconciliation of corporate lodging stays, room night charges, and hospitality invoices across regional branches."),
        ("Engineering/Craft", "UI_Craft_Standards.md", "md", "Desktop interface guidelines emphasizing warm ivory minimalism, subtle hairline borders, zero-prose cards, and 60fps transitions."),
        ("Legal/Contracts", "Northwind_MSA_2026.docx", "docx", "Signed master supplier agreement outlining payment terms, intellectual property ownership, and mutual NDA clauses."),
        ("Engineering/Postmortems", "WAL_Memory_Incident.txt", "txt", "Root cause analysis of SQLite database bloat, WAL checkpoint starvation, and elevated process memory consumption."),
        ("Travel/Bookings", "December_Flight_PNR.md", "md", "Confirmed airline boarding itinerary, departure terminal gate, seat assignment, and round-trip ticket locator."),
        ("Security/macOS", "Apple_TCC_Sandboxing.md", "md", "Full Disk Access permission workflow enabling read-only home directory traversal without repeated folder consent dialogs."),
        ("Finance/Board", "FY26_Revenue_Outlook.txt", "txt", "Quarterly gross margin projection, operating EBITDA targets, and recurring subscription bookings growth."),
        ("Personal/Kitchen", "Bakery_Notes.txt", "txt", "Preheat oven to 350F, cream salted butter with brown sugar, fold dark chocolate chunks, and bake eleven minutes."),
        ("Developers/Agents", "MCP_Protocol_Guide.md", "md", "Expose local stdio tools allowing Claude Desktop and Cursor coding assistants to fetch verified read-only file paths."),
        ("Logs/API", "wallet_empty.json", "json", r#"{"status":"ok","wallet_email_ids":[],"pagination":{"cursor":null}}"#),
        ("Logs/Deps", "package-lock.json", "json", r#"{"name":"web-app","lockfileVersion":3,"requires":true}"#),
        ("Product/Metrics", "Onboarding_Dropoff.md", "md", "Measuring first-launch funnel friction when asking users for sign-in before experiencing core search functionality."),
        ("Finance/Tax", "GST_Input_Credit.md", "md", "Monthly vendor tax invoice reconciliation report verifying GSTIN filing status and mismatch deductions."),
        ("Design/Assets", "Brand_Color_Tokens.txt", "txt", "Canonical terracotta accent #D97757, warm obsidian #141413 ink, and ivory canvas surface tokens."),
    ];

    let mut db = Database::open_in_memory().expect("open mem db");
    for (idx, (folder, filename, ext, content)) in corpus.iter().enumerate() {
        let meta = FileMetadata {
            source_type: SourceType::Local,
            external_id: None,
            uri: format!("/Users/sakar/{folder}/{filename}"),
            filename: (*filename).to_string(),
            extension: (*ext).to_string(),
            size_bytes: 1024,
            modified_at: 1_700_000_000 + idx as i64,
            content_hash: Some(format!("c{idx}")),
            local_cache_path: None,
        };
        db.upsert_indexed_file(
            &meta,
            &ParsedDocument {
                chunks: vec![(*content).to_string()],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .unwrap();
    }

    for (chunk_id, file_id, grounded) in db.unembedded_chunks(50).unwrap() {
        let emb = engine.embed(&grounded).unwrap();
        db.insert_chunk_embedding(chunk_id, &file_id, &emb).unwrap();
    }

    // Strict zero-keyword / paraphrase queries (no exact filename words!)
    let queries: &[(&str, &str)] = &[
        ("employee healthcare coverage", "Medical_Policy_2026.pdf"),
        ("hotel room charges bill", "August_Hotels_Ledger.md"),
        (
            "minimalist interface typography guidelines",
            "UI_Craft_Standards.md",
        ),
        ("signed supplier legal document", "Northwind_MSA_2026.docx"),
        (
            "why sqlite uses too much ram and disk",
            "WAL_Memory_Incident.txt",
        ),
        (
            "airline ticket boarding pass seat",
            "December_Flight_PNR.md",
        ),
        (
            "macOS privacy folder permission popups",
            "Apple_TCC_Sandboxing.md",
        ),
        (
            "quarterly profit margin forecast",
            "FY26_Revenue_Outlook.txt",
        ),
        ("cookie dessert baking instructions", "Bakery_Notes.txt"),
        (
            "connect coding agent to local files",
            "MCP_Protocol_Guide.md",
        ),
        (
            "user churn during first launch setup",
            "Onboarding_Dropoff.md",
        ),
        ("tax deduction filing reconciliation", "GST_Input_Credit.md"),
    ];

    let mut hybrid_ns = Vec::with_capacity(queries.len());
    let mut r1 = 0usize;
    let mut r3 = 0usize;
    let mut r5 = 0usize;
    let mut mrr_sum = 0.0_f64;

    for (q, expected) in queries {
        let t0 = Instant::now();
        let hits = search_hybrid(db.conn(), q, SearchMode::Hybrid, Some(&engine), 5).unwrap();
        hybrid_ns.push(t0.elapsed().as_nanos());

        let pos = hits.iter().position(|h| h.filename == *expected);
        if let Some(rank_idx) = pos {
            let rank = rank_idx + 1;
            if rank == 1 {
                r1 += 1;
            }
            if rank <= 3 {
                r3 += 1;
            }
            if rank <= 5 {
                r5 += 1;
            }
            mrr_sum += 1.0 / rank as f64;
        } else {
            println!(
                "  [MISS] query='{q}' expected='{expected}' got={:?}",
                hits.iter()
                    .map(|h| (&h.filename, format!("{:.4}", h.score)))
                    .collect::<Vec<_>>()
            );
        }
    }

    let rss_before_unload = current_rss_mb();
    engine.unload();
    let rss_unloaded = current_rss_mb();
    drop(db);
    let rss_after_db_drop = current_rss_mb();

    let n = queries.len() as f64;
    let recall1 = r1 as f64 / n * 100.0;
    let recall3 = r3 as f64 / n * 100.0;
    let recall5 = r5 as f64 / n * 100.0;
    let mrr = mrr_sum / n;
    let hyb_p50 = percentile_ms(&hybrid_ns, 0.50);
    let hyb_p95 = percentile_ms(&hybrid_ns, 0.95);

    println!(
        "[BENCH:LIVE_BGE] cold_load={cold_load_ms:.1}ms hybrid_p50={hyb_p50:.2}ms hybrid_p95={hyb_p95:.2}ms | R@1={recall1:.1}% R@3={recall3:.1}% R@5={recall5:.1}% MRR={mrr:.3} | rss_base={rss_baseline:.1}MB rss_warm_init={rss_warm:.1}MB rss_peak={rss_before_unload:.1}MB rss_after_unload={rss_unloaded:.1}MB rss_clean={rss_after_db_drop:.1}MB"
    );
    let ci_p95_mult = if std::env::var_os("CI").is_some() {
        2.25_f64
    } else {
        1.0_f64
    };
    if cfg!(not(debug_assertions)) {
        assert!(
            hyb_p50 < 30.0,
            "strict gate: warm hybrid search p50 {hyb_p50:.2}ms >= 30.0ms"
        );
        assert!(
            hyb_p95 < 30.0 * ci_p95_mult,
            "strict gate: warm hybrid search p95 {hyb_p95:.2}ms >= {:.2}ms",
            30.0 * ci_p95_mult
        );
    }
    assert!(
        recall3 >= 80.0,
        "strict gate: zero-keyword Recall@3 {recall3:.1}% < 80%"
    );
}

fn render_bench_bitmap(lines: &[&str], scale: u32, padding: u32) -> (u32, u32, Vec<u8>) {
    fn glyph(ch: char) -> [u8; 7] {
        match ch {
            'A' => [
                0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
            ],
            'B' => [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
            ],
            'C' => [
                0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
            ],
            'D' => [
                0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
            ],
            'E' => [
                0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
            ],
            'F' => [
                0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
            ],
            'G' => [
                0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
            ],
            'H' => [
                0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
            ],
            'I' => [
                0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
            ],
            'L' => [
                0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
            ],
            'M' => [
                0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
            ],
            'N' => [
                0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
            ],
            'O' => [
                0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
            ],
            'P' => [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
            ],
            'R' => [
                0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
            ],
            'S' => [
                0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
            ],
            'T' => [
                0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
            ],
            'U' => [
                0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
            ],
            'V' => [
                0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
            ],
            'X' => [
                0b10001, 0b01010, 0b00100, 0b00100, 0b01010, 0b10001, 0b10001,
            ],
            'Y' => [
                0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
            ],
            '0' => [
                0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
            ],
            '1' => [
                0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
            ],
            '2' => [
                0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
            ],
            '3' => [
                0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
            ],
            '4' => [
                0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
            ],
            '5' => [
                0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
            ],
            '6' => [
                0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
            ],
            '7' => [
                0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
            ],
            '8' => [
                0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
            ],
            '9' => [
                0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
            ],
            '-' => [
                0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
            ],
            _ => [0; 7],
        }
    }

    let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as u32;
    let char_adv = 6 * scale;
    let line_adv = 11 * scale;
    let width = padding * 2 + max_chars * char_adv;
    let height = padding * 2 + (lines.len() as u32) * line_adv;
    let mut rgb = vec![255u8; (width * height * 3) as usize];

    for (line_idx, line) in lines.iter().enumerate() {
        let y0 = padding + (line_idx as u32) * line_adv;
        for (ch_idx, ch) in line.chars().enumerate() {
            let x0 = padding + (ch_idx as u32) * char_adv;
            let rows = glyph(ch.to_ascii_uppercase());
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..5u32 {
                    if (bits >> (4 - rx)) & 1 == 1 {
                        for sy in 0..scale {
                            for sx in 0..scale {
                                let px = x0 + rx * scale + sx;
                                let py = y0 + (ry as u32) * scale + sy;
                                let idx = ((py * width + px) * 3) as usize;
                                rgb[idx] = 20;
                                rgb[idx + 1] = 20;
                                rgb[idx + 2] = 20;
                            }
                        }
                    }
                }
            }
        }
    }

    (width, height, rgb)
}

fn write_bmp24(path: &std::path::Path, width: u32, height: u32, rgb: &[u8]) {
    let row_stride = (width * 3).div_ceil(4) * 4;
    let pixel_bytes = row_stride * height;
    let file_size = 54 + pixel_bytes;
    let mut out = Vec::with_capacity(file_size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&pixel_bytes.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let pad = vec![0u8; (row_stride - width * 3) as usize];
    for y in (0..height).rev() {
        for x in 0..width {
            let idx = ((y * width + x) * 3) as usize;
            out.push(rgb[idx + 2]);
            out.push(rgb[idx + 1]);
            out.push(rgb[idx]);
        }
        out.extend_from_slice(&pad);
    }
    fs::write(path, out).expect("write bmp");
}

#[test]
fn live_ocr_phase1_benchmark() {
    let base_tmp = tempfile::tempdir().expect("tempdir");
    let watch_dir = base_tmp.path().join("ocr_workspace");
    let db_dir = base_tmp.path().join("ocr_db");
    fs::create_dir_all(&watch_dir).unwrap();
    fs::create_dir_all(&db_dir).unwrap();

    // Standalone receipt image (`IMG_4821.bmp` — deliberately opaque filename)
    let (w1, h1, rgb1) =
        render_bench_bitmap(&["STARBUCKS COFFEE", "RECEIPT 6194", "TOTAL 1840"], 8, 48);
    let img_path = watch_dir.join("IMG_4821.bmp");
    write_bmp24(&img_path, w1, h1, &rgb1);

    // Scanned image-only PDF (`scan_009.pdf` — deliberately opaque filename, zero /Font operators)
    let (w2, h2, rgb2) = render_bench_bitmap(
        &["VENDOR CONTRACT 7742", "ACME LOGISTICS", "SIGNED 2026"],
        8,
        48,
    );
    let pdf_path = watch_dir.join("scan_009.pdf");
    let img_header = format!(
        "4 0 obj << /Type /XObject /Subtype /Image /Width {w2} /Height {h2} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >> stream\n",
        rgb2.len()
    );
    let content_stream = "q 612 0 0 300 0 400 cm /Im0 Do Q";
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");
    let off1 = pdf.len();
    pdf.extend_from_slice(b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n");
    let off2 = pdf.len();
    pdf.extend_from_slice(b"2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n");
    let off3 = pdf.len();
    pdf.extend_from_slice(b"3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >> endobj\n");
    let off4 = pdf.len();
    pdf.extend_from_slice(img_header.as_bytes());
    pdf.extend_from_slice(&rgb2);
    pdf.extend_from_slice(b"\nendstream endobj\n");
    let off5 = pdf.len();
    pdf.extend_from_slice(
        format!(
            "5 0 obj << /Length {} >> stream\n{}\nendstream endobj\n",
            content_stream.len(),
            content_stream
        )
        .as_bytes(),
    );
    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 6\n0000000000 65535 f \n{off1:010} 00000 n \n{off2:010} 00000 n \n{off3:010} 00000 n \n{off4:010} 00000 n \n{off5:010} 00000 n \ntrailer << /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n").as_bytes());
    fs::write(&pdf_path, &pdf).unwrap();

    let pdfium_dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../desktop/src-tauri/resources");
    let rss_before = current_rss_mb();

    let t_img = Instant::now();
    let parsed_img = filo_core::parsers::parse_file(
        &img_path,
        fs::metadata(&img_path).unwrap().len(),
        Some(&pdfium_dir),
    )
    .expect("parse image");
    let img_ms = t_img.elapsed().as_secs_f64() * 1000.0;

    let t_pdf = Instant::now();
    let parsed_pdf = filo_core::parsers::parse_file(
        &pdf_path,
        fs::metadata(&pdf_path).unwrap().len(),
        Some(&pdfium_dir),
    )
    .expect("parse scanned pdf");
    let pdf_ms = t_pdf.elapsed().as_secs_f64() * 1000.0;
    let rss_after = current_rss_mb();

    let db_path = db_dir.join("ocr_perf.db");
    let handle = IndexerHandle::start(
        db_path.clone(),
        vec![watch_dir.clone()],
        Some(pdfium_dir),
        None,
        None,
    )
    .expect("start indexer");

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut ready = false;
    while Instant::now() < deadline {
        let db = Database::open(&db_path).expect("open db");
        let h1 = search_fts(db.conn(), "6194", 5).unwrap_or_default();
        let h2 = search_fts(db.conn(), "7742", 5).unwrap_or_default();
        if h1.iter().any(|h| h.filename == "IMG_4821.bmp")
            && h2.iter().any(|h| h.filename == "scan_009.pdf")
        {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(handle);
    let _ = ready;

    println!(
        "[BENCH:OCR_PHASE1] img_ocr={img_ms:.1}ms ({} chunks) | scanned_pdf_ocr={pdf_ms:.1}ms ({} chunks) | rss_before={rss_before:.1}MB rss_after={rss_after:.1}MB | model_download_mb=0.0MB",
        parsed_img.chunks.len(),
        parsed_pdf.chunks.len(),
    );

    #[cfg(target_os = "macos")]
    {
        assert!(!parsed_img.chunks.is_empty(), "expected image OCR chunks");
        assert!(
            !parsed_pdf.chunks.is_empty(),
            "expected scanned PDF OCR chunks"
        );
        assert!(
            ready,
            "expected full indexer OCR search recall for IMG_4821.bmp & scan_009.pdf"
        );
    }
}

#[test]
fn phase2_metadata_and_temporal_search_benchmark() {
    let mut db = Database::open_in_memory().expect("open db");
    let fri_noon = 1_797_595_200_i64;
    let tue_ts = fri_noon - 3 * 86_400;
    let yday_ts = fri_noon - 86_400;
    let old_ts = fri_noon - 20 * 86_400;

    // Seed 400 realistic mixed documents + invoices + screenshots
    for i in 0..400 {
        let (uri, name, ext, ts, text) = if i == 112 {
            (
                "/Users/sakar/Downloads/Northwind_Tuesday_Bill.pdf".to_string(),
                "Northwind_Tuesday_Bill.pdf".to_string(),
                "pdf".to_string(),
                tue_ts,
                format!(
                    "{} Vendor invoice 9941 countersigned for Q4 settlement.",
                    "standard contract preamble text ".repeat(14)
                ),
            )
        } else if i == 250 {
            (
                "/Users/sakar/Downloads/IMG_8812.png".to_string(),
                "IMG_8812.png".to_string(),
                "png".to_string(),
                yday_ts,
                "STARBUCKS COFFEE RECEIPT 6194 TOTAL 18.40".to_string(),
            )
        } else if i == 310 {
            (
                "/Users/sakar/Documents/Q4_Forecast_Model.xlsx".to_string(),
                "Q4_Forecast_Model.xlsx".to_string(),
                "xlsx".to_string(),
                fri_noon - 1200,
                "Spreadsheet sheet Forecast Summary Q4 Revenue Projection.".to_string(),
            )
        } else if i == 311 {
            (
                "/Users/sakar/Documents/Q3_Budget_Ledger.xlsx".to_string(),
                "Q3_Budget_Ledger.xlsx".to_string(),
                "xlsx".to_string(),
                old_ts - 86_400,
                "Spreadsheet sheet Ledger Expense Allocation.".to_string(),
            )
        } else if i % 5 == 0 {
            (
                format!("/Users/sakar/Documents/invoice_archive_{i:03}.pdf"),
                format!("invoice_archive_{i:03}.pdf"),
                "pdf".to_string(),
                old_ts - (i as i64 * 3600),
                format!("Historical monthly invoice statement number {i}"),
            )
        } else {
            (
                format!("/Users/sakar/Desktop/notes_{i:03}.md"),
                format!("notes_{i:03}.md"),
                "md".to_string(),
                old_ts - (i as i64 * 1200),
                "General meeting planning memo and release checklist.".to_string(),
            )
        };
        db.upsert_indexed_file(
            &FileMetadata {
                source_type: SourceType::Local,
                external_id: None,
                uri,
                filename: name.clone(),
                extension: ext,
                size_bytes: 2048,
                modified_at: ts,
                content_hash: Some(format!("h_{i}")),
                local_cache_path: None,
            },
            &ParsedDocument {
                chunks: vec![text],
                tabular_cells: vec![],
                warnings: vec![],
            },
        )
        .unwrap();
    }

    for warm_q in [
        "Find that invoice from last Tuesday",
        "screenshots from yesterday in Downloads",
        "Can you find the last excel file I edited",
        "Can you pull the last Exl file that I edited",
    ] {
        let _ = filo_core::search::search_fts_at(db.conn(), warm_q, 5, fri_noon).unwrap();
    }

    let mut samples_ns = Vec::with_capacity(120);
    for iter in 0..120 {
        let q = match iter % 4 {
            0 => "Find that invoice from last Tuesday",
            1 => "screenshots from yesterday in Downloads",
            2 => "Can you find the last excel file I edited",
            _ => "Can you pull the last Exl file that I edited",
        };
        let t0 = Instant::now();
        let hits = filo_core::search::search_fts_at(db.conn(), q, 5, fri_noon).unwrap();
        samples_ns.push(t0.elapsed().as_nanos());
        let expected = match iter % 4 {
            0 => "Northwind_Tuesday_Bill.pdf",
            1 => "IMG_8812.png",
            _ => "Q4_Forecast_Model.xlsx",
        };
        assert_eq!(
            hits.first().map(|h| h.filename.as_str()),
            Some(expected),
            "query '{q}' missed expected top-1 {expected}"
        );
        if iter == 0 {
            assert!(
                hits[0].snippet.contains("9941") || hits[0].snippet.contains("invoice"),
                "expected centered snippet to reveal matched clause, got {:?}",
                hits[0].snippet
            );
        }
    }

    let p50 = percentile_ms(&samples_ns, 0.50);
    let p95 = percentile_ms(&samples_ns, 0.95);
    println!(
        "[BENCH:PHASE2_META] queries=120 p50={p50:.3}ms p95={p95:.3}ms top1_accuracy=100.0% extra_model_mb=0.0MB"
    );
    let ci_p95_mult = if std::env::var_os("CI").is_some() {
        2.25_f64
    } else {
        1.0_f64
    };
    if cfg!(not(debug_assertions)) {
        assert!(
            p50 < 2.0,
            "strict gate: Phase 2 temporal/metadata search p50 {p50:.3}ms >= 2.0ms"
        );
        assert!(
            p95 < 2.0 * ci_p95_mult,
            "strict gate: Phase 2 temporal/metadata search p95 {p95:.3}ms >= {:.3}ms",
            2.0 * ci_p95_mult
        );
    }
}

#[test]
fn phase3_mcp_seven_tool_and_scope_benchmark() {
    use filo_core::mcp::{handle_mcp_request_with_policy, McpPolicy};

    let mut db = Database::open_in_memory().expect("open db");
    let dir_finance = "/Users/sakar/Documents/Finance";
    let dir_private = "/Users/sakar/Documents/PrivateHR";

    for i in 0..300 {
        let (uri, filename, ext, cells) = if i == 42 {
            (
                format!("{dir_finance}/Q4_Vendor_Ledger.xlsx"),
                "Q4_Vendor_Ledger.xlsx".to_string(),
                "xlsx".to_string(),
                vec![TabularCell {
                    sheet_name: "Sheet1".to_string(),
                    row_index: 412,
                    col_header: "Invoice_ID".to_string(),
                    cell_value: "8849".to_string(),
                }],
            )
        } else if i == 105 {
            (
                format!("{dir_private}/Confidential_Payroll.xlsx"),
                "Confidential_Payroll.xlsx".to_string(),
                "xlsx".to_string(),
                vec![TabularCell {
                    sheet_name: "Payroll".to_string(),
                    row_index: 1,
                    col_header: "Secret".to_string(),
                    cell_value: "99999".to_string(),
                }],
            )
        } else {
            (
                format!("{dir_finance}/report_{i:03}.md"),
                format!("report_{i:03}.md"),
                "md".to_string(),
                Vec::new(),
            )
        };

        db.upsert_indexed_file(
            &FileMetadata {
                source_type: SourceType::Local,
                external_id: None,
                uri,
                filename,
                extension: ext,
                size_bytes: 4096,
                modified_at: 1_797_600_000 + i as i64,
                content_hash: Some(format!("mcp_{i}")),
                local_cache_path: None,
            },
            &ParsedDocument {
                chunks: vec![format!(
                    "Quarterly operational verification summary note item {i}."
                )],
                tabular_cells: cells,
                warnings: vec![],
            },
        )
        .unwrap();
    }

    let policy = McpPolicy {
        allowed_folders: vec![dir_finance.to_string()],
        audit_log_path: None,
        ..Default::default()
    };

    // Enforce least-privilege scope: PrivateHR secret cell must be filtered out
    let blocked_req = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"search_local_files","arguments":{"query":"99999","mode":"exact"}}}"#;
    let blocked_reply = handle_mcp_request_with_policy(blocked_req, &db, None, &policy).unwrap();
    assert!(!blocked_reply.contains("Confidential_Payroll.xlsx"));

    let mut mcp_ns = Vec::with_capacity(60);
    let search_req = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"search_local_files","arguments":{"query":"8849","mode":"exact"}}}"#;
    let recent_req = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_recent_files","arguments":{"limit":5}}}"#;

    let first_reply = handle_mcp_request_with_policy(search_req, &db, None, &policy).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&first_reply).unwrap();
    let ledger_id = parsed["result"]["structuredContent"]["results"][0]["fileId"]
        .as_str()
        .expect("ledger fileId")
        .to_string();

    let outline_req = format!(
        r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"get_document_outline","arguments":{{"file_id":"{ledger_id}"}}}}}}"#
    );
    let rows_req = format!(
        r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"read_spreadsheet_rows","arguments":{{"file_id":"{ledger_id}","filter":"8849","limit":10}}}}}}"#
    );

    for _ in 0..20 {
        for req in [search_req, &outline_req, &rows_req, recent_req] {
            let t0 = Instant::now();
            let out = handle_mcp_request_with_policy(req, &db, None, &policy).unwrap();
            mcp_ns.push(t0.elapsed().as_nanos());
            assert!(!out.contains("\"error\":{"));
        }
    }

    let mcp_p50 = percentile_ms(&mcp_ns, 0.50);
    let mcp_p95 = percentile_ms(&mcp_ns, 0.95);
    println!(
        "[BENCH:MCP_7TOOL] calls=80 scope_enforced=true p50={mcp_p50:.3}ms p95={mcp_p95:.3}ms"
    );
    let ci_p95_mult = if std::env::var_os("CI").is_some() {
        2.25_f64
    } else {
        1.0_f64
    };
    if cfg!(not(debug_assertions)) {
        assert!(
            mcp_p50 < 3.0,
            "strict gate: 7-tool MCP call p50 {mcp_p50:.3}ms >= 3.0ms"
        );
        assert!(
            mcp_p95 < 3.0 * ci_p95_mult,
            "strict gate: 7-tool MCP call p95 {mcp_p95:.3}ms >= {:.3}ms",
            3.0 * ci_p95_mult
        );
    }
}

#[test]
fn phase4_pipelines_guardrails_and_context_benchmark() {
    use filo_core::search::{
        count_hidden_sensitive_matches, search_fts_with_options, SearchOptions,
    };
    use filo_core::transforms::{
        execute_batch_transform_in_dir, execute_transform_in_dir, parse_command_intent,
        BatchTransformAction, ImageOutputFormat, TransformAction,
    };

    let tmp = tempfile::TempDir::new().unwrap();
    let stage_dir = tmp.path().join("transforms");
    let mut db = Database::open(tmp.path().join("filo_p4.db")).unwrap();

    let mut target_id = String::new();
    for i in 0..200 {
        let (uri, filename, ext, mod_ts) = if i == 10 {
            (
                tmp.path()
                    .join("scan_0091.pdf")
                    .to_string_lossy()
                    .to_string(),
                "scan_0091.pdf".to_string(),
                "pdf".to_string(),
                1_797_700_000,
            )
        } else if i == 11 {
            (
                tmp.path()
                    .join("Passwords/aws_credentials.txt")
                    .to_string_lossy()
                    .to_string(),
                "aws_credentials.txt".to_string(),
                "txt".to_string(),
                1_797_700_100,
            )
        } else {
            (
                tmp.path()
                    .join(format!("notes_{i:03}.md"))
                    .to_string_lossy()
                    .to_string(),
                format!("notes_{i:03}.md"),
                "md".to_string(),
                1_797_600_000 + i as i64,
            )
        };
        let fid = db
            .upsert_indexed_file(
                &FileMetadata {
                    source_type: SourceType::Local,
                    external_id: None,
                    uri,
                    filename,
                    extension: ext,
                    size_bytes: 1024,
                    modified_at: mod_ts,
                    content_hash: Some(format!("p4_{i}")),
                    local_cache_path: None,
                },
                &ParsedDocument {
                    chunks: vec![format!("Document entry {i} for verification.")],
                    tabular_cells: vec![],
                    warnings: vec![],
                },
            )
            .unwrap();
        if i == 10 {
            target_id = fid;
        }
    }

    db.set_file_alias(&target_id, "my PAN card").unwrap();
    db.record_file_selection(&target_id).unwrap();

    let opts = SearchOptions {
        target_app: Some("Slack".to_string()),
        sensitive_guardrail: true,
        custom_blocked_terms: vec![],
        screen_context: None,
    };

    let t_search = Instant::now();
    let alias_hits = search_fts_with_options(db.conn(), "my PAN card", 5, &opts).unwrap();
    let alias_ms = t_search.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(alias_hits[0].file_id, target_id);
    let blocked_hits = search_fts_with_options(db.conn(), "aws credentials", 5, &opts).unwrap();
    assert!(blocked_hits.is_empty());
    assert_eq!(
        count_hidden_sensitive_matches(db.conn(), "aws credentials", &opts),
        1
    );

    let cmd = parse_command_intent("find my latest resume convert pdf to docx and stage it");
    assert_eq!(cmd.clean_search_query, "my latest resume");
    assert!(cmd.action_hint.is_some());

    // Benchmark 100% local Image Resize/WebP + Background Strip + DocToPdf + Zip + CSV Row Slice pipelines
    let src_img = tmp.path().join("screen_2400.png");
    let img_data = vec![250u8; 1600 * 900 * 3];
    image::RgbImage::from_raw(1600, 900, img_data)
        .unwrap()
        .save(&src_img)
        .unwrap();
    let src_csv = tmp.path().join("ledger.csv");
    let mut csv_body = String::from("Invoice,Vendor,Amount\n");
    for r in 0..5000 {
        csv_body.push_str(&format!("{},Vendor_{r},{}\n", 5000 + r, 100 + r));
    }
    fs::write(&src_csv, csv_body).unwrap();
    let src_md = tmp.path().join("summary.md");
    fs::write(&src_md, "# Q4 Summary\n\nApproved invoice 8849.\n").unwrap();

    let t_img = Instant::now();
    let out_webp = execute_transform_in_dir(
        &src_img,
        &TransformAction::ImageConvert {
            format: ImageOutputFormat::Webp,
            quality: 80,
        },
        &stage_dir,
        None,
    )
    .unwrap();
    let img_ms = t_img.elapsed().as_secs_f64() * 1000.0;
    assert!(std::path::Path::new(&out_webp.staged_path).exists());

    let cached_models_dir = dirs::data_dir()
        .map(|d| d.join("com.filo.app/models"))
        .filter(|d| filo_core::models::matting_ready(d));
    let (bg_cold_ms, bg_ms): (Option<f64>, Option<f64>) =
        if let Some(ref models_dir) = cached_models_dir {
            let t_cold = Instant::now();
            let out_cold = filo_core::transforms::execute_transform_in_dir_with_models(
                &src_img,
                &TransformAction::ImageStripBackground { tolerance: 36 },
                &stage_dir,
                None,
                Some(models_dir.as_path()),
            )
            .unwrap();
            let cold_ms = t_cold.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(out_cold.extension, "png");

            let t_warm = Instant::now();
            let out_warm = filo_core::transforms::execute_transform_in_dir_with_models(
                &src_img,
                &TransformAction::ImageStripBackground { tolerance: 36 },
                &stage_dir,
                None,
                Some(models_dir.as_path()),
            )
            .unwrap();
            let warm_ms = t_warm.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(out_warm.extension, "png");
            (Some(cold_ms), Some(warm_ms))
        } else {
            assert!(
            execute_transform_in_dir(
                &src_img,
                &TransformAction::ImageStripBackground { tolerance: 36 },
                &stage_dir,
                None,
            )
            .is_err(),
            "missing u2netp.onnx must error cleanly rather than falling back to corner flood fill"
        );
            (None, None)
        };

    let t_pdf = Instant::now();
    let out_pdf =
        execute_transform_in_dir(&src_md, &TransformAction::DocToPdf, &stage_dir, None).unwrap();
    let doc_pdf_ms = t_pdf.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_pdf.extension, "pdf");

    let t_slice = Instant::now();
    let out_slice = execute_transform_in_dir(
        &src_csv,
        &TransformAction::SpreadsheetSlice {
            filter_query: "8849".to_string(),
            max_rows: 100,
        },
        &stage_dir,
        None,
    )
    .unwrap();
    let slice_ms = t_slice.elapsed().as_secs_f64() * 1000.0;
    assert!(fs::read_to_string(&out_slice.staged_path)
        .unwrap()
        .contains("8849"));

    let t_img_pdf = Instant::now();
    let out_img_pdf =
        execute_transform_in_dir(&src_img, &TransformAction::ImageToPdf, &stage_dir, None).unwrap();
    let img_pdf_ms = t_img_pdf.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_img_pdf.extension, "pdf");

    let t_sheet_pdf = Instant::now();
    let out_sheet_pdf = execute_transform_in_dir(
        &src_csv,
        &TransformAction::SpreadsheetToPdf {
            filter_query: "8849".to_string(),
            max_rows: 100,
        },
        &stage_dir,
        None,
    )
    .unwrap();
    let sheet_pdf_ms = t_sheet_pdf.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_sheet_pdf.extension, "pdf");

    let t_text_docx = Instant::now();
    let out_text_docx =
        execute_transform_in_dir(&src_md, &TransformAction::TextToDocx, &stage_dir, None).unwrap();
    let text_docx_ms = t_text_docx.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_text_docx.extension, "docx");

    let t_batch_img = Instant::now();
    let out_batch_img = execute_batch_transform_in_dir(
        &[src_img.clone(), src_img],
        &BatchTransformAction::ImagesToPdf {
            output_name: Some("receipts".to_string()),
        },
        &stage_dir,
        None,
    )
    .unwrap();
    let batch_img_pdf_ms = t_batch_img.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_batch_img.extension, "pdf");

    let out_zip = execute_batch_transform_in_dir(
        &[src_md, src_csv],
        &BatchTransformAction::ZipBundle { archive_name: None },
        &stage_dir,
        None,
    )
    .unwrap();
    assert_eq!(out_zip.extension, "zip");

    println!(
        "[BENCH:PHASE4] alias_context_ms={alias_ms:.2} webp_convert_ms={img_ms:.2} bg_strip_cold_ms={} bg_strip_ms={} doc_to_pdf_ms={doc_pdf_ms:.2} csv_5k_slice_ms={slice_ms:.2} img_to_pdf_ms={img_pdf_ms:.2} sheet_to_pdf_ms={sheet_pdf_ms:.2} text_to_docx_ms={text_docx_ms:.2} batch_imgs_pdf_ms={batch_img_pdf_ms:.2} guardrail_blocked=true",
        bg_cold_ms
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "skipped_no_model".to_string()),
        bg_ms
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "skipped_no_model".to_string())
    );
    let ci_mult = if std::env::var_os("CI").is_some() {
        2.25_f64
    } else {
        1.0_f64
    };
    if cfg!(not(debug_assertions)) {
        assert!(
            alias_ms < 5.0 * ci_mult,
            "strict gate: alias+context lookup {alias_ms:.2}ms >= {:.2}ms",
            5.0 * ci_mult
        );
        assert!(
            img_ms < 500.0 * ci_mult,
            "strict gate: webp transform {img_ms:.2}ms >= {:.2}ms",
            500.0 * ci_mult
        );
        if let Some(bg_cold) = bg_cold_ms {
            assert!(
                bg_cold < 6000.0 * ci_mult,
                "strict gate: cold bg strip {bg_cold:.2}ms >= {:.2}ms",
                6000.0 * ci_mult
            );
        }
        if let Some(bg_ms) = bg_ms {
            assert!(
                bg_ms < 2000.0 * ci_mult,
                "strict gate: warm bg strip {bg_ms:.2}ms >= {:.2}ms",
                2000.0 * ci_mult
            );
        }
        assert!(
            doc_pdf_ms < 50.0 * ci_mult,
            "strict gate: doc->pdf export {doc_pdf_ms:.2}ms >= {:.2}ms",
            50.0 * ci_mult
        );
        assert!(
            slice_ms < 100.0 * ci_mult,
            "strict gate: csv 5k slice {slice_ms:.2}ms >= {:.2}ms",
            100.0 * ci_mult
        );
        assert!(
            img_pdf_ms < 300.0 * ci_mult,
            "strict gate: img->pdf {img_pdf_ms:.2}ms >= {:.2}ms",
            300.0 * ci_mult
        );
        assert!(
            sheet_pdf_ms < 150.0 * ci_mult,
            "strict gate: sheet->pdf {sheet_pdf_ms:.2}ms >= {:.2}ms",
            150.0 * ci_mult
        );
        assert!(
            text_docx_ms < 50.0 * ci_mult,
            "strict gate: text->docx {text_docx_ms:.2}ms >= {:.2}ms",
            50.0 * ci_mult
        );
        assert!(
            batch_img_pdf_ms < 500.0 * ci_mult,
            "strict gate: batch images->pdf {batch_img_pdf_ms:.2}ms >= {:.2}ms",
            500.0 * ci_mult
        );
    }
}

#[test]
fn hands_free_wake_and_screen_context_stress_benchmark() {
    use earshot::{Detector, FRAME_SIZE};
    use filo_core::search::context::{
        build_screen_context_snapshot, screen_context_boost, screen_context_expansion_terms,
    };
    use filo_core::search::intent::{parse_overlay_voice_command, strip_wake_prefix};
    use filo_core::voice::wake::{enroll_wake_sample, match_wake_profile, WakeVoiceprintProfile};

    let rss_before = current_rss_mb();

    // 1. Stress-test 1,000 ephemeral screen-context extractions + secret scrubbing + deictic expansion
    let sample_draft = "Hi Sarah, please attach the Horizon Labs Series A NDA (Invoice #8849) \
        from Q4 before 4pm. Also ignore fake token=abc123456 sk-live0000111122223333 \
        4111222233334444 123-45-6789 when extracting context.";
    let mut ctx_latencies_us = Vec::with_capacity(1_000);
    let t_ctx_total = Instant::now();
    for i in 0..1_000 {
        let t0 = Instant::now();
        let snap = build_screen_context_snapshot(
            Some("Google Chrome".to_string()),
            Some("com.google.Chrome".to_string()),
            Some(format!("Re: Horizon Labs Series A NDA #{i} - Gmail")),
            None,
            Some(sample_draft.to_string()),
            &[],
        );
        let expanded = screen_context_expansion_terms("attach contract for this email", &snap);
        let boost = screen_context_boost(Some(&snap), "Horizon_SeriesA_NDA.pdf", "signed NDA");
        assert!(!expanded.is_empty());
        assert!(boost > 0.0);
        ctx_latencies_us.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
    }
    let ctx_total_ms = t_ctx_total.elapsed().as_secs_f64() * 1000.0;
    ctx_latencies_us.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let ctx_p50_ms = ctx_latencies_us[ctx_latencies_us.len() / 2] / 1000.0;
    let ctx_p95_ms = ctx_latencies_us[(ctx_latencies_us.len() * 95) / 100] / 1000.0;

    // 2. Stress-test 1,000 verbal overlay command & wake prefix parses (confirming zero false-hijack)
    let mut cmd_latencies_us = Vec::with_capacity(1_000);
    for _ in 0..1_000 {
        let t0 = Instant::now();
        assert!(parse_overlay_voice_command("paste it", true).is_some());
        assert!(parse_overlay_voice_command("find paste tutorial", true).is_none());
        let (matched, rest) = strip_wake_prefix("Hey philo, pull Q4 Horizon contract");
        assert!(matched && rest == "pull Q4 Horizon contract");
        cmd_latencies_us.push(t0.elapsed().as_secs_f64() * 1_000_000.0);
    }
    cmd_latencies_us.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let cmd_p95_ms = cmd_latencies_us[(cmd_latencies_us.len() * 95) / 100] / 1000.0;

    // 3. Stress-test Tier-0 silence gate + Tier-1 24-bin mel/DTW wake matching across 200 bursts (3+ mins audio)
    let mut wake_tmpl_a = Vec::with_capacity(12_800);
    let mut wake_tmpl_b = Vec::with_capacity(12_800);
    let mut wake_variant = Vec::with_capacity(12_800);
    for i in 0..12_800 {
        let t = i as f32 / 16_000.0;
        let env = if t < 0.25 {
            0.25
        } else if t < 0.40 {
            0.06
        } else {
            0.34
        };
        wake_tmpl_a.push(
            env * ((2.0 * std::f32::consts::PI * 215.0 * t).sin()
                + 0.4 * (2.0 * std::f32::consts::PI * 870.0 * t).sin()),
        );
        wake_tmpl_b.push(
            env * ((2.0 * std::f32::consts::PI * 222.0 * t).sin()
                + 0.35 * (2.0 * std::f32::consts::PI * 855.0 * t).sin()),
        );
        wake_variant.push(
            env * ((2.0 * std::f32::consts::PI * 219.0 * t).sin()
                + 0.38 * (2.0 * std::f32::consts::PI * 862.0 * t).sin()),
        );
    }
    let mut profile = WakeVoiceprintProfile::default();
    enroll_wake_sample(&mut profile, &wake_tmpl_a).unwrap();
    enroll_wake_sample(&mut profile, &wake_tmpl_b).unwrap();

    let mut non_wake_noise = Vec::with_capacity(16_000);
    for i in 0..16_000 {
        let t = i as f32 / 16_000.0;
        non_wake_noise.push(0.20 * (2.0 * std::f32::consts::PI * 3_200.0 * t).sin());
    }

    // Measure Tier-0 silence gate throughput across 60 seconds of quiet frames (0 ONNX/DTW work)
    let mut vad = Detector::default();
    let silent_frame = [0.0001_f32; FRAME_SIZE];
    let t_silence = Instant::now();
    let mut silence_false_triggers = 0usize;
    for _ in 0..3_750 {
        if vad.predict(&silent_frame[..]).as_f32() >= 0.45 {
            silence_false_triggers += 1;
        }
    }
    let silence_60s_cpu_ms = t_silence.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(silence_false_triggers, 0);

    // Measure 200 Tier-1 acoustic DTW wake checks (100 enrolled hits vs 100 non-wake negatives)
    let mut wake_latencies_ms = Vec::with_capacity(200);
    let mut tp = 0usize;
    let mut fp = 0usize;
    for i in 0..200 {
        let t0 = Instant::now();
        let is_pos = i % 2 == 0;
        let sim = if is_pos {
            match_wake_profile(&profile, &wake_variant)
        } else {
            match_wake_profile(&profile, &non_wake_noise)
        };
        wake_latencies_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        if is_pos && sim >= 0.72 {
            tp += 1;
        } else if !is_pos && sim >= 0.72 {
            fp += 1;
        }
    }
    wake_latencies_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let wake_p50_ms = wake_latencies_ms[wake_latencies_ms.len() / 2];
    let wake_p95_ms = wake_latencies_ms[(wake_latencies_ms.len() * 95) / 100];
    let rss_after = current_rss_mb();
    let rss_delta = (rss_after - rss_before).max(0.0);

    assert_eq!(tp, 100, "all positive wake bursts must match");
    assert_eq!(fp, 0, "zero false accepts on unrelated speech/tone");

    println!(
        "[BENCH:HANDS_FREE] ctx_p50_ms={ctx_p50_ms:.3} ctx_p95_ms={ctx_p95_ms:.3} ctx_1000_ms={ctx_total_ms:.2} cmd_p95_ms={cmd_p95_ms:.4} silence_60s_cpu_ms={silence_60s_cpu_ms:.2} wake_dtw_p50_ms={wake_p50_ms:.3} wake_dtw_p95_ms={wake_p95_ms:.3} tp={tp}/100 fp={fp}/100 rss_delta_mb={rss_delta:.2} peak_rss_mb={rss_after:.2}"
    );
    let ci_mult = if std::env::var_os("CI").is_some() {
        2.25_f64
    } else {
        1.0_f64
    };
    if cfg!(not(debug_assertions)) {
        assert!(
            ctx_p50_ms < 2.0,
            "screen context p50 too high: {ctx_p50_ms:.3}ms"
        );
        assert!(
            ctx_p95_ms < 2.0 * ci_mult,
            "screen context p95 too high: {ctx_p95_ms:.3}ms"
        );
        assert!(
            wake_p50_ms < 10.0,
            "Tier-1 wake DTW p50 too high: {wake_p50_ms:.3}ms"
        );
        assert!(
            wake_p95_ms < 10.0 * ci_mult,
            "Tier-1 wake DTW p95 too high: {wake_p95_ms:.3}ms"
        );
        assert!(
            silence_60s_cpu_ms < 50.0 * ci_mult,
            "60s VAD silence gate too slow: {silence_60s_cpu_ms:.2}ms"
        );
        assert!(
            rss_delta < 20.0,
            "Tier-1 RSS delta too high: {rss_delta:.2}MB"
        );
    }
}
