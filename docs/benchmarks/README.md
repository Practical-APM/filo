# Fi/o Public Open Benchmark Suite

Run Fi/o's real core search, indexing, spreadsheet lookup, OCR, and voice speed tests locally on your own computer—zero cloud calls, zero telemetry, 100% reproducible.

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

Both scripts run `cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1` against this repository, capture your CPU/RAM/OS specs, extract the timing lines, and save a clean shareable report to `filo-rig-benchmark.md`.

---

## What It Measures

1. **Instant Name & Cell Lookup** — Exact filename and Excel cell matching on local SQLite FTS5.
2. **Fuzzy & Multi-File Bulk Indexing** — Indexing thousands of real local files and typo-tolerant matching.
3. **PDF & Image OCR** — Reading text out of local PDFs and images (macOS Vision / Windows WinRT / Linux Tesseract when installed).
4. **Local Semantic & Audio Speed** — Meaning-based vector lookup and voice noise-gate preprocessing without cloud APIs.

---

## Requirements

- [Rust toolchain](https://rustup.rs/) (`cargo` and `rustc`)
- Full Fi/o repository checkout (`git clone https://github.com/Practical-APM/filo.git`) so `filo-core` compiles locally in release mode.

---

## Submit Your Rig Results

1. Run the script inside the cloned `filo` repository folder.
2. Open the generated `filo-rig-benchmark.md` file and check its contents (no personal filenames or private data are included).
3. Paste the contents into a new GitHub Issue:
   [Submit Rig Benchmark Report](https://github.com/Practical-APM/filo/issues/new?title=%5BBenchmark%5D+Rig+Performance+Report)
