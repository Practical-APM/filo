#!/usr/bin/env bash
set -euo pipefail

# Fi/o Public Reproducible Performance Benchmark Runner (macOS / Linux)
# Executes release-mode `crates/core/tests/perf_suite.rs` locally on your hardware
# and saves JSON, CSV, and Markdown reports (`filo-rig-benchmark.{json,csv,md}`)
# so you can upload any of them directly onto the Fi/o Performance page.

OS_NAME="$(uname -s)"
ARCH_NAME="$(uname -m)"
if [ "$OS_NAME" = "Darwin" ]; then
  PLATFORM="macos"
  CPU_MODEL="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo "Apple Silicon")"
  MEM_GB="$(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1024 / 1024 / 1024 ))"
else
  PLATFORM="linux"
  CPU_MODEL="$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | xargs || echo "$ARCH_NAME CPU")"
  MEM_GB="$(( $(grep -m1 'MemTotal' /proc/meminfo 2>/dev/null | awk '{print $2}' || echo 0) / 1024 / 1024 ))"
fi

TIMESTAMP_UTC="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"

echo "=== Fi/o Open Benchmark Runner ==="
echo "Hardware: $OS_NAME ($ARCH_NAME) · $CPU_MODEL · ${MEM_GB} GB RAM"
echo "Running: cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1"

RAW_LOG="$(mktemp)"
cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1 | tee "$RAW_LOG"

INDEX_LINE="$(grep '\[BENCH:INDEX\]' "$RAW_LOG" || true)"
FTS_LINE="$(grep '\[BENCH:FTS\]' "$RAW_LOG" || true)"
FUZZY_LINE="$(grep '\[BENCH:FUZZY_1500\]' "$RAW_LOG" || true)"
VEC_LINE="$(grep '\[BENCH:VEC_2500\]' "$RAW_LOG" || true)"
VAD_LINE="$(grep '\[BENCH:VAD_AUDIO\]' "$RAW_LOG" || true)"
BGE_LINE="$(grep '\[BENCH:LIVE_BGE\]' "$RAW_LOG" || true)"
OCR_LINE="$(grep '\[BENCH:OCR_PHASE1\]' "$RAW_LOG" || true)"
META_LINE="$(grep '\[BENCH:PHASE2_META\]' "$RAW_LOG" || true)"
MCP_LINE="$(grep '\[BENCH:MCP_7TOOL\]' "$RAW_LOG" || true)"
PHASE4_LINE="$(grep '\[BENCH:PHASE4\]' "$RAW_LOG" || true)"

OUT_MD="filo-rig-benchmark.md"
OUT_JSON="filo-rig-benchmark.json"
OUT_CSV="filo-rig-benchmark.csv"

export PLATFORM OS_NAME ARCH_NAME CPU_MODEL MEM_GB TIMESTAMP_UTC RAW_LOG OUT_JSON OUT_CSV

python3 - << 'PYEOF'
import csv
import json
import os
import re

with open(os.environ["RAW_LOG"], "r", encoding="utf-8", errors="ignore") as f:
    raw = f.read()

lines = [line.strip() for line in raw.splitlines() if "[BENCH:" in line]

def find_num(pattern, text):
    m = re.search(pattern, text)
    return float(m.group(1)) if m else None

fts_line = next((l for l in lines if "[BENCH:FTS]" in l), "")
fuzzy_line = next((l for l in lines if "[BENCH:FUZZY_1500]" in l), "")
vec_line = next((l for l in lines if "[BENCH:VEC_2500]" in l), "")
vad_line = next((l for l in lines if "[BENCH:VAD_AUDIO]" in l), "")
ocr_line = next((l for l in lines if "[BENCH:OCR_PHASE1]" in l), "")
meta_line = next((l for l in lines if "[BENCH:PHASE2_META]" in l), "")
mcp_line = next((l for l in lines if "[BENCH:MCP_7TOOL]" in l), "")
phase4_line = next((l for l in lines if "[BENCH:PHASE4]" in l), "")
bge_line = next((l for l in lines if "[BENCH:LIVE_BGE]" in l), "")
idx_line = next((l for l in lines if "[BENCH:INDEX]" in l), "")

