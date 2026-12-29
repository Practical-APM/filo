$ErrorActionPreference = "Stop"

# Fi/o Public Reproducible Performance Benchmark Runner (Windows PowerShell)
# Generates JSON, CSV, and Markdown reports (`filo-rig-benchmark.{json,csv,md}`)
# so you can upload any format directly onto the Fi/o Performance page.

$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name).Trim()
$ramGb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
$osDesc = "Windows ($env:PROCESSOR_ARCHITECTURE)"
$utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")

Write-Host "=== Fi/o Open Benchmark Runner (Windows) ===" -ForegroundColor Cyan
Write-Host "Hardware: $osDesc · $cpu · $ramGb GB RAM"
Write-Host "Running: cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1"

$raw = & cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1 2>&1
$raw | ForEach-Object { Write-Host $_ }

$benchLines = @($raw | Where-Object { $_ -match '\[BENCH:' } | ForEach-Object { $_.ToString().Trim() })

function Extract-Num([string]$line, [string]$pattern) {
  if ($line -match $pattern) { return $Matches[1] }
  return "N/A"
}

$idxLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:INDEX\]' } | Select-Object -First 1) -as [string]
$ftsLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:FTS\]' } | Select-Object -First 1) -as [string]
$fuzzyLine = ($benchLines | Where-Object { $_ -match '\[BENCH:FUZZY_1500\]' } | Select-Object -First 1) -as [string]
$metaLine  = ($benchLines | Where-Object { $_ -match '\[BENCH:PHASE2_META\]' } | Select-Object -First 1) -as [string]
$vecLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:VEC_2500\]' } | Select-Object -First 1) -as [string]
$ocrLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:OCR_PHASE1\]' } | Select-Object -First 1) -as [string]
$mcpLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:MCP_7TOOL\]' } | Select-Object -First 1) -as [string]
$phase4Line = ($benchLines | Where-Object { $_ -match '\[BENCH:PHASE4\]' } | Select-Object -First 1) -as [string]
$vadLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:VAD_AUDIO\]' } | Select-Object -First 1) -as [string]
$bgeLine   = ($benchLines | Where-Object { $_ -match '\[BENCH:LIVE_BGE\]' } | Select-Object -First 1) -as [string]

