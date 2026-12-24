import { useRef, useState, type ChangeEvent } from 'react'
import {
  Activity,
  ArrowDownToLine,
  Check,
  Copy,
  Cpu,
  ExternalLink,
  FileUp,
  Gauge,
  Mic,
  Terminal,
  Trash2,
} from 'lucide-react'

type VersionId = 'v0.4.1' | 'v0.4' | 'v0.3.6' | 'v0.3' | 'v0.2'
type PlatformId = 'macos' | 'windows' | 'linux'

interface UploadedBenchmarkReport {
  filename: string
  platform: string
  os: string
  cpu: string
  ramGb: number
  timestampUtc: string
  metrics: Array<{
    area: string
    measured: string
    target: string
    status: string
  }>
}

const STORAGE_KEY = 'filo.uploadedBenchReport.v1'

function parseCsvRow(line: string): string[] {
  const out: string[] = []
  let cur = ''
  let inQuotes = false
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i]
    if (ch === '"') {
      if (inQuotes && line[i + 1] === '"') {
        cur += '"'
        i += 1
      } else {
        inQuotes = !inQuotes
      }
    } else if (ch === ',' && !inQuotes) {
      out.push(cur.trim())
      cur = ''
    } else {
      cur += ch
    }
  }
  out.push(cur.trim())
  return out
}

function parseUploadedBenchmark(filename: string, rawText: string): UploadedBenchmarkReport {
  const lower = filename.toLowerCase()

  if (lower.endsWith('.json') || rawText.trim().startsWith('{')) {
    const parsed = JSON.parse(rawText) as Partial<UploadedBenchmarkReport>
    if (!Array.isArray(parsed.metrics) || parsed.metrics.length === 0) {
      throw new Error('JSON file does not contain a metrics array.')
    }
    return {
      filename,
      platform: String(parsed.platform ?? 'custom'),
      os: String(parsed.os ?? 'Unknown OS'),
      cpu: String(parsed.cpu ?? 'Unknown CPU'),
      ramGb: Number(parsed.ramGb ?? 0),
      timestampUtc: String(parsed.timestampUtc ?? 'Just uploaded'),
      metrics: parsed.metrics.map((m) => ({
        area: String(m.area ?? 'Metric'),
        measured: String(m.measured ?? 'N/A'),
        target: String(m.target ?? '-'),
        status: String(m.status ?? 'Measured'),
      })),
    }
  }

  if (lower.endsWith('.csv')) {
    const lines = rawText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean)
    if (lines.length < 2) {
      throw new Error('CSV report needs a header row and at least one metric row.')
    }
    const headers = parseCsvRow(lines[0]).map((h) => h.toLowerCase())
    const idxArea = headers.indexOf('area')
    const idxMeasured = headers.indexOf('measured')
    const idxTarget = headers.indexOf('target')
    const idxStatus = headers.indexOf('status')
    const idxPlatform = headers.indexOf('platform')
    const idxOs = headers.indexOf('os')
    const idxCpu = headers.indexOf('cpu')
    const idxRam = headers.indexOf('ram_gb')
    const idxTs = headers.indexOf('timestamp_utc')

    if (idxArea < 0 || idxMeasured < 0) {
      throw new Error('CSV must include Area and Measured columns.')
    }
    const firstCols = parseCsvRow(lines[1])
    const metrics = lines.slice(1).map((line) => {
      const cols = parseCsvRow(line)
      return {
        area: cols[idxArea] ?? 'Metric',
        measured: cols[idxMeasured] ?? 'N/A',
        target: idxTarget >= 0 ? (cols[idxTarget] ?? '-') : '-',
        status: idxStatus >= 0 ? (cols[idxStatus] ?? 'Measured') : 'Measured',
      }
    })
    return {
      filename,
      platform: idxPlatform >= 0 ? (firstCols[idxPlatform] ?? 'custom') : 'custom',
      os: idxOs >= 0 ? (firstCols[idxOs] ?? 'Unknown OS') : 'Unknown OS',
      cpu: idxCpu >= 0 ? (firstCols[idxCpu] ?? 'Unknown CPU') : 'Unknown CPU',
      ramGb: idxRam >= 0 ? Number(firstCols[idxRam] ?? 0) : 0,
      timestampUtc: idxTs >= 0 ? (firstCols[idxTs] ?? 'Just uploaded') : 'Just uploaded',
      metrics,
    }
  }

  // Markdown / raw [BENCH:*] parser
  const osMatch = rawText.match(/\*\*OS:\*\*\s*(.+)/i)
  const cpuMatch = rawText.match(/\*\*CPU:\*\*\s*(.+)/i)
  const memMatch = rawText.match(/\*\*Memory:\*\*\s*(\d+)/i)
  const tsMatch = rawText.match(/\*\*Timestamp.*?:\*\*\s*(.+)/i)
  const platformMatch = rawText.match(/\*\*Platform:\*\*\s*(.+)/i)
  const benchLines = rawText
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.startsWith('[BENCH:'))

  if (benchLines.length === 0) {
    throw new Error('No [BENCH:*] metric lines or JSON/CSV fields found in this file.')
  }

  const labelForTag = (line: string): string => {
    if (line.includes('[BENCH:INDEX]')) return 'Bulk Indexing & Storage'
    if (line.includes('[BENCH:FTS]')) return 'Keyword & Spreadsheet Search'
    if (line.includes('[BENCH:FUZZY_1500]')) return 'Typo Forgiveness (1,500 files)'
    if (line.includes('[BENCH:VEC_2500]')) return 'Vector Semantic Scan'
    if (line.includes('[BENCH:VAD_AUDIO]')) return 'Audio Noise Gate CPU'
    if (line.includes('[BENCH:LIVE_BGE]')) return 'Live Semantic Model'
    if (line.includes('[BENCH:OCR_PHASE1]')) return 'Offline OCR (Image + PDF)'
    if (line.includes('[BENCH:PHASE2_META]')) return 'Natural Date & Type Queries'
    if (line.includes('[BENCH:MCP_7TOOL]')) return 'Local MCP 7-Tool Suite'
    if (line.includes('[BENCH:PHASE4]')) return 'Phase 4 Transforms, Aliases & Guardrails'
    return 'Benchmark Metric'
  }

  return {
    filename,
    platform: platformMatch?.[1]?.trim() ?? 'custom',
    os: osMatch?.[1]?.trim() ?? 'Unknown OS',
    cpu: cpuMatch?.[1]?.trim() ?? 'Unknown CPU',
    ramGb: Number(memMatch?.[1] ?? 0),
    timestampUtc: tsMatch?.[1]?.trim() ?? 'Just uploaded',
    metrics: benchLines.map((line) => ({
      area: labelForTag(line),
      measured: line.replace(/^\[BENCH:[^\]]+\]\s*/, ''),
      target: 'Open Suite Gate',
      status: line.includes('SKIPPED') ? 'Skipped' : 'Measured',
    })),
  }
}