metrics = [
    {"area": "Bulk Indexing (322 files + 60k cells)", "measured": f"{find_num(r'elapsed_ms=([0-9.]+)', idx_line) or 'N/A'} ms · {find_num(r'db_mb=([0-9.]+)', idx_line) or 'N/A'} MB DB", "target": "Under 25 MB DB", "status": "Measured"},
    {"area": "Keyword & spreadsheet search (60k cells)", "measured": f"{find_num(r'p50=([0-9.]+)ms', fts_line) or 'N/A'} ms p50 · {find_num(r'p95=([0-9.]+)ms', fts_line) or 'N/A'} ms p95", "target": "Under 2 ms", "status": "Measured"},
    {"area": "Typo forgiveness (1,500 files)", "measured": f"{find_num(r'p50=([0-9.]+)ms', fuzzy_line) or 'N/A'} ms p50 · {find_num(r'recall@3=([0-9.]+)%', fuzzy_line) or 'N/A'}% recall", "target": "Under 6 ms · 100%", "status": "Measured"},
    {"area": "Natural date & type queries", "measured": f"{find_num(r'p50=([0-9.]+)ms', meta_line) or 'N/A'} ms p50 · {find_num(r'top1_accuracy=([0-9.]+)%', meta_line) or 'N/A'}% Top-1", "target": "Under 2 ms · 100%", "status": "Measured"},
    {"area": "Vector semantic scan (2,500 chunks)", "measured": f"{find_num(r'p50=([0-9.]+)ms', vec_line) or 'N/A'} ms p50 · {find_num(r'p95=([0-9.]+)ms', vec_line) or 'N/A'} ms p95", "target": "Under 15 ms", "status": "Measured"},
    {"area": "OCR on receipt image & scanned PDF", "measured": f"{find_num(r'img_ocr=([0-9.]+)ms', ocr_line) or 'N/A'} ms img · {find_num(r'scanned_pdf_ocr=([0-9.]+)ms', ocr_line) or 'N/A'} ms pdf", "target": "Under 500 ms/page", "status": "Measured"},
    {"area": "Local MCP 7-tool & scope enforcement", "measured": f"{find_num(r'p50=([0-9.]+)ms', mcp_line) or 'N/A'} ms p50 · {find_num(r'p95=([0-9.]+)ms', mcp_line) or 'N/A'} ms p95", "target": "Under 3 ms", "status": "Measured"},
    {"area": "Phase 4 Transforms, Aliases & Guardrails", "measured": f"{find_num(r'alias_context_ms=([0-9.]+)', phase4_line) or 'N/A'} ms alias · {find_num(r'webp_convert_ms=([0-9.]+)', phase4_line) or 'N/A'} ms WebP · {find_num(r'doc_to_pdf_ms=([0-9.]+)', phase4_line) or 'N/A'} ms PDF · {find_num(r'text_to_docx_ms=([0-9.]+)', phase4_line) or 'N/A'} ms Word · {find_num(r'csv_5k_slice_ms=([0-9.]+)', phase4_line) or 'N/A'} ms 5k CSV slice", "target": "Under 5 ms alias · < 500 ms prep", "status": "Measured"},
    {"area": "Real-time audio frame VAD CPU", "measured": f"{find_num(r'p50=([0-9.]+)ms', vad_line) or 'N/A'} ms per 10ms frame", "target": "Under 1 ms", "status": "Measured"},
    {"area": "Live semantic model (when cached)", "measured": "Not cached on rig (skipped)" if "SKIPPED" in bge_line else f"{find_num(r'hybrid_p50=([0-9.]+)ms', bge_line) or 'N/A'} ms · R@1 {find_num(r'R@1=([0-9.]+)%', bge_line) or 'N/A'}%", "target": "Under 30 ms · 80%+ R@3", "status": "Skipped" if "SKIPPED" in bge_line else "Measured"},
]

payload = {
    "schemaVersion": "1.0",
    "filoVersion": "v0.5.0",
    "platform": os.environ["PLATFORM"],
    "os": f'{os.environ["OS_NAME"]} ({os.environ["ARCH_NAME"]})',
    "cpu": os.environ["CPU_MODEL"],
    "ramGb": int(os.environ["MEM_GB"] or 0),
    "timestampUtc": os.environ["TIMESTAMP_UTC"],
    "metrics": metrics,
    "rawLines": lines,
}

with open(os.environ["OUT_JSON"], "w", encoding="utf-8") as jf:
    json.dump(payload, jf, indent=2)

with open(os.environ["OUT_CSV"], "w", encoding="utf-8", newline="") as cf:
    w = csv.writer(cf)
    w.writerow(["Platform", "OS", "CPU", "RAM_GB", "Timestamp_UTC", "Area", "Measured", "Target", "Status"])
    for m in metrics:
        w.writerow([payload["platform"], payload["os"], payload["cpu"], payload["ramGb"], payload["timestampUtc"], m["area"], m["measured"], m["target"], m["status"]])
PYEOF

cat << EOF > "$OUT_MD"
# Fi/o Community Rig Benchmark Report

- **Platform:** $PLATFORM
- **OS:** $OS_NAME ($ARCH_NAME)
- **CPU:** $CPU_MODEL
- **Memory:** ${MEM_GB} GB RAM
- **Timestamp (UTC):** $TIMESTAMP_UTC
- **Command:** \`cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1\`

\`\`\`text
$INDEX_LINE
$FTS_LINE
$FUZZY_LINE
$VEC_LINE
$VAD_LINE
$BGE_LINE
$OCR_LINE
$META_LINE
$MCP_LINE
$PHASE4_LINE
\`\`\`
EOF

rm -f "$RAW_LOG"
echo ""
echo "Saved reports cleanly:"
echo "  - $OUT_JSON  (upload directly on Fi/o Performance page)"
echo "  - $OUT_CSV   (spreadsheet-ready + uploadable on Fi/o Performance page)"
echo "  - $OUT_MD    (readable report + uploadable on Fi/o Performance page)"
echo "Optional GitHub submission: https://github.com/Practical-APM/filo/issues/new"