$metrics = @(
  @{ area = "Bulk Indexing (322 files + 60k cells)"; measured = "$(Extract-Num $idxLine 'elapsed_ms=([0-9.]+)') ms · $(Extract-Num $idxLine 'db_mb=([0-9.]+)') MB DB"; target = "Under 25 MB DB"; status = "Measured" },
  @{ area = "Keyword & spreadsheet search (60k cells)"; measured = "$(Extract-Num $ftsLine 'p50=([0-9.]+)ms') ms p50 · $(Extract-Num $ftsLine 'p95=([0-9.]+)ms') ms p95"; target = "Under 2 ms"; status = "Measured" },
  @{ area = "Typo forgiveness (1,500 files)"; measured = "$(Extract-Num $fuzzyLine 'p50=([0-9.]+)ms') ms p50 · $(Extract-Num $fuzzyLine 'recall@3=([0-9.]+)%')% recall"; target = "Under 6 ms · 100%"; status = "Measured" },
  @{ area = "Natural date & type queries"; measured = "$(Extract-Num $metaLine 'p50=([0-9.]+)ms') ms p50 · $(Extract-Num $metaLine 'top1_accuracy=([0-9.]+)%')% Top-1"; target = "Under 2 ms · 100%"; status = "Measured" },
  @{ area = "Vector semantic scan (2,500 chunks)"; measured = "$(Extract-Num $vecLine 'p50=([0-9.]+)ms') ms p50 · $(Extract-Num $vecLine 'p95=([0-9.]+)ms') ms p95"; target = "Under 15 ms"; status = "Measured" },
  @{ area = "OCR on receipt image & scanned PDF"; measured = "$(Extract-Num $ocrLine 'img_ocr=([0-9.]+)ms') ms img · $(Extract-Num $ocrLine 'scanned_pdf_ocr=([0-9.]+)ms') ms pdf"; target = "Under 500 ms/page"; status = "Measured" },
  @{ area = "Local MCP 7-tool & scope enforcement"; measured = "$(Extract-Num $mcpLine 'p50=([0-9.]+)ms') ms p50 · $(Extract-Num $mcpLine 'p95=([0-9.]+)ms') ms p95"; target = "Under 3 ms"; status = "Measured" },
  @{ area = "Phase 4 Transforms, Aliases & Guardrails"; measured = "$(Extract-Num $phase4Line 'alias_context_ms=([0-9.]+)') ms alias · $(Extract-Num $phase4Line 'webp_convert_ms=([0-9.]+)') ms WebP · $(Extract-Num $phase4Line 'bg_strip_ms=([0-9.]+|skipped_no_model)') ms bg strip · $(Extract-Num $phase4Line 'doc_to_pdf_ms=([0-9.]+)') ms PDF · $(Extract-Num $phase4Line 'text_to_docx_ms=([0-9.]+)') ms Word · $(Extract-Num $phase4Line 'csv_5k_slice_ms=([0-9.]+)') ms CSV"; target = "Under 5 ms alias · < 500 ms prep"; status = "Measured" },
  @{ area = "Real-time audio frame VAD CPU"; measured = "$(Extract-Num $vadLine 'p50=([0-9.]+)ms') ms per 10ms frame"; target = "Under 1 ms"; status = "Measured" },
  @{ area = "Live semantic model (when cached)"; measured = $(if ($bgeLine -match 'SKIPPED') { "Not cached on rig (skipped)" } else { "$(Extract-Num $bgeLine 'hybrid_p50=([0-9.]+)ms') ms · R@1 $(Extract-Num $bgeLine 'R@1=([0-9.]+)%')%" }); target = "Under 30 ms · 80%+ R@3"; status = $(if ($bgeLine -match 'SKIPPED') { "Skipped" } else { "Measured" }) }
)

$jsonObj = [ordered]@{
  schemaVersion = "1.0"
  filoVersion   = "v0.5.0"
  platform      = "windows"
  os            = $osDesc
  cpu           = $cpu
  ramGb         = $ramGb
  timestampUtc  = $utc
  metrics       = $metrics
  rawLines      = $benchLines
}
$jsonObj | ConvertTo-Json -Depth 5 | Set-Content -Path "filo-rig-benchmark.json" -Encoding UTF8

$csvRows = $metrics | ForEach-Object {
  [PSCustomObject]@{
    Platform      = "windows"
    OS            = $osDesc
    CPU           = $cpu
    RAM_GB        = $ramGb
    Timestamp_UTC = $utc
    Area          = $_.area
    Measured      = $_.measured
    Target        = $_.target
    Status        = $_.status
  }
}
$csvRows | Export-Csv -Path "filo-rig-benchmark.csv" -NoTypeInformation -Encoding UTF8

@"
# Fi/o Community Rig Benchmark Report

- **Platform:** windows
- **OS:** $osDesc
- **CPU:** $cpu
- **Memory:** $ramGb GB RAM
- **Timestamp (UTC):** $utc
- **Command:** ``cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1``

``````text
$($benchLines -join "`n")
``````
"@ | Set-Content -Path "filo-rig-benchmark.md" -Encoding UTF8

Write-Host ""
Write-Host "Saved reports cleanly:" -ForegroundColor Green
Write-Host "  - filo-rig-benchmark.json (upload directly on Fi/o Performance page)"
Write-Host "  - filo-rig-benchmark.csv  (spreadsheet-ready + uploadable on Fi/o Performance page)"
Write-Host "  - filo-rig-benchmark.md   (readable report + uploadable on Fi/o Performance page)"
Write-Host "Optional GitHub submission: https://github.com/Practical-APM/filo/issues/new"
