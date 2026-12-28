import { useRef, useState, type ChangeEvent } from 'react'
import {
  Activity,
  ArrowDownToLine,
  ArrowRight,
  Check,
  Copy,
  Cpu,
  ExternalLink,
  FileUp,
  Gauge,
  Mic,
  Terminal,
  Trash2,
  TrendingDown,
  TrendingUp,
} from 'lucide-react'

type VersionId = 'v0.4.4' | 'v0.4.3' | 'v0.4.1' | 'v0.4' | 'v0.3.6' | 'v0.3' | 'v0.2'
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
    if (line.includes('[BENCH:HANDS_FREE]')) return 'Hands-Free Wake & Screen Context'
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
  'v0.4.4': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 28 (v0.4.4 Hardening Build)',
      measured: true,
      summarySpeed: '0.02 ms screen read · 0.49 ms wake check · 0.33 ms sheet · 22.6 ms meaning',
      summaryMemory: '1.77 MB hands-free extra · 210.7 MB shared peak · 23.0 MB download',
      summaryAccuracy: '100/100 wake phrase matches · 0/100 false wakes · 100% #1 picks',
      rows: [
        {
          area: 'Hands-free background memory',
          currentResult: '1.77 MB extra · 11.86 MB worker peak',
          northStar: 'Under 20 MB extra',
          status: 'Beats Goal',
          whyItMatters: 'Requires saving at least one voice sample first so uncalibrated room noise never wakes the speech engine.',
        },
        {
          area: 'Quiet-room CPU usage (per minute)',
          currentResult: '8.48 ms per 60 seconds',
          northStar: 'Under 50 ms / min',
          status: 'Beats Goal',
          whyItMatters: 'Skips heavy audio processing during silence so your battery lasts cleanly all day.',
        },
        {
          area: 'Wake phrase check ("Hey Fi/o")',
          currentResult: '0.49 ms typical · 100/100 match · 0 false wakes',
          northStar: 'Under 10 ms · 0 false wakes',
          status: 'Beats Goal',
          whyItMatters: 'Lab score on voice samples (Beta in live rooms — calibrating 3 samples first keeps false wakes down).',
        },
        {
          area: 'Screen context & voice commands',
          currentResult: '0.02 ms screen read · 0.001 ms command',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Only displays a banner when an open window title or hint was actually read in RAM.',
        },
        {
          area: 'Peak memory (shared test process)',
          currentResult: '210.7 MB peak · 120.5 MB reading scans',
          northStar: 'Under 200 MB',
          status: 'Close',
          whyItMatters: '15.4 MB heavier in the combined sequential test process; the live desktop app isolates AI search into a separate worker that unloads when idle.',
        },
        {
          area: 'Scanning 322 files & 60,000 rows',
          currentResult: '0.40 s total · 5.18 MB DB',
          northStar: 'Under 1 s',
          status: 'Beats Goal',
          whyItMatters: 'Indexes a starter folder fast while skipping iCloud/OneDrive online-only files so nothing downloads.',
        },
        {
          area: 'Spreadsheet & misspelled lookups',
          currentResult: '0.33 ms sheet · 3.23 ms typo (100% found)',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Finds exact invoice rows and misspelled filenames immediately as you type or speak.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.6 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'On Target',
          whyItMatters: 'Finds what you meant even when zero words match the filename.',
        },
        {
          area: 'Reading words inside scans & photos',
          currentResult: '289.7 ms / page · 746.5 ms photo',
          northStar: 'Under 500 ms / page',
          status: 'On Target',
          whyItMatters: 'Reads printed text inside PDFs and screenshots offline without internet or extra downloads.',
        },
        {
          area: 'Safe file prep, AI bridge & guardrails',
          currentResult: '0.19 ms AI bridge · 10.7 ms WebP · 0.32 ms doc PDF',
          northStar: 'Under 3 ms AI bridge',
          status: 'Beats Goal',
          whyItMatters: 'Compresses all PDF pages without dropping any, avoids duplicate paragraphs, and locks local AI access behind a password token.',
        },
      ],
    },
    windows: {
      badge: 'Hardened for Windows · Ready for community PC tests',
      measured: false,
      summarySpeed: 'All search, cloud-stub protection, and PDF fixes apply to Windows builds too',
      summaryMemory: 'Target: under 70 MB at rest · light modern installer',
      summaryAccuracy: 'Skips OneDrive online-only files automatically and isolates multi-file uploads safely',
      rows: [
        {
          area: 'Keyword, Excel & Phase A Safety Fixes',
          currentResult: 'Pending Windows check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Shares the exact hardened core engine; live PC numbers appear once community Windows tests are uploaded.',
        },
      ],
    },
    linux: {
      badge: 'Experimental on Linux (Best on X11) · Ready for community tests',
      measured: false,
      summarySpeed: 'Hardened search & file prep · Wayland global paste remains experimental',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Locks local AI access by token and protects multi-file folder handoffs',
      rows: [
        {
          area: 'Keyword, Excel & Linux Experimental Status',
          currentResult: 'Pending Linux check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Core search and safety fixes are shared; live Linux hardware timing appears once community runs are shared.',
        },
      ],
    },
  },
  'v0.4.3': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 28 (v0.4.3 Tag)',
      measured: true,
      summarySpeed: '0.02 ms screen read · 0.50 ms wake check · 0.32 ms sheet · 21.9 ms meaning',
      summaryMemory: '1.84 MB hands-free extra · 195.3 MB shared peak · 23.0 MB download',
      summaryAccuracy: '100/100 wake phrase matches · 0/100 false wakes · 100% #1 picks',
      rows: [
        {
          area: 'Hands-free background memory',
          currentResult: '1.84 MB extra · 11.95 MB worker peak',
          northStar: 'Under 20 MB extra',
          status: 'Beats Goal',
          whyItMatters: 'Stays ready quietly in the background waiting for "Hey Fi/o" without slowing down your computer.',
        },
        {
          area: 'Quiet-room CPU usage (per minute)',
          currentResult: '8.40 ms per 60 seconds',
          northStar: 'Under 50 ms / min',
          status: 'Beats Goal',
          whyItMatters: 'Skips heavy audio work during silence so your laptop battery lasts all day.',
        },
        {
          area: 'Wake phrase check ("Hey Fi/o")',
          currentResult: '0.49 ms typical · 100/100 match · 0 false wakes',
          northStar: 'Under 10 ms · 0 false wakes',
          status: 'Beats Goal',
          whyItMatters: 'Recognizes your saved voice samples locally without sending a single audio clip to the cloud.',
        },
        {
          area: 'Screen context & voice commands',
          currentResult: '0.02 ms screen read · 0.001 ms command',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Notices which window is open and catches spoken "paste it" or "cancel" instantly.',
        },
        {
          area: 'Peak memory during smart search',
          currentResult: '195.3 MB peak · 123.0 MB reading scans',
          northStar: 'Under 200 MB',
          status: 'Beats Goal',
          whyItMatters: 'Stays under 200 MB even after OCR and hands-free tests share one process, then settles cleanly.',
        },
        {
          area: 'Scanning 322 files & 60,000 rows',
          currentResult: '0.30 s total · 5.18 MB DB',
          northStar: 'Under 1 s',
          status: 'Beats Goal',
          whyItMatters: 'Indexes a whole starter folder and huge spreadsheet in under a third of a second.',
        },
        {
          area: 'Spreadsheet & misspelled lookups',
          currentResult: '0.32 ms sheet · 3.07 ms typo (100% found)',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Finds exact invoice rows and misspelled filenames right as you speak or type.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '21.9 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'Beats Goal',
          whyItMatters: 'Finds what you meant even when zero words match the filename.',
        },
        {
          area: 'Reading words inside scans & photos',
          currentResult: '292.9 ms / page · 605.0 ms photo',
          northStar: 'Under 500 ms / page',
          status: 'On Target',
          whyItMatters: 'Reads printed text inside PDFs and receipts offline without extra downloads.',
        },
        {
          area: 'File prep, AI tools & private safety',
          currentResult: '0.19 ms AI tools · 11.0 ms WebP · 0.47 ms doc PDF',
          northStar: 'Under 3 ms AI tools',
          status: 'Beats Goal',
          whyItMatters: 'Converts files safely without touching originals and keeps private folders hidden.',
        },
      ],
    },
    windows: {
      badge: 'Updated for Windows · Ready for community PC tests',
      measured: false,
      summarySpeed: 'Built to match sub-2 ms search, screen context & single-key wake',
      summaryMemory: 'Target: under 70 MB at rest · light modern installer',
      summaryAccuracy: 'New Windows brand icon, streamlined setup & hands-free voice included',
      rows: [
        {
          area: 'Keyword, Excel & Hands-Free Parity',
          currentResult: 'Pending Windows check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Built to parity with macOS; live timing will appear once Windows hardware tests are uploaded.',
        },
      ],
    },
    linux: {
      badge: 'Updated for Linux · Ready for community tests',
      measured: false,
      summarySpeed: 'Built to match sub-2 ms search and quiet hands-free wake',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Hands-free voice, clipboard paste & folder privacy included',
      rows: [
        {
          area: 'Keyword, Excel & Hands-Free Parity',
          currentResult: 'Pending Linux check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Built cleanly; live timing will appear after community Linux runs are shared.',
        },
      ],
    },
  },
  'v0.4.1': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 24',
      measured: true,
      summarySpeed: '0.33 ms spreadsheet lookup · 282 ms PDF page · 153 ms voice',
      summaryMemory: '23.0 MB download · 50.2 MB on Mac · 190.4 MB peak memory',
      summaryAccuracy: '98.95% spoken words · 20/20 voice picks #1',
      rows: [
        {
          area: 'App download size',
          currentResult: '23.0 MB download · 50.2 MB app',
          northStar: 'Under 200 MB',
          status: 'Beats Goal',
          whyItMatters: 'Light installer with quick screenshots, voice control, and previews built in.',
        },
        {
          area: 'Peak memory during smart search',
          currentResult: '190.4 MB peak · 124.0 MB reading scans',
          northStar: 'Under 200 MB',
          status: 'Beats Goal',
          whyItMatters: 'Stays under 200 MB even while searching by meaning, and drops when idle.',
        },
        {
          area: 'Scanning 322 files & 60,000 rows',
          currentResult: '0.29 s total · 5.2 MB index',
          northStar: 'Under 1 s',
          status: 'Beats Goal',
          whyItMatters: 'Ready to search a whole starter folder in under a third of a second.',
        },
        {
          area: 'Spreadsheet lookup (60,000 rows)',
          currentResult: '0.33 ms',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Jumps straight to one invoice number or cell as you type.',
        },
        {
          area: 'Misspelled filenames (1,500 files)',
          currentResult: '3.15 ms · 100% found',
          northStar: 'Under 6 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Still pulls up the right file at the top even when typed wrong.',
        },
        {
          area: 'Dates, voice & saved nicknames',
          currentResult: '0.13 ms · 100% #1 match',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Remembers files you pick twice and ranks yesterday’s scans first.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.6 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'On Target',
          whyItMatters: 'Finds what you meant even when zero words match the filename.',
        },
        {
          area: 'Reading words inside scans & photos',
          currentResult: '281.6 ms / page · 668.2 ms photo',
          northStar: 'Under 500 ms / page',
          status: 'On Target',
          whyItMatters: 'Reads text inside receipts, PDFs, and clipboard screenshots without internet.',
        },
        {
          area: 'Voice accuracy & speed',
          currentResult: '98.95% words · 152.7 ms',
          northStar: '98%+ words · Under 150 ms',
          status: 'Beats Goal',
          whyItMatters: '20 out of 20 spoken requests found the right file #1—even in a busy room.',
        },
        {
          area: 'Connected AI tools (Claude & Cursor)',
          currentResult: '0.19 ms',
          northStar: 'Under 3 ms',
          status: 'Beats Goal',
          whyItMatters: 'Lets your AI apps look up files inside your allowed folders privately.',
        },
      ],
    },
    windows: {
      badge: 'Updated for Windows · Ready for community PC tests',
      measured: false,
      summarySpeed: 'Built to match sub-2 ms search and instant file prep',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Windows text reading, instant paste & single-key wake included',
      rows: [
        {
          area: 'Keyword, Excel & Quick Prep',
          currentResult: 'Pending Windows check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Built cleanly; live timing will appear after Windows hardware runs are shared.',
        },
      ],
    },
    linux: {
      badge: 'Updated for Linux · Ready for community tests',
      measured: false,
      summarySpeed: 'Built to match sub-2 ms search and instant file prep',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Linux text reading, clipboard paste & local AI sharing included',
      rows: [
        {
          area: 'Keyword, Excel & Quick Prep',
          currentResult: 'Pending Linux check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Built cleanly; live timing will appear after community Linux runs are shared.',
        },
      ],
    },
  },
  'v0.3.6': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 22 (v0.3.6 Release)',
      measured: true,
      summarySpeed: '0.31 ms lookup · 0.33 s folder scan · 0.27 ms AI helper',
      summaryMemory: '67.2 MB at rest · 22.0 MB download · 0 MB extra add-ons',
      summaryAccuracy: '97.89% spoken words · 100% #1 meaning & date picks',
      rows: [
        {
          area: 'Memory at rest',
          currentResult: '67.2 MB at rest (230.9 MB live peak)',
          northStar: 'Under 70 MB',
          status: 'Beats Goal',
          whyItMatters: 'Runs quietly all day without slowing down your computer.',
        },
        {
          area: 'App download size',
          currentResult: '22.0 MB download · 48.2 MB app',
          northStar: 'Under 200 MB',
          status: 'Beats Goal',
          whyItMatters: 'Downloads in seconds without filling your drive.',
        },
        {
          area: 'Scanning 322 files & 60,000 rows',
          currentResult: '0.33 s total · 5.1 MB index',
          northStar: 'Under 1 s',
          status: 'Beats Goal',
          whyItMatters: 'Ready to search right after setup.',
        },
        {
          area: 'Spreadsheet lookup (60,000 rows)',
          currentResult: '0.31 ms',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Finds individual cells inside huge sheets immediately.',
        },
        {
          area: 'Misspelled filenames (1,500 files)',
          currentResult: '3.48 ms · 100% found',
          northStar: 'Under 6 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Still finds the exact file when names are misspelled.',
        },
        {
          area: 'Dates & file types',
          currentResult: '0.16 ms · 100% #1 match',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Ask "invoice from last Tuesday" and get the right PDF first.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '23.2 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'On Target',
          whyItMatters: 'Finds what you meant even when you forgot the filename.',
        },
        {
          area: 'Reading words inside scans & photos',
          currentResult: '300.0 ms / page · 754 ms photo',
          northStar: 'Under 500 ms / page',
          status: 'On Target',
          whyItMatters: 'Makes receipts and scans searchable with zero extra download.',
        },
        {
          area: 'Connected AI tools (Claude & Cursor)',
          currentResult: '0.27 ms',
          northStar: 'Under 3 ms',
          status: 'Beats Goal',
          whyItMatters: 'Claude and Cursor read exact spreadsheet rows privately.',
        },
        {
          area: 'Voice accuracy (quiet & noisy rooms)',
          currentResult: '97.89% words · 138.6 ms',
          northStar: '98%+ words',
          status: 'Close',
          whyItMatters: 'Filters background room chatter offline—zero cloud audio costs.',
        },
      ],
    },
    windows: {
      badge: 'Compiled for Windows · Awaiting Windows hardware test',
      measured: false,
      summarySpeed: 'Target: under 2 ms search & under 25 ms meaning lookup',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Windows text reading, instant paste & folder privacy built in',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Windows check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Run the open test script on Windows and share your report below.',
        },
        {
          area: 'Reading scans & screenshots',
          currentResult: 'Pending Windows check',
          northStar: 'Under 500 ms / page',
          status: 'Pending',
          whyItMatters: 'Measured honestly once Windows hardware runs are shared.',
        },
      ],
    },
    linux: {
      badge: 'Compiled for Linux · Awaiting Linux hardware test',
      measured: false,
      summarySpeed: 'Target: under 2 ms search & under 25 ms meaning lookup',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Linux text reading, clipboard paste & folder privacy built in',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Linux check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Run the open test script on Ubuntu, Arch, or Fedora to share scores.',
        },
        {
          area: 'Reading scans & screenshots',
          currentResult: 'Pending Linux check',
          northStar: 'Under 600 ms / page',
          status: 'Pending',
          whyItMatters: 'We only post real numbers once hardware runs are recorded.',
        },
      ],
    },
  },
  'v0.3': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 21',
      measured: true,
      summarySpeed: '0.41 ms lookup · 130 ms voice',
      summaryMemory: '67.2 MB at rest · Unloads cleanly',
      summaryAccuracy: '97.89% spoken words · 100% #1 picks',
      rows: [
        {
          area: 'Memory at rest',
          currentResult: '67.2 MB at rest',
          northStar: 'Under 70 MB',
          status: 'Beats Goal',
          whyItMatters: 'Leave Fi/o running all day without slowing down your computer.',
        },
        {
          area: 'App download size',
          currentResult: '22.0 MB download · 40.0 MB app',
          northStar: 'Under 200 MB',
          status: 'Beats Goal',
          whyItMatters: 'Downloads in seconds and stays light on storage.',
        },
        {
          area: 'Spreadsheet lookup',
          currentResult: '0.41 ms',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Results appear instantly—even inside 60,000 spreadsheet rows.',
        },
        {
          area: 'Misspelled filenames',
          currentResult: '3.14 ms · 100% found',
          northStar: 'Under 6 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Still finds the exact file even when misspelled.',
        },
        {
          area: 'Dates & file types',
          currentResult: '0.13 ms · 100% #1 match',
          northStar: 'Under 2 ms · 100%',
          status: 'Beats Goal',
          whyItMatters: 'Ask "invoice from last Tuesday" and get the right file first.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.5 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'On Target',
          whyItMatters: 'Finds what you meant even when you forgot the filename.',
        },
        {
          area: 'Reading words inside scans',
          currentResult: '293.0 ms / page',
          northStar: 'Under 500 ms / page',
          status: 'On Target',
          whyItMatters: 'Makes receipts and screenshots searchable with zero extra download.',
        },
        {
          area: 'Voice accuracy',
          currentResult: '97.89% words · 130 ms',
          northStar: '98%+ words',
          status: 'Close',
          whyItMatters: 'Turns voice searches into matching files the moment you stop talking.',
        },
      ],
    },
    windows: {
      badge: 'Ready for Windows · Awaiting Windows hardware test',
      measured: false,
      summarySpeed: 'Not yet measured on Windows hardware',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Windows text reading + hybrid search included',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Windows check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Run the open test script on Windows and submit your results below.',
        },
      ],
    },
    linux: {
      badge: 'Ready for Linux · Awaiting Linux hardware test',
      measured: false,
      summarySpeed: 'Not yet measured on Linux hardware',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Linux text reading + hybrid search included',
      rows: [
        {
          area: 'Keyword, Excel & meaning search',
          currentResult: 'Pending Linux check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Run the open test script on Ubuntu, Arch, or Fedora to share scores.',
        },
      ],
    },
  },
  'v0.2': {
    macos: {
      badge: 'Measured on Apple Silicon · Baseline Release',
      measured: true,
      summarySpeed: '0.31 ms lookup · 130 ms voice',
      summaryMemory: '67.2 MB at rest · 20.1 MB download',
      summaryAccuracy: '97.89% spoken words · 100% #1 picks',
      rows: [
        {
          area: 'Memory at rest',
          currentResult: '67.2 MB at rest',
          northStar: 'Under 70 MB',
          status: 'Beats Goal',
          whyItMatters: 'First public baseline before file prep and multi-file staging landed.',
        },
        {
          area: 'Spreadsheet lookup',
          currentResult: '0.31 ms',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Sub-millisecond lookups across 60,000 spreadsheet rows.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.4 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'On Target',
          whyItMatters: 'Baseline local meaning search speed.',
        },
        {
          area: 'Reading words inside scans',
          currentResult: '282.0 ms / page',
          northStar: 'Under 500 ms / page',
          status: 'On Target',
          whyItMatters: 'Baseline offline scan reading speed.',
        },
        {
          area: 'Voice accuracy',
          currentResult: '97.89% words · 100% #1 match',
          northStar: '98%+ words',
          status: 'Close',
          whyItMatters: 'Baseline room cleanup accuracy across noisy rooms.',
        },
      ],
    },
    windows: {
      badge: 'Mac-only release in v0.2',
      measured: false,
      summarySpeed: 'Windows support added in v0.3',
      summaryMemory: 'Not released in v0.2',
      summaryAccuracy: 'Not released in v0.2',
      rows: [
        {
          area: 'Windows status',
          currentResult: 'Not released in v0.2',
          northStar: 'Added in v0.3',
          status: 'Pending',
          whyItMatters: 'Switch to v0.3 or later above to view Windows benchmarks.',
        },
      ],
    },
    linux: {
      badge: 'Mac-only release in v0.2',
      measured: false,
      summarySpeed: 'Linux support added in v0.3',
      summaryMemory: 'Not released in v0.2',
      summaryAccuracy: 'Not released in v0.2',
      rows: [
        {
          area: 'Linux status',
          currentResult: 'Not released in v0.2',
          northStar: 'Added in v0.3',
          status: 'Pending',
          whyItMatters: 'Switch to v0.3 or later above to view Linux benchmarks.',
        },
      ],
    },
  },
  'v0.4': {
    macos: {
      badge: 'Measured on Apple Silicon · Dec 24 (v0.4.0 Release)',
      measured: true,
      summarySpeed: '0.32 ms lookup · 0.29 ms Docs→PDF · 49.96 ms receipts→PDF',
      summaryMemory: '192.1 MB peak memory · Zero extra downloads',
      summaryAccuracy: '98.95% spoken words · 100% nickname & date #1 picks',
      rows: [
        {
          area: 'Spreadsheet lookup (60,000 rows)',
          currentResult: '0.32 ms',
          northStar: 'Under 2 ms',
          status: 'Beats Goal',
          whyItMatters: 'Instant lookup across huge spreadsheets stays unaffected by conversions.',
        },
        {
          area: 'Saved nicknames & privacy blocklist',
          currentResult: '0.85 ms · Private files hidden',
          northStar: 'Under 5 ms',
          status: 'Beats Goal',
          whyItMatters: 'Nicknames like "my PAN card" win #1 while password files stay blocked.',
        },
        {
          area: 'Text & Word files → PDF or Word',
          currentResult: '0.29 ms Docs→PDF · 1.24 ms Text→Word',
          northStar: 'Under 100 ms',
          status: 'Beats Goal',
          whyItMatters: 'Turns notes and drafts into clean shareable copies without editing originals.',
        },
        {
          area: 'Photos → Smaller WebP, Clean PNG or PDF',
          currentResult: '10.17 ms WebP · 16.08 ms PNG · 25.72 ms Img→PDF',
          northStar: 'Under 500 ms',
          status: 'Beats Goal',
          whyItMatters: 'Prepares crisp smaller copies offline without touching your originals.',
        },
        {
          area: 'Combine receipts → PDF & Excel slices',
          currentResult: '49.96 ms receipts→PDF · 3.04 ms CSV slice',
          northStar: 'Under 250 ms',
          status: 'Beats Goal',
          whyItMatters: 'Combines receipts or pulls matching spreadsheet rows cleanly in one step.',
        },
        {
          area: 'Connected AI tools (Claude & Cursor)',
          currentResult: '0.19 ms',
          northStar: 'Under 3 ms',
          status: 'Beats Goal',
          whyItMatters: 'AI apps get read-only folder access with zero private files exposed.',
        },
        {
          area: 'Searching by meaning',
          currentResult: '22.7 ms · 100% found',
          northStar: 'Under 25 ms',
          status: 'Beats Goal',
          whyItMatters: 'Finds what you meant offline without uploading your files.',
        },
        {
          area: 'Voice accuracy (quiet & noisy rooms)',
          currentResult: '98.95% words · 138.6 ms',
          northStar: '98%+ words',
          status: 'Beats Goal',
          whyItMatters: 'Handles natural spoken requests offline even with room chatter.',
        },
      ],
    },
    windows: {
      badge: 'Ready for Windows · Awaiting Windows hardware test',
      measured: false,
      summarySpeed: 'Built to match sub-2 ms search and under-50 ms file prep',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Windows text reading, instant paste & local conversions included',
      rows: [
        {
          area: 'Keyword, Excel & Quick Conversions',
          currentResult: 'Pending Windows check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Run the open test script on Windows and upload your report below.',
        },
      ],
    },
    linux: {
      badge: 'Ready for Linux · Awaiting Linux hardware test',
      measured: false,
      summarySpeed: 'Built to match sub-2 ms search and under-50 ms file prep',
      summaryMemory: 'Target: under 70 MB at rest',
      summaryAccuracy: 'Linux text reading, clipboard paste & local conversions included',
      rows: [
        {
          area: 'Keyword, Excel & Quick Conversions',
          currentResult: 'Pending Linux check',
          northStar: 'Under 2 ms search',
          status: 'Pending',
          whyItMatters: 'Run the open test script on Ubuntu, Arch, or Fedora to share scores.',
        },
      ],
    },
  },
}

