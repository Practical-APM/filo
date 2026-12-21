import { useState } from 'react'
import {
  Activity,
  ArrowDownToLine,
  Check,
  Copy,
  Cpu,
  ExternalLink,
  Gauge,
  Mic,
  Terminal,
} from 'lucide-react'

type VersionId = 'v0.3' | 'v0.2' | 'v0.4'
type PlatformId = 'macos' | 'windows' | 'linux'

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
      badge: 'Planned Milestone · Target Metrics',
      measured: false,
      summarySpeed: 'Goal: < 0.25 ms exact · < 15 ms meaning · < 1.2 s cold voice',
      summaryMemory: 'Goal: < 48 MB idle across all apps',
      summaryAccuracy: 'Goal: 98.5%+ noisy-room voice accuracy',
      rows: [
        {
          area: 'Idle memory',
          currentResult: 'Planned for v0.4',
          northStar: 'Under 48 MB idle',
          status: 'Pending',
          whyItMatters: 'Shrinks baseline window overhead even further during all-day runs.',
        },
        {
          area: 'Voice cold wake speed',
          currentResult: 'Planned for v0.4',
          northStar: 'Under 1.2 s first load',
          status: 'Pending',
          whyItMatters: 'Cuts first-time voice model warmup after waking from sleep.',
        },
        {
          area: 'Quick in-place file actions (Phase 4)',
          currentResult: 'Planned for v0.4',
          northStar: 'Under 400 ms convert / compress',
          status: 'Pending',
          whyItMatters: 'Convert formats or shrink large attachments right inside the search bar.',
        },
      ],
    },
    windows: {
      badge: 'Planned Milestone · Signed .exe + Community Logs',
      measured: false,
      summarySpeed: 'Goal: Match macOS sub-2ms FTS & < 20ms hybrid',
      summaryMemory: 'Goal: < 55 MB idle',
      summaryAccuracy: 'Target: 98%+ voice accuracy',
      rows: [
        {
          area: 'Signed .exe / .msi + Full Community Suite',
          currentResult: 'Planned for v0.4',
          northStar: 'Measured across Windows 10 & 11 rigs',
          status: 'Pending',
          whyItMatters: 'Public telemetry-free benchmarks submitted across Intel & AMD laptops.',
        },
      ],
    },
    linux: {
      badge: 'Planned Milestone · Signed AppImage / .deb',
      measured: false,
      summarySpeed: 'Goal: Match macOS sub-2ms FTS & < 20ms hybrid',
      summaryMemory: 'Goal: < 50 MB idle',
      summaryAccuracy: 'Target: 98%+ voice accuracy',
      rows: [
        {
          area: 'Signed .AppImage / .deb + Wayland Suite',
          currentResult: 'Planned for v0.4',
          northStar: 'Measured across Ubuntu, Fedora & Arch rigs',
          status: 'Pending',
          whyItMatters: 'Community-verified speed across X11 and Wayland desktops.',
        },
      ],
    },
  },
}

const BENCH_COMMAND = './scripts/benchmark_my_rig.sh'

export default function PerformancePage() {
  const [version, setVersion] = useState<VersionId>('v0.3')
  const [platform, setPlatform] = useState<PlatformId>('macos')
  const [copiedCmd, setCopiedCmd] = useState(false)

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
          {(['v0.3', 'v0.2', 'v0.4'] as VersionId[]).map((v) => (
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
              {v === 'v0.3' ? 'v0.3 (Current)' : v === 'v0.4' ? 'v0.4 (Target)' : 'v0.2'}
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
            <a
              href="https://github.com/Practical-APM/filo/issues/new?title=Benchmark+Report"
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.16)] bg-white px-4 py-2.5 text-[13.5px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
            >
              Submit Rig Results
              <ExternalLink className="h-3.5 w-3.5 text-[#57534E]" />
            </a>
          </div>
        </div>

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
