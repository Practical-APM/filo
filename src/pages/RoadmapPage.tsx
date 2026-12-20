import { useState } from 'react'
import {
  ArrowRight,
  CheckCircle2,
  ClipboardCheck,
  Clock,
  Cpu,
  FileSearch,
  Laptop,
  ScanText,
  Sparkles,
  Wrench,
} from 'lucide-react'

type PhaseStatus = 'shipped' | 'next' | 'planned'

interface RoadmapPhase {
  id: number
  shortName: string
  title: string
  layerName: string
  status: PhaseStatus
  statusLabel: string
  objective: string
  plainSummary: string
  capabilities: string[]
  outcome: string
}

const ROADMAP_PHASES: RoadmapPhase[] = [
  {
    id: 1,
    shortName: 'Phase 1',
    title: 'Foundational OCR & Text Extraction',
    layerName: 'The Data Layer',
    status: 'shipped',
    statusLabel: 'Complete · Shipped in v0.2.0',
    objective: 'Turn Fi/o from a filename pointer into a true local document and image reader.',
    plainSummary:
      'Every screenshot, receipt, scanned PDF, spreadsheet cell, and Word document becomes searchable in plain text—without uploading a single byte or downloading heavy OCR models.',
    capabilities: [
      'Apple Vision on-device OCR for PNG, JPEG, WEBP, HEIC, TIFF, and scanned PDFs (0 MB extra download).',
      'Bundled PDFium parser for crisp text extraction across real-world PDFs alongside DOCX, Markdown, and 50k-row Excel/CSV sheets.',
      'Asynchronous, low-CPU background indexing with automatic file-change detection and safe 50 MB content caps.',
      'Structured SQLite FTS5 chunks mapped cleanly back to local paths and sheet/row/column positions.',
    ],
    outcome:
      'Establishes the permanent local content layer powering instant lookup, voice search, and every future workflow.',
  },
  {
    id: 2,
    shortName: 'Phase 2',
    title: 'Sub-Second Semantic & Hybrid Search',
    layerName: 'We Are Here · Voice & Meaning Layer',
    status: 'shipped',
    statusLabel: 'Complete · Active in v0.2.0',
    objective: 'Deliver intent-driven voice and text retrieval that beats Spotlight in speed and accuracy.',
    plainSummary:
      'Speak naturally—even in a noisy room—or type half-remembered descriptions like "invoice from last Tuesday" or "guradrails" and get the exact right file back in milliseconds.',
    capabilities: [
      'Hybrid RRF ranking combining instant FTS5 exact/Excel lookups (< 0.4 ms) with quantized local bge-small-en-v1.5 vectors (~22 ms warm).',
      'Natural-language temporal & file-type resolver ("screenshots from yesterday", "last Excel file I edited").',
      'Offline Parakeet TDT-CTC 110M INT8 voice search + clean dual-path audio pipeline with adaptive RNNoise noise cancellation.',
      'One-click drag-and-drop overlay (`acceptFirstMouse`), inline snippet previews, and 1-click local MCP connectors.',
    ],
    outcome:
      'Users retrieve exact documents in milliseconds without remembering filenames or digging through folders.',
  },
  {
    id: 3,
    shortName: 'Phase 3',
    title: 'Frictionless OS & Browser Handoff',
    layerName: 'Up Next · Zero-Dialog Flow',
    status: 'next',
    statusLabel: 'Up Next',
    objective: 'Eliminate native open/upload dialog friction across browsers and desktop apps.',
    plainSummary:
      'Instead of dragging across monitors or navigating macOS file-picker popups inside web forms, press a single key to inject your chosen file straight into the open upload prompt.',
    capabilities: [
      'Automatic clipboard file-path and handle capture so Cmd+V / Ctrl+V works reliably everywhere.',
      'Optional macOS AXUIElement & Windows UI Automation hooks that detect active browser upload dialogs.',
      'Safe direct path injection into open file-picker modals with zero false-positive popups.',
    ],
    outcome:
      'Bridges local file discovery directly into Chrome, Slack, Notion, and web forms with zero manual folder navigation.',
  },
  {
    id: 4,
    shortName: 'Phase 4',
    title: 'In-Place Triage & File Manipulation',
    layerName: 'Planned · Overlay Actions',
    status: 'planned',
    statusLabel: 'Planned',
    objective: 'Let users transform discovered files directly inside the Fi/o overlay.',
    plainSummary:
      'Convert formats, split PDFs, or shrink an oversized attachment right where you found it—never opening three heavyweight apps just to send one clean email.',
    capabilities: [
      'Inline action palette and voice triggers attached to any search result.',
      'Format conversion (DOCX to PDF, PNG to JPG), PDF split/merge, lossless compression, batch rename, and zip bundling.',
      'Natural-language command execution such as "Compress this PDF under 2 MB and copy it."',
    ],
    outcome:
      'Consolidates everyday single-file chores into the same sub-3-second overlay reflex.',
  },
  {
    id: 5,
    shortName: 'Phase 5',
    title: 'On-Device Semantic Parsing & Intelligence',
    layerName: 'Vision · Private Synthesis',
    status: 'planned',
    statusLabel: 'Planned',
    objective: 'Provide private, zero-cloud document Q&A, summaries, and action extraction.',
    plainSummary:
      'Ask a question about a contract or pull renewal dates from a 40-page PDF entirely on-device—getting a clean answer straight on your clipboard.',
    capabilities: [
      'Compact quantized on-device language model running over Fi/o’s Phase 1 OCR and text index.',
      'Voice & text prompts for summaries, key takeaways, translation, and action-item extraction.',
      'Instant copy-ready output without launching heavy editors or sending bytes to any cloud server.',
    ],
    outcome:
      'Completes Fi/o’s evolution into a local-first OS intelligence layer: read, find, hand off, transform, and synthesize privately.',
  },
]

