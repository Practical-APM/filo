$ErrorActionPreference = "Stop"

# Fi/o Public Reproducible Performance Benchmark Runner (Windows PowerShell)
$cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name).Trim()
$ramGb = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)

Write-Host "=== Fi/o Open Benchmark Runner (Windows) ===" -ForegroundColor Cyan
Write-Host "Hardware: Windows ($env:PROCESSOR_ARCHITECTURE) · $cpu · $ramGb GB RAM"
Write-Host "Running: cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1"

$raw = & cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1 2>&1
$raw | ForEach-Object { Write-Host $_ }

$benchLines = $raw | Where-Object { $_ -match '\[BENCH:' }
$utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")

@"
# Fi/o Community Rig Benchmark Report

- **OS:** Windows ($env:PROCESSOR_ARCHITECTURE)
- **CPU:** $cpu
- **Memory:** $ramGb GB RAM
- **Timestamp (UTC):** $utc
- **Command:** ``cargo test -p filo-core --release --test perf_suite -- --nocapture --test-threads=1``

``````text
$($benchLines -join "`n")
``````
"@ | Set-Content -Path "filo-rig-benchmark.md" -Encoding UTF8

Write-Host ""
Write-Host "Saved report to filo-rig-benchmark.md" -ForegroundColor Green
Write-Host "Submit via GitHub Issues: https://github.com/Practical-APM/filo/issues/new"