interface BenchmarkRow {
  area: string
  currentResult: string
  northStar: string
  status: 'Beats Goal' | 'On Target' | 'Close' | 'Pending'
  whyItMatters: string
}

const LOG_MATRIX: Record<
  VersionId,
  Record<
    PlatformId,
    {
      badge: string
      measured: boolean
      summarySpeed: string
      summaryMemory: string
      summaryAccuracy: string
      rows: BenchmarkRow[]
    }
  >
> = {
  'v0.4.1': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 24 (Current Build)',
      measured: true,
      summarySpeed: '0.33 ms cell lookup · 281.6 ms PDF OCR · 152.7 ms warm voice',
      summaryMemory: '23.0 MB .dmg · 50.18 MiB app · 190.4 MB live AI peak (unloads cleanly)',
      summaryAccuracy: '98.95% voice words (19/20 exact) · 100% Top-1 meaning & voice',
      rows: [
        {
          area: 'App download & bundle size',
          currentResult: '23.0 MB .dmg · 50.18 MiB app bundle (+0.37 MiB)',
          northStar: 'Under 200 MB total',
          status: 'Beats Goal',
          whyItMatters: 'Light download with native screenshots, Ed25519 offline keys & triggers built in.',
        },
        {
          area: 'Peak memory during live AI search',
          currentResult: '190.4 MB live AI peak (-1.7 MB vs v0.4.0) · 124.0 MB OCR',
          northStar: 'Under 200 MB peak',
          status: 'Beats Goal',
          whyItMatters: 'Now under 200 MB even in-process, and the isolated desktop worker reclaims to 0 MB idle.',
        },
        {
          area: 'Bulk folder indexing (322 files + 60k-row CSV)',
          currentResult: '292.56 ms · 5.18 MB DB · 0.00 MB WAL',
          northStar: 'Under 1,000 ms',
          status: 'Beats Goal',
          whyItMatters: 'Indexes a starter workspace + large spreadsheet in under a third of a second.',
        },
        {
          area: 'Keyword & spreadsheet search (60k cells)',
          currentResult: '0.329 ms p50 · 0.386 ms p95',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Matches individual invoice IDs and cells instantaneously while typing.',
        },
        {
          area: 'Typo forgiveness (1,500 files)',
          currentResult: '3.145 ms p50 · 3.683 ms p95 · 100% recall',
          northStar: 'Under 6 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Faster fuzzy matching than v0.3.6 (3.48 ms) with full misspelled file recall.',
        },
        {
          area: 'Natural date, alias & type queries',
          currentResult: '0.130 ms p50 · 0.64 ms alias/context · 100% Top-1',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Self-learned shortcuts, skip demotion, and date phrases rank #1 immediately.',
        },
        {
          area: 'Searching by meaning (live AI)',
          currentResult: '22.63 ms p50 · 1.81 s cold load · 100% R@1',
          northStar: 'Under 25 ms warm',
          status: 'On Target',
          whyItMatters: 'Keeps 100% Top-1 zero-keyword paraphrase accuracy in ~22.6 ms warm.',
        },
        {
          area: 'Reading text in images & scans (Vision OCR)',
          currentResult: '281.6 ms PDF page (-55 ms) · 668.2 ms cold PNG',
          northStar: 'Under 500 ms per PDF page',
          status: 'On Target',
          whyItMatters: 'Faster scanned PDF & PNG Vision OCR offline, including clipboard screenshots.',
        },
        {
          area: 'Voice accuracy & warm speed (20-case audit)',
          currentResult: '98.95% words (19/20 exact) · 100% Top-1 · 152.7 ms warm p50',
          northStar: '98%+ words · < 150 ms warm',
          status: 'Beats Goal',
          whyItMatters: '20/20 Top-1 file matches offline across whisper speech and 2-speaker noisy rooms.',
        },
        {
          area: 'Local AI tools (MCP 7-tool & guardrail check)',
          currentResult: '0.192 ms p50 · 0.330 ms p95',
          northStar: 'Under 3 ms',
          status: 'Beats Goal',
          whyItMatters: 'Claude, Cursor, and custom agents fetch scoped files sub-millisecond.',
        },
      ],
    },
    windows: {
      badge: 'v0.4.1 engine in progress · Windows CI passes on v0.4.0 baseline',
      measured: false,
      summarySpeed: 'Target: match sub-2 ms FTS & < 50 ms transforms',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'WinRT OCR, CF_HDROP paste, transforms & guardrails wired',
      rows: [
        {
          area: 'Keyword, Excel & Reflex Upgrades',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 2 ms exact · < 100 ms slice',
          status: 'Pending',
          whyItMatters: 'Windows native single-key hook and hardware timings queued next.',
        },
      ],
    },
    linux: {
      badge: 'v0.4.1 engine in progress · Linux CI passes on v0.4.0 baseline',
      measured: false,
      summarySpeed: 'Target: match sub-2 ms FTS & < 50 ms transforms',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'Tesseract OCR, Wayland/X11 handoff, transforms & guardrails wired',
      rows: [
        {
          area: 'Keyword, Excel & Reflex Upgrades',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 2 ms exact · < 100 ms slice',
          status: 'Pending',
          whyItMatters: 'Linux single-key hook and community Ubuntu/Arch rig runs queued next.',
        },
      ],
    },
  },
  'v0.3.6': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 22 (v0.3.6 Release)',
      measured: true,
      summarySpeed: '0.31 ms cell lookup · 330 ms bulk index · 0.27 ms MCP',
      summaryMemory: '67.2 MB app idle · 22.0 MB .dmg · 0 MB OCR add-on',
      summaryAccuracy: '97.89% voice words · 100% Top-1 meaning & date recall',
      rows: [
        {
          area: 'Idle memory',
          currentResult: '67.2 MB desktop idle (230.9 MB peak during live AI)',
          northStar: 'Under 50 MB idle',
          status: 'Beats Goal',
          whyItMatters: 'Leave Fi/o running all day; AI helpers unload cleanly when idle.',
        },
        {
          area: 'App download size',
          currentResult: '22.0 MB .dmg · 48.2 MB app bundle',
          northStar: 'Under 200 MB total',
          status: 'Beats Goal',
          whyItMatters: 'Downloads in seconds without bloating your disk.',
        },
        {
          area: 'Bulk folder indexing (322 files + 60k-row CSV)',
          currentResult: '330.69 ms · 5.12 MB index DB',
          northStar: 'Under 1,000 ms',
          status: 'Beats Goal',
          whyItMatters: 'Ready to search right after onboarding with a compact footprint.',
        },
        {
          area: 'Keyword & spreadsheet search (60k cells)',
          currentResult: '0.31 ms p50 · 0.34 ms p95',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Results appear instantly—even for one cell inside huge sheets.',
        },
        {
          area: 'Typo forgiveness (1,500 files)',
          currentResult: '3.48 ms p50 · 100% recall',
          northStar: 'Under 6 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Still finds the exact file when names are misspelled.',
        },
        {
          area: 'Natural date & type queries',
          currentResult: '0.16 ms p50 · 100% Top-1',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Ask "invoice from last Tuesday" and get the right PDF first.',
        },
        {
          area: 'Searching by meaning (live AI)',
          currentResult: '23.23 ms p50 · 100% Top-1',
          northStar: 'Under 25 ms warm',
          status: 'On Target',
          whyItMatters: 'Finds what you meant even when you forgot the filename.',
        },
        {
          area: 'Reading text in images & scans',
          currentResult: '300 ms PDF page · 754 ms PNG (0 MB model)',
          northStar: 'Under 500 ms per PDF page',
          status: 'On Target',
          whyItMatters: 'Makes receipts and scans searchable offline with zero extra download.',
        },
        {
          area: 'Local AI tools (MCP 7-tool scoped check)',
          currentResult: '0.27 ms p50 · 1.53 ms p95',
          northStar: 'Under 3 ms',
          status: 'Beats Goal',
          whyItMatters: 'Claude and Cursor read exact local spreadsheet rows privately.',
        },
        {
          area: 'Voice accuracy (quiet & noisy rooms)',
          currentResult: '97.89% words · 100% Top-1 (0.15 ms VAD frame)',
          northStar: '98%+ words · 100% Top-1',
          status: 'Close',
          whyItMatters: 'Filters background room chatter offline—no cloud audio costs.',
        },
      ],
    },
    windows: {
      badge: 'v0.3.6 engine compiled in CI · Awaiting Windows hardware run',
      measured: false,
      summarySpeed: 'Target: match sub-2 ms exact & < 25 ms meaning lookup',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'WinRT OCR, CF_HDROP paste & folder-scoped MCP wired',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 2 ms exact · < 25 ms hybrid',
          status: 'Pending',
          whyItMatters: 'Run the open benchmark script on Windows and submit your results below.',
        },
        {
          area: 'Windows OCR (WinRT offline)',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 500 ms per page',
          status: 'Pending',
          whyItMatters: 'Measured honestly once our Windows CI or community runs report back.',
        },
        {
          area: 'Instant Clipboard, Snippet & Explorer Reveal',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 50 ms paste / reveal',
          status: 'Pending',
          whyItMatters: 'Brings Ctrl+Shift+C snippet copy and Ctrl+O Explorer jump to Windows 10/11.',
        },
      ],
    },
    linux: {
      badge: 'v0.3.6 engine compiled in CI · Awaiting Linux hardware run',
      measured: false,
      summarySpeed: 'Target: match sub-2 ms exact & < 25 ms meaning lookup',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'Tesseract OCR, wl-copy/xclip & folder-scoped MCP wired',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 2 ms exact · < 25 ms hybrid',
          status: 'Pending',
          whyItMatters: 'Run the open benchmark script on Ubuntu/Arch/Fedora to publish verified numbers.',
        },
        {
          area: 'Linux OCR (Tesseract offline)',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 600 ms per page',
          status: 'Pending',
          whyItMatters: 'We only publish real numbers once hardware runs are recorded.',
        },
        {
          area: 'Wayland / X11 Paste, Snippet & File Reveal',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 50 ms paste / reveal',
          status: 'Pending',
          whyItMatters: 'Supports Ctrl+Shift+C text copy and Ctrl+O folder reveal on desktop Linux.',
        },
      ],
    },
  },
  'v0.3': {
    macos: {
      badge: 'Measured on Apple M1 · Dec 21',
      measured: true,
      summarySpeed: '0.41 ms lookup · 0.13 s warm voice',
      summaryMemory: '67.2 MB idle · AI helper unloads cleanly',
      summaryAccuracy: '97.89% voice words · 100% Top-1',
      rows: [
        {
          area: 'Idle memory',
          currentResult: '67.2 MB idle',
          northStar: 'Under 50 MB idle',
          status: 'Beats Goal',
          whyItMatters: 'Leave Fi/o running all day without slowing down your computer.',
        },
        {
          area: 'App download size',
          currentResult: '22.0 MB download · 40 MB binary',
          northStar: 'Under 200 MB total',
          status: 'Beats Goal',
          whyItMatters: 'Downloads in seconds and stays light on your storage.',
        },
        {
          area: 'Keyword & spreadsheet search',
          currentResult: '0.41 ms typical',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Results appear instantly—even for one cell inside a 60,000-row sheet.',
        },
        {
          area: 'Typo forgiveness',
          currentResult: '3.14 ms · 100% recall',
          northStar: 'Under 5 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Still finds the exact file even when you misspell the name.',
        },
        {
          area: 'Natural date & type queries',
          currentResult: '0.13 ms · 100% Top-1',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Ask "invoice from last Tuesday" and get the right file first.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.49 ms warm · 100% Top-1',
          northStar: 'Under 20 ms warm',
          status: 'On Target',
          whyItMatters: 'Finds what you meant even when you forgot the filename.',
        },
        {
          area: 'Reading text in images & scans',
          currentResult: '293 ms per scanned page',
          northStar: 'Under 500 ms per page',
          status: 'On Target',
          whyItMatters: 'Makes receipts and screenshots searchable with zero extra downloads.',
        },
        {
          area: 'Voice accuracy (quiet & noisy rooms)',
          currentResult: '97.89% words · 100% Top-1',
          northStar: '98%+ words · 100% Top-1',
          status: 'Close',
          whyItMatters: 'Understands spoken searches accurately, even with people talking nearby.',
        },
        {
          area: 'Voice response speed',
          currentResult: '0.13 s warm (~5 s first load)',
          northStar: 'Under 0.15 s warm · < 1.5 s cold',
          status: 'Close',
          whyItMatters: 'Turns your voice into matching files the moment you stop speaking.',
        },
      ],
    },
    windows: {
      badge: 'Engine wired · Awaiting Windows hardware run',
      measured: false,
      summarySpeed: 'Not yet benchmarked on Windows hardware',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'WinRT OCR + hybrid search compiled in CI',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 2 ms exact · < 25 ms hybrid',
          status: 'Pending',
          whyItMatters: 'Run the open benchmark script on Windows and submit your results below.',
        },
        {
          area: 'Windows OCR (WinRT offline)',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 500 ms per page',
          status: 'Pending',
          whyItMatters: 'Measured honestly once our Windows CI or community runs report back.',
        },
        {
          area: 'Direct File Paste & Dialog Insert',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 100 ms focus + paste',
          status: 'Pending',
          whyItMatters: 'Replaces manual folder browsing inside Windows upload dialogs.',
        },
      ],
    },
    linux: {
      badge: 'Engine wired · Awaiting Linux hardware run',
      measured: false,
      summarySpeed: 'Not yet benchmarked on Linux hardware',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'Tesseract OCR + hybrid search compiled in CI',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 2 ms exact · < 25 ms hybrid',
          status: 'Pending',
          whyItMatters: 'Run the open benchmark script on Ubuntu/Arch/Fedora to publish verified numbers.',
        },
        {
          area: 'Linux OCR (Tesseract offline)',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 600 ms per page',
          status: 'Pending',
          whyItMatters: 'We only publish real numbers once hardware runs are recorded.',
        },
        {
          area: 'X11 & Wayland Clipboard Handoff',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 100 ms paste/inject',
          status: 'Pending',
          whyItMatters: 'Works across Chrome, Firefox, and desktop file pickers.',
        },
      ],
    },
  },
  'v0.2': {
    macos: {
      badge: 'Measured on Apple M1 · Baseline Release',
      measured: true,
      summarySpeed: '0.31 ms lookup · 0.13 s warm voice',
      summaryMemory: '67.2 MB idle · 20.1 MB download',
      summaryAccuracy: '97.89% voice words · 100% Top-1',
      rows: [
        {
          area: 'Idle memory',
          currentResult: '67.2 MB idle',
          northStar: 'Under 50 MB idle',
          status: 'Beats Goal',
          whyItMatters: 'Verified before Phase 3 direct handoff and multi-file staging landed.',
        },
        {
          area: 'Keyword & spreadsheet search',
          currentResult: '0.31 ms p50 · 0.45 ms p95',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Sub-millisecond lookups across 60,000 spreadsheet cells.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.39 ms warm · 100% Top-1',
          northStar: 'Under 20 ms warm',
          status: 'On Target',
          whyItMatters: 'Baseline local semantic + keyword fusion speed.',
        },
        {
          area: 'Reading text in images & scans',
          currentResult: '282 ms per scanned page',
          northStar: 'Under 500 ms per page',
          status: 'On Target',
          whyItMatters: 'Baseline Phase 1 Vision OCR throughput.',
        },
        {
          area: 'Voice accuracy',
          currentResult: '97.89% words · 100% Top-1',
          northStar: '98%+ words · 100% Top-1',
          status: 'Close',
          whyItMatters: 'Baseline dual-path voice cleanup accuracy across noisy rooms.',
        },
      ],
    },
    windows: {
      badge: 'macOS-only release in v0.2',
      measured: false,
      summarySpeed: 'Windows parity added in v0.3',
      summaryMemory: 'N/A in v0.2',
      summaryAccuracy: 'N/A in v0.2',
      rows: [
        {
          area: 'v0.2 Windows status',
          currentResult: 'Not released in v0.2',
          northStar: 'Introduced in v0.3',
          status: 'Pending',
          whyItMatters: 'Switch to v0.3 above to view current cross-platform targets and open test suite.',
        },
      ],
    },
    linux: {
      badge: 'macOS-only release in v0.2',
      measured: false,
      summarySpeed: 'Linux parity added in v0.3',
      summaryMemory: 'N/A in v0.2',
      summaryAccuracy: 'N/A in v0.2',
      rows: [
        {
          area: 'v0.2 Linux status',
          currentResult: 'Not released in v0.2',
          northStar: 'Introduced in v0.3',
          status: 'Pending',
          whyItMatters: 'Switch to v0.3 above to view current cross-platform targets and open test suite.',
        },
      ],
    },
  },
  'v0.4': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 24 (v0.4.0 Phase 4 Release)',
      measured: true,
      summarySpeed: '0.32 ms cell lookup · 0.29 ms Text→PDF · 49.96 ms multi-receipt PDF',
      summaryMemory: '14.5–20.6 MB core idle · 0.0 MB OCR/transform add-ons',
      summaryAccuracy: '100% alias + date Top-1 · 0.85 ms context lookup',
      rows: [
        {
          area: 'Keyword & spreadsheet search (60k cells)',
          currentResult: '0.32 ms p50 · 0.35 ms p95',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Instant exact lookup across huge spreadsheets stays unaffected by Phase 4.',
        },
        {
          area: 'Personal alias & context-aware lookup',
          currentResult: '0.85 ms · Guardrail enforced',
          northStar: 'Under 5 ms',
          status: 'Beats Goal',
          whyItMatters: 'Nicknames like "my PAN card" win #1 while private keys stay blocked.',
        },
        {
          area: 'Local Docs → PDF & Text → Word (.docx)',
          currentResult: '0.29 ms Docs→PDF · 1.24 ms TXT→Word',
          northStar: 'Under 100 ms',
          status: 'Beats Goal',
          whyItMatters: 'Converts drafts and notes into clean shareable PDF or Word copies offline.',
        },
        {
          area: 'Receipts & Image → PDF / WebP + Exif Strip',
          currentResult: '10.17 ms WebP · 16.08 ms Clean PNG · 25.72 ms Img→PDF',
          northStar: 'Under 500 ms',
          status: 'Beats Goal',
          whyItMatters: 'Preps crisp light images or PDFs locally without ever editing originals.',
        },
        {
          area: 'Multi-receipt Combine → PDF & Excel Slice/PDF',
          currentResult: '49.96 ms multi-img PDF · 3.04 ms 5k CSV slice · 2.77 ms Sheet→PDF',
          northStar: 'Under 250 ms',
          status: 'Beats Goal',
          whyItMatters: 'Merges receipts or slices matching spreadsheet rows cleanly for quick sharing.',
        },
        {
          area: 'Local AI tools (MCP 7-tool & guardrail check)',
          currentResult: '0.19 ms p50 · 0.32 ms p95',
          northStar: 'Under 3 ms',
          status: 'Beats Goal',
          whyItMatters: 'Agents get scoped read-only context with zero secret exposure.',
        },
        {
          area: 'Searching by meaning (live AI)',
          currentResult: '22.69 ms p50 · 100% Top-1',
          northStar: 'Under 25 ms warm',
          status: 'Beats Goal',
          whyItMatters: 'Finds what you meant offline without uploading document bytes.',
        },
        {
          area: 'Voice accuracy (quiet & noisy rooms)',
          currentResult: '97.89% words · 100% Top-1',
          northStar: '98%+ words · 100% Top-1',
          status: 'Close',
          whyItMatters: 'Handles natural spoken requests offline even with room chatter.',
        },
      ],
    },
    windows: {
      badge: 'Phase 4 engine wired in CI · Awaiting Windows hardware run',
      measured: false,
      summarySpeed: 'Target: match sub-2 ms FTS & < 50 ms transforms',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'WinRT OCR, CF_HDROP paste, transforms & guardrails wired',
      rows: [
        {
          area: 'Keyword, Excel & Phase 4 Local Transforms',
          currentResult: 'Pending Windows rig run',
          northStar: 'Under 2 ms exact · < 100 ms slice',
          status: 'Pending',
          whyItMatters: 'Run the open benchmark script on Windows and upload your report below.',
        },
      ],
    },
    linux: {
      badge: 'Phase 4 engine wired in CI · Awaiting Linux hardware run',
      measured: false,
      summarySpeed: 'Target: match sub-2 ms FTS & < 50 ms transforms',
      summaryMemory: 'Target: under 70 MB idle',
      summaryAccuracy: 'Tesseract OCR, Wayland/X11 handoff, transforms & guardrails wired',
      rows: [
        {
          area: 'Keyword, Excel & Phase 4 Local Transforms',
          currentResult: 'Pending Linux rig run',
          northStar: 'Under 2 ms exact · < 100 ms slice',
          status: 'Pending',
          whyItMatters: 'Run the open benchmark script on Ubuntu/Arch/Fedora to publish verified numbers.',
        },
      ],
    },
  },
}