function phaseIcon(id: number) {
  switch (id) {
    case 1:
      return <ScanText className="h-4 w-4" />
    case 2:
      return <FileSearch className="h-4 w-4" />
    case 3:
      return <ClipboardCheck className="h-4 w-4" />
    case 4:
      return <Wrench className="h-4 w-4" />
    default:
      return <Sparkles className="h-4 w-4" />
  }
}

export default function RoadmapPage({
  onGoHomeDownload,
}: {
  onGoHomeDownload: () => void
}) {
  const [selectedPhaseId, setSelectedPhaseId] = useState<number>(2)
  const activePhase = ROADMAP_PHASES.find((p) => p.id === selectedPhaseId) ?? ROADMAP_PHASES[1]

  return (
    <main
      data-testid="roadmap-page"
      className="mx-auto w-full max-w-[1220px] flex-1 px-6 pt-12 pb-28 sm:px-10 sm:pt-16"
    >
      {/* Editorial Intro */}
      <div className="max-w-[760px]">
        <h1 className="font-editorial text-[42px] leading-[1.06] font-normal tracking-[-0.025em] text-[#141413] sm:text-[58px]">
          Where Fi/o stands today,{' '}
          <em className="italic text-[#1D4ED8]">and what comes next.</em>
        </h1>
        <p className="font-narrative mt-5 text-[17px] leading-[1.65] text-[#57534E]">
          We are building Fi/o phase by phase—from a fast local text &amp; OCR foundation to a
          complete private file layer on macOS, with Windows &amp; Linux parity next in line.
        </p>

        {/* Live Progress Summary Strip */}
        <div className="mt-8 flex flex-wrap items-center gap-6 border-y border-[rgba(20,20,19,0.08)] py-4 text-[13.5px]">
          <div className="flex items-center gap-2 font-medium text-[#15803D]">
            <CheckCircle2 className="h-4 w-4" />
            <span>2 of 5 phases shipped (v0.2.0)</span>
          </div>
          <div className="flex items-center gap-2 font-medium text-[#1D4ED8]">
            <ArrowRight className="h-4 w-4" />
            <span>Current milestone: Phase 2 complete + Local MCP</span>
          </div>
          <div className="flex items-center gap-2 text-[#57534E]">
            <Clock className="h-4 w-4 text-[#8C877E]" />
            <span>Next up: Phase 3 OS Handoff &amp; Windows port</span>
          </div>
        </div>
      </div>

      {/* Visual Interactive Architecture Pipeline */}
      <section aria-label="Roadmap phases pipeline" className="mt-12">
        <div className="grid gap-3 md:grid-cols-5">
          {ROADMAP_PHASES.map((phase) => {
            const isSelected = phase.id === activePhase.id
            const isShipped = phase.status === 'shipped'
            const isNext = phase.status === 'next'

            return (
              <button
                key={phase.id}
                type="button"
                data-testid={`roadmap-step-${phase.id}`}
                onClick={() => setSelectedPhaseId(phase.id)}
                className={`group flex flex-col justify-between rounded-[16px] border p-4 text-left transition ${
                  isSelected
                    ? 'border-[#141413] bg-[#141413] text-[#FAF8F5] shadow-[0_18px_40px_rgba(20,20,19,0.16)]'
                    : 'border-[rgba(20,20,19,0.09)] bg-white text-[#141413] hover:border-[rgba(20,20,19,0.24)]'
                }`}
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className={`inline-flex h-7 w-7 items-center justify-center rounded-full ${
                        isSelected
                          ? 'bg-white/14 text-[#FAF8F5]'
                          : isShipped
                            ? 'bg-[#EEF5F0] text-[#15803D]'
                            : isNext
                              ? 'bg-[#EFF6FF] text-[#1D4ED8]'
                              : 'bg-[#F2EFE9] text-[#57534E]'
                      }`}
                    >
                      {phaseIcon(phase.id)}
                    </span>
                    <span
                      className={`rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                        isSelected
                          ? isShipped
                            ? 'bg-[#15803D] text-white'
                            : 'bg-white/15 text-[#FAF8F5]'
                          : isShipped
                            ? 'bg-[#EEF5F0] text-[#15803D]'
                            : isNext
                              ? 'bg-[#EFF6FF] text-[#1D4ED8]'
                              : 'bg-[#F2EFE9] text-[#57534E]'
                      }`}
                    >
                      {isShipped ? 'Complete' : isNext ? 'Up Next' : 'Planned'}
                    </span>
                  </div>

                  <div
                    className={`mt-3.5 text-[12px] font-medium ${
                      isSelected ? 'text-[#FAF8F5]/65' : 'text-[#8C877E]'
                    }`}
                  >
                    {phase.shortName}
                  </div>
                  <div className="mt-1 text-[15px] leading-[1.3] font-semibold">
                    {phase.title}
                  </div>
                </div>

                {phase.id === 2 && (
                  <div
                    className={`mt-3 pt-2.5 text-[11.5px] font-medium border-t ${
                      isSelected
                        ? 'border-white/15 text-[#93C5FD]'
                        : 'border-[rgba(20,20,19,0.07)] text-[#1D4ED8]'
                    }`}
                  >
                    You are here · v0.2.0
                  </div>
                )}
              </button>
            )
          })}
        </div>

        {/* Selected Phase Editorial Detail View */}
        <div
          data-testid="roadmap-phase-detail"
          className="mt-6 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-white p-7 shadow-[0_20px_54px_rgba(20,20,19,0.05)] sm:p-10"
        >
          <div className="grid gap-10 lg:grid-cols-12">
            <div className="lg:col-span-5">
              <div className="inline-flex items-center gap-2 rounded-full bg-[#F5F2EC] px-3 py-1 text-[12px] font-medium text-[#141413]">
                {phaseIcon(activePhase.id)}
                <span>
                  {activePhase.shortName} · {activePhase.layerName}
                </span>
              </div>

              <h2 className="font-editorial mt-4 text-[30px] leading-[1.12] font-normal text-[#141413] sm:text-[36px]">
                {activePhase.title}
              </h2>
              <p className="mt-3 text-[15.5px] leading-[1.65] text-[#57534E]">
                {activePhase.plainSummary}
              </p>

              <div className="mt-6 border-t border-[rgba(20,20,19,0.08)] pt-4">
                <div className="text-[12px] font-semibold text-[#8C877E]">Core Objective</div>
                <p className="mt-1 text-[14px] leading-[1.55] font-medium text-[#141413]">
                  {activePhase.objective}
                </p>
              </div>

              <div className="mt-4 border-t border-[rgba(20,20,19,0.08)] pt-4">
                <div className="text-[12px] font-semibold text-[#8C877E]">End Outcome</div>
                <p className="mt-1 text-[14px] leading-[1.55] text-[#57534E]">
                  {activePhase.outcome}
                </p>
              </div>
            </div>

            <div className="lg:col-span-7">
              <div className="flex items-center justify-between gap-3 border-b border-[rgba(20,20,19,0.08)] pb-3">
                <span className="text-[14px] font-semibold text-[#141413]">
                  Capabilities &amp; Architecture Deliverables
                </span>
                <span
                  className={`rounded-full px-3 py-1 text-[12px] font-medium ${
                    activePhase.status === 'shipped'
                      ? 'bg-[#EEF5F0] text-[#15803D]'
                      : activePhase.status === 'next'
                        ? 'bg-[#EFF6FF] text-[#1D4ED8]'
                        : 'bg-[#F2EFE9] text-[#57534E]'
                  }`}
                >
                  {activePhase.statusLabel}
                </span>
              </div>

              <ul className="mt-4 divide-y divide-[rgba(20,20,19,0.07)]">
                {activePhase.capabilities.map((cap) => (
                  <li key={cap} className="flex items-start gap-3 py-3.5 text-[14.5px] leading-[1.6] text-[#141413]">
                    <span
                      className={`mt-1.5 h-2 w-2 shrink-0 rounded-full ${
                        activePhase.status === 'shipped'
                          ? 'bg-[#15803D]'
                          : activePhase.status === 'next'
                            ? 'bg-[#1D4ED8]'
                            : 'bg-[#8C877E]'
                      }`}
                    />
                    <span>{cap}</span>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      </section>

      {/* Architecture & Cross-Platform Track */}
      <section className="mt-14 grid gap-6 md:grid-cols-2">
        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-7">
          <div className="flex items-center gap-2.5 text-[#141413]">
            <Cpu className="h-5 w-5 text-[#1D4ED8]" />
            <h3 className="text-[18px] font-semibold">How all 5 phases fit together</h3>
          </div>
          <p className="mt-2.5 text-[14.5px] leading-[1.65] text-[#57534E]">
            Every file flows locally through one quiet pipeline:{' '}
            <strong className="font-medium text-[#141413]">Local Files</strong> →{' '}
            <strong className="font-medium text-[#141413]">OCR &amp; Text Layer</strong> →{' '}
            <strong className="font-medium text-[#141413]">Voice &amp; Meaning Index</strong> →{' '}
            <strong className="font-medium text-[#141413]">Your Intent</strong> (Attach cleanly,
            Transform in place, or Summarize offline).
          </p>
        </div>

        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-[#F4F0E8] p-7">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5 text-[#141413]">
              <Laptop className="h-5 w-5 text-[#141413]" />
              <h3 className="text-[18px] font-semibold">Windows &amp; Linux Expansion</h3>
            </div>
            <span className="rounded-full bg-white px-2.5 py-0.5 text-[11.5px] font-medium text-[#57534E]">
              In Planning
            </span>
          </div>
          <p className="mt-2.5 text-[14.5px] leading-[1.65] text-[#57534E]">
            The core Rust engine (<code className="font-mono text-[12.5px]">filo-core</code>) is
            already cross-platform. Next, we bring full Phase 1 &amp; 2 parity to Windows using
            WinRT OCR, WASAPI voice capture, and native OLE drag-out—keeping the same under-200 MB
            speed &amp; RAM budget.
          </p>
          <button
            type="button"
            onClick={onGoHomeDownload}
            className="mt-4 inline-flex items-center gap-1.5 text-[13.5px] font-semibold text-[#1D4ED8] hover:underline"
          >
            Try macOS v0.2.0 today <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </section>
    </main>
  )
}
