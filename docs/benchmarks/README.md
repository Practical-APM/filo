# Fi/o Public Open Benchmark Suite

Run Fi/o's real local search, indexing, spreadsheet lookup, OCR, voice noise-filter, and 7-tool Local MCP speed tests on your own computer—zero cloud calls, zero telemetry, 100% reproducible.

---

## Quick Start

### macOS or Linux

```bash
chmod +x scripts/benchmark_my_rig.sh
./scripts/benchmark_my_rig.sh
```

### Windows (PowerShell)

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
.\scripts\benchmark_my_rig.ps1
```

Both scripts run `cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1` and generate **three shareable report files** in your project folder:
1. `filo-rig-benchmark.json` — structured metrics + hardware info (ideal for instant upload onto the Performance page).
2. `filo-rig-benchmark.csv` — spreadsheet-friendly table (also accepted on the Performance page).
3. `filo-rig-benchmark.md` — clean human-readable report (also accepted on the Performance page or GitHub Issues).

---

## What It Covers Across Every Pillar

1. **Bulk Indexing & Storage Efficiency** — 322 mixed files + 60,000-cell workbook indexing & SQLite database footprint.
2. **Instant Name & Excel Cell Lookup** — `p50` / `p95` / `p99` latency for exact filename and single-cell lookups.
3. **Fuzzy Typo Forgiveness** — Typo-tolerant recall across 1,500 files under 6 ms.
4. **Natural Date & Metadata Queries** — Relative date, type, and partial speech-transcript queries (`100% Top-1`).
5. **Semantic Vector Scan & Live BGE Recall** — Multi-chunk cosine scan & paraphrase ranking accuracy (`MRR`, `R@1/3/5`, plus RAM lifecycle).
6. **PDF & Image OCR** — Offline text extraction from receipt screenshots and image-only scanned PDFs.
7. **Real-Time Audio Noise Gate Overhead** — 48 kHz voice activity frame CPU timing (`< 1 ms`).
8. **Local MCP 7-Tool & Folder Scope Security** — End-to-end tool roundtrip latency and least-privilege folder exclusion verification.

---

## View or Submit Your Results

- **Upload Directly on the Platform:** Open Fi/o's **Performance** page and upload your `filo-rig-benchmark.json`, `filo-rig-benchmark.csv`, or `filo-rig-benchmark.md` file to inspect and pin your hardware results locally in seconds.
- **Optional Public GitHub Log:** Paste `filo-rig-benchmark.md` into a [Benchmark Report Issue](https://github.com/Practical-APM/filo/issues/new?title=%5BBenchmark%5D+Rig+Performance+Report) to publish your hardware numbers alongside official runs.
