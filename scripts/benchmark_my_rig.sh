#!/usr/bin/env bash
set -euo pipefail

# Fi/o Public Reproducible Performance Benchmark Runner (macOS / Linux)
# Runs the exact release-mode `crates/core/tests/perf_suite.rs` suite on your rig
# and writes JSON + Markdown reports for public community verification.

OS_NAME="$(uname -s)"
ARCH_NAME="$(uname -m)"
if [ "$OS_NAME" = "Darwin" ]; then
  CPU_MODEL="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo "Apple Silicon")"
  MEM_GB="$(( $(sysctl -n hw.memsize 2>/dev/null || echo 0) / 1024 / 1024 / 1024 ))"
else
  CPU_MODEL="$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | xargs || echo "$ARCH_NAME CPU")"
  MEM_GB="$(( $(grep -m1 'MemTotal' /proc/meminfo 2>/dev/null | awk '{print $2}' || echo 0) / 1024 / 1024 ))"
fi

echo "=== Fi/o Open Benchmark Runner ==="
echo "Hardware: $OS_NAME ($ARCH_NAME) · $CPU_MODEL · ${MEM_GB} GB RAM"
echo "Running: cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1"

RAW_LOG="$(mktemp)"
cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1 | tee "$RAW_LOG"

FTS_LINE="$(grep '\[BENCH:FTS\]' "$RAW_LOG" || true)"
FUZZY_LINE="$(grep '\[BENCH:FUZZY_1500\]' "$RAW_LOG" || true)"
META_LINE="$(grep '\[BENCH:PHASE2_META\]' "$RAW_LOG" || true)"
OCR_LINE="$(grep '\[BENCH:OCR_PHASE1\]' "$RAW_LOG" || true)"
BGE_LINE="$(grep '\[BENCH:LIVE_BGE\]' "$RAW_LOG" || true)"
VAD_LINE="$(grep '\[BENCH:VAD_AUDIO\]' "$RAW_LOG" || true)"

OUT_MD="filo-rig-benchmark.md"
cat << EOF > "$OUT_MD"
# Fi/o Community Rig Benchmark Report

- **OS:** $OS_NAME ($ARCH_NAME)
- **CPU:** $CPU_MODEL
- **Memory:** ${MEM_GB} GB RAM
- **Timestamp (UTC):** $(date -u +"%Y-%m-%dT%H:%M:%SZ")
- **Command:** \`cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1\`

\`\`\`text
$FTS_LINE
$FUZZY_LINE
$META_LINE
$OCR_LINE
$BGE_LINE
$VAD_LINE
\`\`\`
EOF

rm -f "$RAW_LOG"
echo ""
echo "Saved report to: $OUT_MD"
echo "Submit this report cleanly via GitHub Issues: https://github.com/Practical-APM/filo/issues/new"