interface CompareRow {
  id: string
  metric: string
  unitHint: 'Higher is better' | 'Lower is better'
  higherIsBetter: boolean
  axisMin?: number
  numeric: Record<VersionId, number>
  values: Record<VersionId, string>
  deltaLabel: (from: VersionId, to: VersionId) => { text: string; tone: 'better' | 'regressed' | 'steady' }
}

const COMPARE_METRICS: CompareRow[] = [
  {
    id: 'voice-acc',
    metric: 'Voice Word Accuracy',
    unitHint: 'Higher is better',
    higherIsBetter: true,
    axisMin: 95,
    numeric: {
      'v0.2': 97.89,
      'v0.3': 97.89,
      'v0.3.6': 97.89,
      'v0.4': 98.95,
      'v0.4.1': 98.95,
      'v0.4.3': 98.95,
      'v0.4.4': 98.95,
    },
    values: {
      'v0.2': '97.89%',
      'v0.3': '97.89%',
      'v0.3.6': '97.89%',
      'v0.4': '98.95%',
      'v0.4.1': '98.95%',
      'v0.4.3': '98.95%',
      'v0.4.4': '98.95%',
    },
    deltaLabel: (from, to) => {
      const score: Record<VersionId, number> = {
        'v0.2': 97.89,
        'v0.3': 97.89,
        'v0.3.6': 97.89,
        'v0.4': 98.95,
        'v0.4.1': 98.95,
        'v0.4.3': 98.95,
        'v0.4.4': 98.95,
      }
      const d = Number((score[to] - score[from]).toFixed(2))
      if (d > 0) return { text: `+${d}% accuracy`, tone: 'better' }
      if (d < 0) return { text: `${d}% accuracy`, tone: 'regressed' }
      return { text: 'Same', tone: 'steady' }
    },
  },
  {
    id: 'voice-speed',
    metric: 'Voice Response Speed',
    unitHint: 'Lower is better',
    higherIsBetter: false,
    numeric: {
      'v0.2': 130,
      'v0.3': 130,
      'v0.3.6': 138.6,
      'v0.4': 138.6,
      'v0.4.1': 152.7,
      'v0.4.3': 152.7,
      'v0.4.4': 152.7,
    },
    values: {
      'v0.2': '130.0 ms',
      'v0.3': '130.0 ms',
      'v0.3.6': '138.6 ms',
      'v0.4': '138.6 ms',
      'v0.4.1': '152.7 ms',
      'v0.4.3': '152.7 ms',
      'v0.4.4': '152.7 ms',
    },
    deltaLabel: (from, to) => {
      const ms: Record<VersionId, number> = {
        'v0.2': 130,
        'v0.3': 130,
        'v0.3.6': 138.6,
        'v0.4': 138.6,
        'v0.4.1': 152.7,
        'v0.4.3': 152.7,
        'v0.4.4': 152.7,
      }
      const d = Number((ms[to] - ms[from]).toFixed(1))
      if (d < -3) return { text: `${Math.abs(d)} ms faster`, tone: 'better' }
      if (d > 5) return { text: `+${d} ms slower`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
  {
    id: 'pdf-ocr',
    metric: 'Reading Scanned PDFs',
    unitHint: 'Lower is better',
    higherIsBetter: false,
    numeric: {
      'v0.2': 282,
      'v0.3': 293,
      'v0.3.6': 300,
      'v0.4': 336.6,
      'v0.4.1': 281.6,
      'v0.4.3': 292.9,
      'v0.4.4': 289.7,
    },
    values: {
      'v0.2': '282.0 ms',
      'v0.3': '293.0 ms',
      'v0.3.6': '300.0 ms',
      'v0.4': '336.6 ms',
      'v0.4.1': '281.6 ms',
      'v0.4.3': '292.9 ms',
      'v0.4.4': '289.7 ms',
    },
    deltaLabel: (from, to) => {
      const ms: Record<VersionId, number> = {
        'v0.2': 282,
        'v0.3': 293,
        'v0.3.6': 300,
        'v0.4': 336.6,
        'v0.4.1': 281.6,
        'v0.4.3': 292.9,
        'v0.4.4': 289.7,
      }
      const d = Number((ms[to] - ms[from]).toFixed(1))
      if (d < -5) return { text: `${Math.abs(d)} ms faster`, tone: 'better' }
      if (d > 10) return { text: `+${d} ms slower`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
  {
    id: 'meaning-speed',
    metric: 'Searching by Meaning',
    unitHint: 'Lower is better',
    higherIsBetter: false,
    numeric: {
      'v0.2': 22.39,
      'v0.3': 22.49,
      'v0.3.6': 23.23,
      'v0.4': 22.69,
      'v0.4.1': 22.63,
      'v0.4.3': 21.92,
      'v0.4.4': 22.56,
    },
    values: {
      'v0.2': '22.4 ms',
      'v0.3': '22.5 ms',
      'v0.3.6': '23.2 ms',
      'v0.4': '22.7 ms',
      'v0.4.1': '22.6 ms',
      'v0.4.3': '21.9 ms',
      'v0.4.4': '22.6 ms',
    },
    deltaLabel: (from, to) => {
      const ms: Record<VersionId, number> = {
        'v0.2': 22.39,
        'v0.3': 22.49,
        'v0.3.6': 23.23,
        'v0.4': 22.69,
        'v0.4.1': 22.63,
        'v0.4.3': 21.92,
        'v0.4.4': 22.56,
      }
      const d = Number((ms[to] - ms[from]).toFixed(2))
      if (d < -0.5) return { text: `${Math.abs(d)} ms faster`, tone: 'better' }
      if (d > 0.8) return { text: `+${d} ms slower`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
  {
    id: 'peak-ram',
    metric: 'Peak Live Memory',
    unitHint: 'Lower is better',
    higherIsBetter: false,
    numeric: {
      'v0.2': 176.0,
      'v0.3': 184.0,
      'v0.3.6': 230.9,
      'v0.4': 192.1,
      'v0.4.1': 190.4,
      'v0.4.3': 195.3,
      'v0.4.4': 210.7,
    },
    values: {
      'v0.2': '176.0 MB',
      'v0.3': '184.0 MB',
      'v0.3.6': '230.9 MB',
      'v0.4': '192.1 MB',
      'v0.4.1': '190.4 MB',
      'v0.4.3': '195.3 MB',
      'v0.4.4': '210.7 MB',
    },
    deltaLabel: (from, to) => {
      const mb: Record<VersionId, number> = {
        'v0.2': 176.0,
        'v0.3': 184.0,
        'v0.3.6': 230.9,
        'v0.4': 192.1,
        'v0.4.1': 190.4,
        'v0.4.3': 195.3,
        'v0.4.4': 210.7,
      }
      const d = Number((mb[to] - mb[from]).toFixed(1))
      if (d < -5) return { text: `${Math.abs(d)} MB lighter`, tone: 'better' }
      if (d > 5) return { text: `+${d} MB heavier`, tone: 'regressed' }
      return { text: 'Steady', tone: 'steady' }
    },
  },
  {
    id: 'dmg-size',
    metric: 'Mac Download Size',
    unitHint: 'Lower is better',
    higherIsBetter: false,
    numeric: {
      'v0.2': 20.1,
      'v0.3': 22.0,
      'v0.3.6': 22.0,
      'v0.4': 22.0,
      'v0.4.1': 23.0,
      'v0.4.3': 23.0,
      'v0.4.4': 23.0,
    },
    values: {
      'v0.2': '20.1 MB',
      'v0.3': '22.0 MB',
      'v0.3.6': '22.0 MB',
      'v0.4': '22.0 MB',
      'v0.4.1': '23.0 MB',
      'v0.4.3': '23.0 MB',
      'v0.4.4': '23.0 MB',
    },
    deltaLabel: (from, to) => {
      const mb: Record<VersionId, number> = {
        'v0.2': 20.1,
        'v0.3': 22.0,
        'v0.3.6': 22.0,
        'v0.4': 22.0,
        'v0.4.1': 23.0,
        'v0.4.3': 23.0,
        'v0.4.4': 23.0,
      }
      const d = Number((mb[to] - mb[from]).toFixed(1))
      if (d < 0) return { text: `${Math.abs(d)} MB smaller`, tone: 'better' }
      if (d > 0.5) return { text: `+${d} MB larger`, tone: 'regressed' }
      return { text: 'Same', tone: 'steady' }
    },
  },
]

const BENCH_COMMAND = './scripts/benchmark_my_rig.sh'

export default function PerformancePage() {
  const [version, setVersion] = useState<VersionId>('v0.4.4')
  const [compareFrom, setCompareFrom] = useState<VersionId>('v0.4.3')
  const [compareTo, setCompareTo] = useState<VersionId>('v0.4.4')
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
          {(['v0.4.4', 'v0.4.3', 'v0.4.1', 'v0.4', 'v0.3.6', 'v0.3', 'v0.2'] as VersionId[]).map((v) => (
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
              {v === 'v0.4.4' ? 'v0.4.4 (Current)' : v}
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

      {/* Visual Version Comparison */}
      <section
        data-testid="perf-compare-section"
        className="mt-12 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-white p-6 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:p-8"
      >
        <div className="flex flex-wrap items-end justify-between gap-4 border-b border-[rgba(20,20,19,0.08)] pb-5">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
              Visual Release Comparison · macOS
            </p>
            <h2 className="font-editorial mt-1 text-[28px] leading-[1.12] font-normal text-[#141413]">
              Compare any two releases at a glance
            </h2>
            <p className="mt-1 text-[13.5px] text-[#57534E]">
              Green bars show real improvements; amber bars highlight honest tradeoffs.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 text-[13px]">
            <label className="flex items-center gap-1.5">
              <span className="text-[#8C877E]">From:</span>
              <select
                data-testid="perf-compare-from"
                value={compareFrom}
                onChange={(e) => setCompareFrom(e.target.value as VersionId)}
                className="rounded-full border border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] px-3 py-1 font-medium text-[#141413]"
              >
                {(['v0.2', 'v0.3', 'v0.3.6', 'v0.4', 'v0.4.1', 'v0.4.3', 'v0.4.4'] as VersionId[]).map((v) => (
                  <option key={v} value={v}>
                    {v}
                  </option>
                ))}
              </select>
            </label>
            <ArrowRight className="h-3.5 w-3.5 text-[#8C877E]" />
            <label className="flex items-center gap-1.5">
              <span className="text-[#8C877E]">To:</span>
              <select
                data-testid="perf-compare-to"
                value={compareTo}
                onChange={(e) => setCompareTo(e.target.value as VersionId)}
                className="rounded-full border border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] px-3 py-1 font-medium text-[#1D4ED8]"
              >
                {(['v0.4.4', 'v0.4.3', 'v0.4.1', 'v0.4', 'v0.3.6', 'v0.3', 'v0.2'] as VersionId[]).map((v) => (
                  <option key={v} value={v}>
                    {v === 'v0.4.4' ? 'v0.4.4 (Current)' : v}
                  </option>
                ))}
              </select>
            </label>
          </div>
        </div>

        {/* Visual Headline Shift Summary Strip */}
        <div className="mt-5 grid gap-3 sm:grid-cols-3">
          {['peak-ram', 'pdf-ocr', 'voice-acc'].map((metricId) => {
            const m = COMPARE_METRICS.find((item) => item.id === metricId)
            if (!m) return null
            const delta = m.deltaLabel(compareFrom, compareTo)
            return (
              <div
                key={m.id}
                className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] px-4 py-3.5"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[12px] font-medium text-[#57534E]">{m.metric}</span>
                  <span
                    className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                      delta.tone === 'better'
                        ? 'bg-[#EEF5F0] text-[#15803D]'
                        : delta.tone === 'regressed'
                          ? 'bg-[#FEF6E8] text-[#B45309]'
                          : 'bg-white text-[#57534E]'
                    }`}
                  >
                    {delta.tone === 'better' && (
                      m.higherIsBetter ? <TrendingUp className="h-3 w-3" /> : <TrendingDown className="h-3 w-3" />
                    )}
                    {delta.text}
                  </span>
                </div>
                <div className="mt-2 flex items-baseline gap-2">
                  <span className="font-mono text-[20px] font-semibold tracking-[-0.02em] text-[#141413]">
                    {m.values[compareTo]}
                  </span>
                  <span className="font-mono text-[12px] text-[#8C877E]">
                    vs {m.values[compareFrom]}
                  </span>
                </div>
              </div>
            )
          })}
        </div>

        {/* Visual Dual Proportional Bar Grid */}
        <div className="mt-5 grid gap-4 md:grid-cols-2">
          {COMPARE_METRICS.map((row) => {
            const delta = row.deltaLabel(compareFrom, compareTo)
            const fromVal = row.numeric[compareFrom]
            const toVal = row.numeric[compareTo]
            const floor = row.axisMin ?? 0
            const maxSpan = Math.max(
              0.01,
              ...Object.values(row.numeric).map((n) => n - floor),
            )
            const fromPct = Math.max(14, Math.min(100, ((fromVal - floor) / maxSpan) * 100))
            const toPct = Math.max(14, Math.min(100, ((toVal - floor) / maxSpan) * 100))
            const barColor =
              delta.tone === 'better'
                ? 'bg-[#15803D]'
                : delta.tone === 'regressed'
                  ? 'bg-[#D97706]'
                  : 'bg-[#1D4ED8]'

            return (
              <div
                key={row.id}
                data-testid={`perf-compare-card-${row.id}`}
                className="rounded-[16px] border border-[rgba(20,20,19,0.08)] bg-[#FCFBF8] p-4"
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="text-[14px] font-semibold text-[#141413]">{row.metric}</div>
                    <div className="text-[11px] text-[#8C877E]">{row.unitHint}</div>
                  </div>
                  <span
                    className={`inline-block shrink-0 rounded-full px-2.5 py-0.5 text-[11.5px] font-medium ${
                      delta.tone === 'better'
                        ? 'bg-[#EEF5F0] text-[#15803D]'
                        : delta.tone === 'regressed'
                          ? 'bg-[#FEF6E8] text-[#B45309]'
                          : 'bg-[#F2EFE9] text-[#57534E]'
                    }`}
                  >
                    {delta.text}
                  </span>
                </div>

                <div className="mt-3.5 space-y-2.5">
                  <div className="flex items-center gap-3">
                    <span className="w-12 shrink-0 font-mono text-[11.5px] text-[#8C877E]">
                      {compareFrom}
                    </span>
                    <div className="h-2.5 flex-1 overflow-hidden rounded-full bg-[#EFECE5]">
                      <div
                        className="h-full rounded-full bg-[#C7C2B8] transition-all duration-500 ease-out"
                        style={{ width: `${fromPct}%` }}
                      />
                    </div>
                    <span className="w-20 shrink-0 text-right font-mono text-[12px] text-[#57534E]">
                      {row.values[compareFrom]}
                    </span>
                  </div>

                  <div className="flex items-center gap-3">
                    <span className="w-12 shrink-0 font-mono text-[11.5px] font-semibold text-[#141413]">
                      {compareTo}
                    </span>
                    <div className="h-3 flex-1 overflow-hidden rounded-full bg-[#EFECE5]">
                      <div
                        className={`h-full rounded-full transition-all duration-500 ease-out ${barColor}`}
                        style={{ width: `${toPct}%` }}
                      />
                    </div>
                    <span className="w-20 shrink-0 text-right font-mono text-[12.5px] font-semibold text-[#141413]">
                      {row.values[compareTo]}
                    </span>
                  </div>
                </div>
              </div>
            )
          })}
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