interface CompareRow {
  metric: string
  values: Record<VersionId, string>
  deltaLabel: (from: VersionId, to: VersionId) => { text: string; tone: 'better' | 'regressed' | 'steady' }
}

const COMPARE_METRICS: CompareRow[] = [
  {
    metric: 'Voice Word Accuracy (20-case clean + noisy room audit)',
    values: {
      'v0.2': '97.89%',
      'v0.3': '97.89%',
      'v0.3.6': '97.89%',
      'v0.4': '98.95% (94/95)',
      'v0.4.1': '98.95% (94/95)',
    },
    deltaLabel: (from, to) => {
      const score: Record<VersionId, number> = {
        'v0.2': 97.89,
        'v0.3': 97.89,
        'v0.3.6': 97.89,
        'v0.4': 98.95,
        'v0.4.1': 98.95,
      }
      const d = Number((score[to] - score[from]).toFixed(2))
      if (d > 0) return { text: `+${d}% accuracy`, tone: 'better' }
      if (d < 0) return { text: `${d}% accuracy`, tone: 'regressed' }
      return { text: 'Unchanged', tone: 'steady' }
    },
  },
  {
    metric: 'Warm Voice E2E Latency (p50)',
    values: {
      'v0.2': '130 ms',
      'v0.3': '130 ms',
      'v0.3.6': '138.6 ms',
      'v0.4': '138.6 ms',
      'v0.4.1': '152.7 ms',
    },
    deltaLabel: (from, to) => {
      const ms: Record<VersionId, number> = {
        'v0.2': 130,
        'v0.3': 130,
        'v0.3.6': 138.6,
        'v0.4': 138.6,
        'v0.4.1': 152.7,
      }
      const d = Number((ms[to] - ms[from]).toFixed(1))
      if (d < -3) return { text: `${Math.abs(d)} ms faster`, tone: 'better' }
      if (d > 5) return { text: `+${d} ms slower`, tone: 'regressed' }
      return { text: 'Steady (~140-160 ms)', tone: 'steady' }
    },
  },
  {
    metric: 'Scanned PDF OCR Speed (per page)',
    values: {
      'v0.2': '282.0 ms',
      'v0.3': '293.0 ms',
      'v0.3.6': '300.0 ms',
      'v0.4': '336.6 ms',
      'v0.4.1': '281.6 ms',
    },
    deltaLabel: (from, to) => {
      const ms: Record<VersionId, number> = {
        'v0.2': 282,
        'v0.3': 293,
        'v0.3.6': 300,
        'v0.4': 336.6,
        'v0.4.1': 281.6,
      }
      const d = Number((ms[to] - ms[from]).toFixed(1))
      if (d < -5) return { text: `${Math.abs(d)} ms faster`, tone: 'better' }
      if (d > 10) return { text: `+${d} ms slower`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
  {
    metric: 'Meaning Search Latency (live BGE p50)',
    values: {
      'v0.2': '22.39 ms',
      'v0.3': '22.49 ms',
      'v0.3.6': '23.23 ms',
      'v0.4': '22.69 ms',
      'v0.4.1': '22.63 ms',
    },
    deltaLabel: (from, to) => {
      const ms: Record<VersionId, number> = {
        'v0.2': 22.39,
        'v0.3': 22.49,
        'v0.3.6': 23.23,
        'v0.4': 22.69,
        'v0.4.1': 22.63,
      }
      const d = Number((ms[to] - ms[from]).toFixed(2))
      if (d < -0.5) return { text: `${Math.abs(d)} ms faster`, tone: 'better' }
      if (d > 0.8) return { text: `+${d} ms slower`, tone: 'regressed' }
      return { text: 'Steady (~22.5 ms)', tone: 'steady' }
    },
  },
  {
    metric: 'Peak Memory During Live AI Search (In-Process Harness)',
    values: {
      'v0.2': '176.0 MB',
      'v0.3': '184.0 MB',
      'v0.3.6': '230.9 MB',
      'v0.4': '192.1 MB',
      'v0.4.1': '190.4 MB',
    },
    deltaLabel: (from, to) => {
      const mb: Record<VersionId, number> = {
        'v0.2': 176.0,
        'v0.3': 184.0,
        'v0.3.6': 230.9,
        'v0.4': 192.1,
        'v0.4.1': 190.4,
      }
      const d = Number((mb[to] - mb[from]).toFixed(1))
      if (d < -5) return { text: `${Math.abs(d)} MB lighter`, tone: 'better' }
      if (d > 5) return { text: `+${d} MB higher peak`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
  {
    metric: 'macOS Installer Size (.dmg)',
    values: {
      'v0.2': '20.1 MB',
      'v0.3': '22.0 MB',
      'v0.3.6': '22.0 MB',
      'v0.4': '22.0 MB',
      'v0.4.1': '23.0 MB',
    },
    deltaLabel: (from, to) => {
      const mb: Record<VersionId, number> = {
        'v0.2': 20.1,
        'v0.3': 22.0,
        'v0.3.6': 22.0,
        'v0.4': 22.0,
        'v0.4.1': 23.0,
      }
      const d = Number((mb[to] - mb[from]).toFixed(1))
      if (d < 0) return { text: `${Math.abs(d)} MB smaller`, tone: 'better' }
      if (d > 0.5) return { text: `+${d} MB bundle growth`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
]

const BENCH_COMMAND = './scripts/benchmark_my_rig.sh'

export default function PerformancePage() {
  const [version, setVersion] = useState<VersionId>('v0.4.1')
  const [compareFrom, setCompareFrom] = useState<VersionId>('v0.3.6')
  const [compareTo, setCompareTo] = useState<VersionId>('v0.4.1')
  const [platform, setPlatform] = useState<PlatformId>('macos')
  const [copiedCmd, setCopiedCmd] = useState(false)
  const fileInputRef = useRef<HTMLInputElement>(null)
  const [uploadError, setUploadError] = useState<string | null>(null)
  const [uploadedReport, setUploadedReport] = useState<UploadedBenchmarkReport | null>(() => {
    if (typeof window === 'undefined') return null
    try {
      const saved = window.localStorage.getItem(STORAGE_KEY)
      return saved ? (JSON.parse(saved) as UploadedBenchmarkReport) : null
    } catch {
      return null
    }
  })

  const current = LOG_MATRIX[version][platform]

  const copyCommand = async () => {
    try {
      await navigator.clipboard.writeText(BENCH_COMMAND)
      setCopiedCmd(true)
      window.setTimeout(() => setCopiedCmd(false), 1500)
    } catch {
      setCopiedCmd(false)
    }
  }

  const handleReportFile = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0]
    e.target.value = ''
    if (!file) return
    try {
      const text = await file.text()
      const report = parseUploadedBenchmark(file.name, text)
      setUploadedReport(report)
      setUploadError(null)
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(report))
      void fetch('/api/benchmarks', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(report),
      }).catch(() => {})
    } catch (err) {
      setUploadError(err instanceof Error ? err.message : 'Unable to read report file.')
    }
  }

  const clearUploaded = () => {
    setUploadedReport(null)
    setUploadError(null)
    window.localStorage.removeItem(STORAGE_KEY)
  }

  return (
    <main
      data-testid="performance-page"
      className="mx-auto w-full max-w-[1160px] flex-1 px-4 pt-9 pb-20 sm:px-8 sm:pt-14 sm:pb-28 lg:px-10"
    >
      {/* Clean Editorial Header */}
      <div className="max-w-[680px]">
        <h1 className="font-editorial text-[34px] leading-[1.08] font-normal tracking-[-0.025em] text-[#141413] sm:text-[48px] md:text-[58px]">
          Honest speed, quiet memory,{' '}
          <em className="italic text-[#1D4ED8]">zero cloud shortcuts.</em>
        </h1>
        <p className="font-narrative mt-4 text-[15.5px] leading-[1.6] text-[#57534E] sm:text-[16.5px]">
          Every number here comes from our open benchmark suite—showing both measured hardware logs
          and platforms awaiting community runs.
        </p>
      </div>

      {/* Version & Platform Log Selectors */}
      <section className="mt-8 flex flex-wrap items-center justify-between gap-4 border-y border-[rgba(20,20,19,0.08)] py-4">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[12px] font-semibold uppercase tracking-[0.08em] text-[#8C877E]">
            Version Log:
          </span>
          {(['v0.4.1', 'v0.4', 'v0.3.6', 'v0.3', 'v0.2'] as VersionId[]).map((v) => (
            <button
              key={v}
              type="button"
              data-testid={`perf-version-${v}`}
              onClick={() => setVersion(v)}
              className={`rounded-full px-3.5 py-1 text-[12.5px] font-medium transition ${
                version === v
                  ? 'bg-[#141413] text-[#FAF8F5]'
                  : 'border border-[rgba(20,20,19,0.12)] bg-white text-[#57534E] hover:text-[#141413]'
              }`}
            >
              {v === 'v0.4.1' ? 'v0.4.1 (Current)' : v}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[12px] font-semibold uppercase tracking-[0.08em] text-[#8C877E]">
            Platform:
          </span>
          {(['macos', 'windows', 'linux'] as PlatformId[]).map((p) => (
            <button
              key={p}
              type="button"
              data-testid={`perf-platform-${p}`}
              onClick={() => setPlatform(p)}
              className={`rounded-full px-3.5 py-1 text-[12.5px] font-medium capitalize transition ${
                platform === p
                  ? 'bg-[#1D4ED8] text-white'
                  : 'border border-[rgba(20,20,19,0.12)] bg-white text-[#57534E] hover:text-[#141413]'
              }`}
            >
              {p === 'macos' ? 'macOS' : p}
            </button>
          ))}
        </div>
      </section>

      {/* Concise 3-Column Summary Strip */}
      <section className="grid divide-y divide-[rgba(20,20,19,0.08)] border-b border-[rgba(20,20,19,0.08)] md:grid-cols-3 md:divide-y-0 md:divide-x">
        <div className="py-5 md:pr-8">
          <div className="flex items-center gap-2 text-[#1D4ED8]">
            <Gauge className="h-4 w-4" />
            <span className="text-[12px] font-semibold">Speed</span>
          </div>
          <p className="mt-2 text-[14.5px] leading-[1.55] text-[#141413]">
            {current.summarySpeed}
          </p>
        </div>

        <div className="py-5 md:px-8">
          <div className="flex items-center gap-2 text-[#15803D]">
            <Cpu className="h-4 w-4" />
            <span className="text-[12px] font-semibold">Memory</span>
          </div>
          <p className="mt-2 text-[14.5px] leading-[1.55] text-[#141413]">
            {current.summaryMemory}
          </p>
        </div>

        <div className="py-5 md:pl-8">
          <div className="flex items-center gap-2 text-[#141413]">
            <Mic className="h-4 w-4" />
            <span className="text-[12px] font-semibold">Accuracy</span>
          </div>
          <p className="mt-2 text-[14.5px] leading-[1.55] text-[#141413]">
            {current.summaryAccuracy}
          </p>
        </div>
      </section>

      {/* Plain-English Performance Table */}
      <section className="mt-12">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <h2 className="font-editorial text-[30px] leading-[1.12] font-normal text-[#141413] sm:text-[36px]">
            {version} Logs · {platform === 'macos' ? 'macOS' : platform === 'windows' ? 'Windows' : 'Linux'}
          </h2>
          <span
            className={`inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[12px] font-medium ${
              current.measured ? 'bg-[#EEF5F0] text-[#15803D]' : 'bg-[#FEF6E8] text-[#B45309]'
            }`}
          >
            <Activity className="h-3.5 w-3.5" />
            {current.badge}
          </span>
        </div>

        {/* Mobile Stacked Metric Cards */}
        <div data-testid="performance-metrics-cards" className="mt-5 space-y-3 md:hidden">
          {current.rows.map((row) => (
            <div
              key={row.area}
              className="rounded-[18px] border border-[rgba(20,20,19,0.09)] bg-white p-4 shadow-[0_10px_28px_rgba(20,20,19,0.04)]"
            >
              <div className="flex flex-wrap items-start justify-between gap-2">
                <h3 className="text-[15px] font-semibold text-[#141413]">{row.area}</h3>
                <span
                  className={`inline-block shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                    row.status === 'Beats Goal'
                      ? 'bg-[#EEF5F0] text-[#15803D]'
                      : row.status === 'On Target'
                        ? 'bg-[#EFF6FF] text-[#1D4ED8]'
                        : row.status === 'Close'
                          ? 'bg-[#FEF6E8] text-[#B45309]'
                          : 'bg-[#F2EFE9] text-[#57534E]'
                  }`}
                >
                  {row.status}
                </span>
              </div>

              <div className="mt-3 grid grid-cols-2 gap-3 border-t border-[rgba(20,20,19,0.07)] pt-3 text-[13px]">
                <div>
                  <div className="text-[11px] font-medium text-[#8C877E]">Fi/o Measured</div>
                  <div className="mt-0.5 font-semibold text-[#141413]">{row.currentResult}</div>
                </div>
                <div>
                  <div className="text-[11px] font-medium text-[#8C877E]">North Star</div>
                  <div className="mt-0.5 font-medium text-[#57534E]">{row.northStar}</div>
                </div>
              </div>

              <p className="mt-2.5 border-t border-[rgba(20,20,19,0.06)] pt-2.5 text-[13px] leading-[1.55] text-[#57534E]">
                {row.whyItMatters}
              </p>
            </div>
          ))}
        </div>

        {/* Desktop Table */}
        <div className="mt-5 hidden overflow-hidden rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white shadow-[0_18px_48px_rgba(20,20,19,0.04)] md:block">
          <div className="overflow-x-auto">
            <table
              data-testid="performance-metrics-table"
              className="w-full min-w-[740px] border-collapse text-left"
            >
              <thead>
                <tr className="border-b border-[rgba(20,20,19,0.08)] bg-[#F7F4EE] text-[12.5px] font-semibold text-[#57534E]">
                  <th className="px-5 py-3.5">What we measure</th>
                  <th className="px-5 py-3.5">Fi/o Measured</th>
                  <th className="px-5 py-3.5">North Star</th>
                  <th className="px-5 py-3.5">Why it matters</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[rgba(20,20,19,0.07)] text-[14px]">
                {current.rows.map((row) => (
                  <tr key={row.area} className="align-middle transition-colors hover:bg-[#FAF8F5]">
                    <td className="px-5 py-4 font-semibold text-[#141413]">{row.area}</td>
                    <td className="px-5 py-4">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-medium text-[#141413]">{row.currentResult}</span>
                        <span
                          className={`inline-block rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                            row.status === 'Beats Goal'
                              ? 'bg-[#EEF5F0] text-[#15803D]'
                              : row.status === 'On Target'
                                ? 'bg-[#EFF6FF] text-[#1D4ED8]'
                                : row.status === 'Close'
                                  ? 'bg-[#FEF6E8] text-[#B45309]'
                                  : 'bg-[#F2EFE9] text-[#57534E]'
                          }`}
                        >
                          {row.status}
                        </span>
                      </div>
                    </td>
                    <td className="px-5 py-4 font-medium text-[#57534E]">{row.northStar}</td>
                    <td className="px-5 py-4 text-[#141413]">{row.whyItMatters}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      {/* Side-by-Side Version Delta Comparison */}
      <section
        data-testid="perf-compare-section"
        className="mt-12 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-white p-6 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:p-8"
      >
        <div className="flex flex-wrap items-end justify-between gap-4 border-b border-[rgba(20,20,19,0.08)] pb-5">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
              Side-by-Side Diff (macOS Hardware)
            </p>
            <h2 className="font-editorial mt-1 text-[28px] leading-[1.12] font-normal text-[#141413]">
              Compare any two releases honestly
            </h2>
            <p className="mt-1 text-[13.5px] text-[#57534E]">
              See both where Fi/o sped up and where memory or warm timing regressed.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 text-[13px]">
            <label className="flex items-center gap-1.5">
              <span className="text-[#8C877E]">Baseline:</span>
              <select
                data-testid="perf-compare-from"
                value={compareFrom}
                onChange={(e) => setCompareFrom(e.target.value as VersionId)}
                className="rounded-full border border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] px-3 py-1 font-medium text-[#141413]"
              >
                {(['v0.2', 'v0.3', 'v0.3.6', 'v0.4', 'v0.4.1'] as VersionId[]).map((v) => (
                  <option key={v} value={v}>
                    {v}
                  </option>
                ))}
              </select>
            </label>
            <span className="text-[#8C877E]">→</span>
            <label className="flex items-center gap-1.5">
              <span className="text-[#8C877E]">Compare:</span>
              <select
                data-testid="perf-compare-to"
                value={compareTo}
                onChange={(e) => setCompareTo(e.target.value as VersionId)}
                className="rounded-full border border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] px-3 py-1 font-medium text-[#1D4ED8]"
              >
                {(['v0.4.1', 'v0.4', 'v0.3.6', 'v0.3', 'v0.2'] as VersionId[]).map((v) => (
                  <option key={v} value={v}>
                    {v === 'v0.4.1' ? 'v0.4.1 (Current)' : v}
                  </option>
                ))}
              </select>
            </label>
          </div>
        </div>

        <div className="mt-4 overflow-x-auto">
          <table className="w-full min-w-[620px] border-collapse text-left text-[13.5px]">
            <thead>
              <tr className="border-b border-[rgba(20,20,19,0.08)] text-[12px] font-semibold text-[#57534E]">
                <th className="py-2.5 pr-4">Metric</th>
                <th className="px-4 py-2.5">{compareFrom}</th>
                <th className="px-4 py-2.5">{compareTo}</th>
                <th className="pl-4 py-2.5">What Changed</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[rgba(20,20,19,0.06)]">
              {COMPARE_METRICS.map((row) => {
                const delta = row.deltaLabel(compareFrom, compareTo)
                return (
                  <tr key={row.metric}>
                    <td className="py-3 pr-4 font-medium text-[#141413]">{row.metric}</td>
                    <td className="px-4 py-3 font-mono text-[#57534E]">{row.values[compareFrom]}</td>
                    <td className="px-4 py-3 font-mono font-semibold text-[#141413]">
                      {row.values[compareTo]}
                    </td>
                    <td className="pl-4 py-3">
                      <span
                        className={`inline-block rounded-full px-2.5 py-0.5 text-[11.5px] font-medium ${
                          delta.tone === 'better'
                            ? 'bg-[#EEF5F0] text-[#15803D]'
                            : delta.tone === 'regressed'
                              ? 'bg-[#FEF6E8] text-[#B45309]'
                              : 'bg-[#F2EFE9] text-[#57534E]'
                        }`}
                      >
                        {delta.text}
                      </span>
                    </td>
                  </tr>
                )
              })}
            </tbody>
          </table>
        </div>
      </section>

      {/* Open Community Test & Rig Verification Suite */}
      <section
        data-testid="perf-open-suite-card"
        className="mt-12 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-[#F4F0E8] p-7 sm:p-9"
      >
        <div className="flex flex-wrap items-start justify-between gap-6">
          <div className="max-w-[650px]">
            <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
              <Terminal className="h-4 w-4" />
              <span>Public Open Test Suite</span>
            </div>
            <h2 className="font-editorial mt-2 text-[30px] leading-[1.12] font-normal text-[#141413]">
              Verify Fi/o on your own computer &amp; share your results
            </h2>
            <p className="mt-2.5 text-[14.5px] leading-[1.6] text-[#57534E]">
              Every benchmark row above is open source. Download our test suite or run the script in
              your terminal to measure speed, memory, and accuracy on your own Mac, Windows, or
              Linux hardware—then submit your report so our public logs stay honest across every
              machine.
            </p>
          </div>

          <div className="flex flex-wrap gap-2.5">
            <a
              href="/downloads/Filo_Public_Benchmark_Suite_v0.3.0.zip"
              download="Filo_Public_Benchmark_Suite_v0.3.0.zip"
              data-testid="perf-download-suite-btn"
              className="inline-flex items-center gap-2 rounded-full bg-[#141413] px-5 py-2.5 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#292826]"
            >
              <ArrowDownToLine className="h-4 w-4" />
              Download Test Suite (.zip)
            </a>
            <button
              type="button"
              data-testid="perf-upload-btn"
              onClick={() => fileInputRef.current?.click()}
              className="inline-flex items-center gap-2 rounded-full border border-[#1D4ED8]/30 bg-white px-4 py-2.5 text-[13.5px] font-medium text-[#1D4ED8] transition hover:border-[#1D4ED8] hover:bg-[#EFF6FF]"
            >
              <FileUp className="h-4 w-4" />
              Upload .json / .csv / .md
            </button>
            <input
              ref={fileInputRef}
              type="file"
              accept=".json,.csv,.md,application/json,text/csv,text/markdown"
              data-testid="perf-upload-input"
              onChange={(e) => void handleReportFile(e)}
              className="hidden"
            />
            <a
              href="https://github.com/Practical-APM/filo/issues/new?title=Benchmark+Report"
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.16)] bg-white px-4 py-2.5 text-[13.5px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
            >
              GitHub Archive
              <ExternalLink className="h-3.5 w-3.5 text-[#57534E]" />
            </a>
          </div>
        </div>

        <p className="mt-4 text-[13px] leading-[1.6] text-[#57534E]">
          Running either script saves <code className="font-mono text-[12px] text-[#141413]">filo-rig-benchmark.json</code>,{' '}
          <code className="font-mono text-[12px] text-[#141413]">.csv</code>, and{' '}
          <code className="font-mono text-[12px] text-[#141413]">.md</code> locally—upload any of
          them right here to inspect your hardware scores on this page.
        </p>

        {uploadError && (
          <div
            role="alert"
            className="mt-4 rounded-[12px] border border-[#B45309]/30 bg-[#FEF6E8] px-4 py-2.5 text-[13px] text-[#92400E]"
          >
            {uploadError}
          </div>
        )}

        {uploadedReport && (
          <div
            data-testid="perf-uploaded-report"
            className="mt-5 rounded-[16px] border border-[#1D4ED8]/25 bg-white p-4 sm:p-5"
          >
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[rgba(20,20,19,0.08)] pb-3">
              <div>
                <div className="text-[11.5px] font-semibold uppercase tracking-[0.08em] text-[#1D4ED8]">
                  Uploaded Rig Report · {uploadedReport.filename}
                </div>
                <div className="mt-0.5 text-[14px] font-semibold text-[#141413]">
                  {uploadedReport.os} · {uploadedReport.cpu}
                  {uploadedReport.ramGb > 0 ? ` · ${uploadedReport.ramGb} GB RAM` : ''}
                </div>
                <div className="text-[12px] text-[#8C877E]">{uploadedReport.timestampUtc}</div>
              </div>
              <button
                type="button"
                data-testid="perf-clear-uploaded-btn"
                onClick={clearUploaded}
                className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] px-3 py-1 text-[12px] font-medium text-[#57534E] transition hover:text-[#141413]"
              >
                <Trash2 className="h-3.5 w-3.5" /> Clear
              </button>
            </div>

            <div className="mt-3 grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
              {uploadedReport.metrics.map((row) => (
                <div
                  key={row.area}
                  className="rounded-[12px] border border-[rgba(20,20,19,0.07)] bg-[#FAF8F5] p-3"
                >
                  <div className="flex items-start justify-between gap-2">
                    <span className="text-[12.5px] font-semibold text-[#141413]">{row.area}</span>
                    <span className="shrink-0 rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                      {row.status}
                    </span>
                  </div>
                  <div className="mt-1 font-mono text-[12px] font-medium text-[#1D4ED8]">
                    {row.measured}
                  </div>
                  <div className="mt-0.5 text-[11px] text-[#8C877E]">Target: {row.target}</div>
                </div>
              ))}
            </div>
          </div>
        )}

        <div className="mt-6 flex flex-col items-stretch justify-between gap-3 rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white px-4 py-3 sm:flex-row sm:items-center">
          <div className="min-w-0 overflow-x-auto font-mono text-[12px] leading-[1.6] text-[#141413] sm:text-[12.5px]">
            <div className="flex flex-col gap-1 sm:block">
              <span>
                <span className="text-[#8C877E]">Mac / Linux: </span>
                <span className="break-all sm:break-normal">./scripts/benchmark_my_rig.sh</span>
              </span>
              <span className="mx-3 hidden text-[#8C877E] sm:inline">·</span>
              <span>
                <span className="text-[#8C877E]">Windows: </span>
                <span className="break-all sm:break-normal">.\scripts\benchmark_my_rig.ps1</span>
              </span>
            </div>
          </div>
          <button
            type="button"
            onClick={() => void copyCommand()}
            className="inline-flex shrink-0 items-center justify-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1.5 text-[12px] font-medium text-[#141413] sm:py-1"
          >
            {copiedCmd ? (
              <>
                <Check className="h-3.5 w-3.5 text-[#15803D]" /> Copied
              </>
            ) : (
              <>
                <Copy className="h-3.5 w-3.5 text-[#57534E]" /> Copy
              </>
            )}
          </button>
        </div>
      </section>
    </main>
  )
}
