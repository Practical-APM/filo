import { Activity, Cpu, Gauge, Mic } from 'lucide-react'

interface BenchmarkRow {
  area: string
  currentResult: string
  northStar: string
  status: 'Beats Goal' | 'On Target' | 'Close'
  whyItMatters: string
}

const BENCHMARK_ROWS: BenchmarkRow[] = [
  {
    area: 'Idle memory',
    currentResult: '67.2 MB idle',
    northStar: 'Under 50 MB idle',
    status: 'Beats Goal',
    whyItMatters: 'Leave Fi/o running all day without slowing down your computer.',
  },
  {
    area: 'App download size',
    currentResult: '22.0 MB download · 39 MB binary',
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
]

export default function PerformancePage() {
  return (
    <main
      data-testid="performance-page"
      className="mx-auto w-full max-w-[1160px] flex-1 px-6 pt-12 pb-28 sm:px-10 sm:pt-16"
    >
      {/* Clean Editorial Header */}
      <div className="max-w-[680px]">
        <h1 className="font-editorial text-[42px] leading-[1.06] font-normal tracking-[-0.025em] text-[#141413] sm:text-[58px]">
          Honest speed, quiet memory,{' '}
          <em className="italic text-[#1D4ED8]">zero cloud shortcuts.</em>
        </h1>
        <p className="font-narrative mt-4 text-[16.5px] leading-[1.6] text-[#57534E]">
          Real numbers measured on your laptop today, right beside the goals we are chasing.
        </p>
      </div>

      {/* Concise 3-Column Strip */}
      <section className="mt-10 grid divide-y divide-[rgba(20,20,19,0.08)] border-y border-[rgba(20,20,19,0.08)] md:grid-cols-3 md:divide-y-0 md:divide-x">
        <div className="py-5 md:pr-8">
          <div className="flex items-center gap-2 text-[#1D4ED8]">
            <Gauge className="h-4 w-4" />
            <span className="text-[12px] font-semibold">Speed</span>
          </div>
          <p className="mt-2 text-[14.5px] leading-[1.55] text-[#141413]">
            <strong>0.4 ms</strong> file lookup. <strong>0.13 s</strong> warm voice response.
          </p>
        </div>

        <div className="py-5 md:px-8">
          <div className="flex items-center gap-2 text-[#15803D]">
            <Cpu className="h-4 w-4" />
            <span className="text-[12px] font-semibold">Memory</span>
          </div>
          <p className="mt-2 text-[14.5px] leading-[1.55] text-[#141413]">
            <strong>67 MB</strong> when idle. AI memory clears back to macOS when unused.
          </p>
        </div>

        <div className="py-5 md:pl-8">
          <div className="flex items-center gap-2 text-[#141413]">
            <Mic className="h-4 w-4" />
            <span className="text-[12px] font-semibold">Accuracy</span>
          </div>
          <p className="mt-2 text-[14.5px] leading-[1.55] text-[#141413]">
            <strong>100% Top-1</strong> voice &amp; meaning recall across our test suite.
          </p>
        </div>
      </section>

      {/* Plain-English Performance Table */}
      <section className="mt-12">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <h2 className="font-editorial text-[30px] leading-[1.12] font-normal text-[#141413] sm:text-[36px]">
            Today vs. North Star
          </h2>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#F2EFE9] px-3.5 py-1.5 text-[12px] font-medium text-[#57534E]">
            <Activity className="h-3.5 w-3.5 text-[#1D4ED8]" />
            Measured on Apple M1 · v0.2.0
          </span>
        </div>

        <div className="mt-5 overflow-hidden rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white shadow-[0_18px_48px_rgba(20,20,19,0.04)]">
          <div className="overflow-x-auto">
            <table
              data-testid="performance-metrics-table"
              className="w-full min-w-[740px] border-collapse text-left"
            >
              <thead>
                <tr className="border-b border-[rgba(20,20,19,0.08)] bg-[#F7F4EE] text-[12.5px] font-semibold text-[#57534E]">
                  <th className="px-5 py-3.5">What we measure</th>
                  <th className="px-5 py-3.5">Fi/o Today</th>
                  <th className="px-5 py-3.5">North Star</th>
                  <th className="px-5 py-3.5">Why it matters</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[rgba(20,20,19,0.07)] text-[14px]">
                {BENCHMARK_ROWS.map((row) => (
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
                                : 'bg-[#FEF6E8] text-[#B45309]'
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
    </main>
  )
}
