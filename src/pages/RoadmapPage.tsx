import { useState } from 'react'
import {
  ArrowRight,
  CheckCircle2,
  ClipboardCheck,
  Clock,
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
  badge: string
  status: PhaseStatus
  statusLabel: string
  summary: string
  goal: string
  capabilities: string[]
  outcome: string
}

const ROADMAP_PHASES: RoadmapPhase[] = [
  {
    id: 1,
    shortName: 'Phase 1',
    title: 'Read Every File',
    badge: 'Foundation',
    status: 'shipped',
    statusLabel: 'Complete',
    summary:
      'Turn screenshots, receipts, scanned pages, spreadsheets, and documents into searchable text right on your computer.',
    goal: 'Make what is inside your files just as findable as their names.',
    capabilities: [
      'Reads text inside screenshots, photos of receipts, and scanned documents privately on your device.',
      'Extracts text from documents, notes, spreadsheets, and reports without altering a single original file.',
      'Watches your folders quietly in the background so new downloads become findable within seconds.',
      'Keeps everything organized on your computer for instant lookup later.',
    ],
    outcome: 'Gives Filo a complete, private memory of your files without ever uploading them.',
  },
  {
    id: 2,
    shortName: 'Phase 2',
    title: 'Search by Voice & Meaning',
    badge: 'Complete',
    status: 'shipped',
    statusLabel: 'Complete',
    summary:
      'Find the exact file in a split second by typing, speaking naturally, or describing what you remember.',
    goal: 'Beat digging through folders or trying to remember exact filenames.',
    capabilities: [
      'Finds exact filenames, typos, and single numbers hidden inside large spreadsheets in under 1 ms.',
      'Select single files or build a multi-file batch across different searches, then drag or copy them together.',
      'Understands everyday questions like "invoice from last Tuesday" or "screenshots from yesterday" offline—even in noisy rooms.',
      'Lets you choose Manual Folders or opt-in Full System Access, and exposes 7 read-only tools over Local MCP.',
    ],
    outcome: 'Locate and drop the right file into your work in under three seconds.',
  },
  {
    id: 3,
    shortName: 'Phase 3',
    title: 'Direct App Handoff',
    badge: 'Complete',
    status: 'shipped',
    statusLabel: 'Complete',
    summary:
      'Skip digging through upload popups by pasting or dropping chosen files straight into any app or browser.',
    goal: 'Remove the last bit of friction when attaching or uploading files.',
    capabilities: [
      'Press a quick shortcut to copy or auto-paste one or multiple files straight into emails and team chats.',
      'Spots open upload dialogs automatically and inserts your picked files—even when chosen from different folders.',
      'Includes an optional Chrome & Edge helper to attach files straight into stubborn web upload forms.',
    ],
    outcome: 'Seamless file delivery from your desk straight into any web form or app.',
  },
  {
    id: 4,
    shortName: 'Phase 4',
    title: 'Quick In-Place Actions & Safe Context',
    badge: 'You are here',
    status: 'shipped',
    statusLabel: 'Complete · Live Today',
    summary:
      'Convert formats, slice matching spreadsheet rows, pin personal voice aliases, and protect sensitive folders—right inside Fi/o without touching originals.',
    goal: 'Prepare the exact file you need safely in one calm keystroke.',
    capabilities: [
      'One-keystroke Confirm & Insert shows a clean preview card (filename, size, modified date, page count, dimensions, and matching excerpt) with instant Copy Full Text and a keyboard-navigable action palette.',
      'Speak, type natural commands ("find my resume convert pdf to docx"), or drop fast slash shortcuts (/pdf, /docx, /txt, /webp, /nobg, /split) and press Run & Copy to convert and paste in one move.',
      'Full local manipulation suite without editing originals: PDF ↔ Word/Text/PNG, All Pages → PNG (.zip), Split/Merge PDFs, Spreadsheets → Filtered CSV or PDF Table, Images/Receipts → Multi-Page PDF + Resize/WebP/Background Strip, Batch Prefix Rename, and ZIP bundles.',
      'Pin personal voice aliases ("my PAN card", "Q4 deck"), rank files automatically by the open app (Cursor vs Slack/Gmail), and keep password vaults, SSH keys & credentials hidden via Sensitive-File Guardrail.',
      'Studio v0.5 upgrades: Parakeet-only whisper enhancement, real local AI background cutouts, lossless PDF shrinking, clean 4-step Setup, and macOS + Windows 10/11 parity.',
    ],
    outcome: 'Find, verify, transform safely, and drop the right file into your workflow without opening heavy editors.',
  },
  {
    id: 5,
    shortName: 'Phase 5',
    title: 'Private File Answers',
    badge: 'Vision',
    status: 'planned',
    statusLabel: 'Planned',
    summary:
      'Ask a question about a long contract or pull key takeaways from a document—completely offline.',
    goal: 'Give you instant understanding without sharing private documents online.',
    capabilities: [
      'Summarize long documents and surface key dates or action items in seconds.',
      'Answer quick questions from your own files by voice or text.',
      'Put clean, ready-to-paste answers straight onto your clipboard without opening heavy editors.',
    ],
    outcome: 'A private assistant that reads, finds, hands off, transforms, and summarizes your files locally.',
  },
]

function phaseIcon(id: number, className = 'h-4 w-4') {
  switch (id) {
    case 1:
      return <ScanText className={className} />
    case 2:
      return <FileSearch className={className} />
    case 3:
      return <ClipboardCheck className={className} />
    case 4:
      return <Wrench className={className} />
    default:
      return <Sparkles className={className} />
  }
}

export default function RoadmapPage({
  onGoHomeDownload,
}: {
  onGoHomeDownload: () => void
}) {
  const [selectedPhaseId, setSelectedPhaseId] = useState<number>(4)
  const activePhase = ROADMAP_PHASES.find((p) => p.id === selectedPhaseId) ?? ROADMAP_PHASES[3]

  const phase1 = ROADMAP_PHASES[0]
  const phase2 = ROADMAP_PHASES[1]
  const branches = ROADMAP_PHASES.slice(2)

  return (
    <main
      data-testid="roadmap-page"
      className="mx-auto w-full max-w-[1160px] flex-1 px-4 pt-9 pb-20 sm:px-8 sm:pt-14 sm:pb-28 lg:px-10"
    >
      {/* Editorial Header */}
      <div className="max-w-[700px]">
        <h1 className="font-editorial text-[34px] leading-[1.08] font-normal tracking-[-0.025em] text-[#141413] sm:text-[48px] md:text-[58px]">
          Where Fi/o stands today,{' '}
          <em className="italic text-[#1D4ED8]">and what comes next.</em>
        </h1>
        <p className="font-narrative mt-4 text-[15.5px] leading-[1.6] text-[#57534E] sm:text-[16.5px]">
          Click any step in the flowchart below to see what Filo can do now and what we are building next.
        </p>

        <div className="mt-7 flex flex-wrap items-center gap-x-6 gap-y-2 border-y border-[rgba(20,20,19,0.08)] py-3.5 text-[13.5px]">
          <div className="flex items-center gap-2 font-medium text-[#15803D]">
            <CheckCircle2 className="h-4 w-4" />
            <span>4 of 5 phases shipped</span>
          </div>
          <div className="flex items-center gap-2 font-medium text-[#1D4ED8]">
            <ArrowRight className="h-4 w-4" />
            <span>Live now: Phase 4 · Actions, Aliases &amp; Guardrails</span>
          </div>
          <div className="flex items-center gap-2 text-[#57534E]">
            <Clock className="h-4 w-4 text-[#8C877E]" />
            <span>Up next: Private File Answers (Phase 5)</span>
          </div>
        </div>
      </div>

      {/* Creative Animated Flowchart */}
      <section aria-label="Roadmap flowchart" className="mt-12">
        <div className="relative flex flex-col items-center">
          {/* Row 1: Phase 1 (Foundation) */}
          <div className="w-full max-w-[380px]">
            <FlowNode
              phase={phase1}
              isSelected={activePhase.id === phase1.id}
              onSelect={() => setSelectedPhaseId(phase1.id)}
            />
          </div>

          {/* Animated vertical connector: Phase 1 -> Phase 2 */}
          <svg
            aria-hidden="true"
            viewBox="0 0 40 52"
            className="h-[52px] w-10 overflow-visible"
          >
            <line
              x1="20"
              y1="0"
              x2="20"
              y2="46"
              stroke="#15803D"
              strokeWidth="2"
              strokeOpacity="0.28"
            />
            <line
              x1="20"
              y1="0"
              x2="20"
              y2="46"
              stroke="#15803D"
              strokeWidth="2"
              className="filo-flow-line"
            />
            <polygon points="15,43 25,43 20,51" fill="#15803D" />
          </svg>

          {/* Row 2: Phase 2 (Active Hub) */}
          <div className="w-full max-w-[420px]">
            <FlowNode
              phase={phase2}
              isSelected={activePhase.id === phase2.id}
              isHub
              onSelect={() => setSelectedPhaseId(phase2.id)}
            />
          </div>

          {/* Animated branching connector: Phase 2 -> Phases 3, 4, 5 */}
          <svg
            aria-hidden="true"
            viewBox="0 0 900 76"
            className="hidden h-[76px] w-full max-w-[960px] overflow-visible md:block"
            preserveAspectRatio="none"
          >
            {/* Base soft rails */}
            <path
              d="M450 0 V28 C450 44 150 32 150 66"
              fill="none"
              stroke="#1D4ED8"
              strokeWidth="2"
              strokeOpacity="0.2"
            />
            <path
              d="M450 0 V66"
              fill="none"
              stroke="#141413"
              strokeWidth="2"
              strokeOpacity="0.14"
            />
            <path
              d="M450 0 V28 C450 44 750 32 750 66"
              fill="none"
              stroke="#141413"
              strokeWidth="2"
              strokeOpacity="0.14"
            />

            {/* Animated flowing dashes */}
            <path
              d="M450 0 V28 C450 44 150 32 150 66"
              fill="none"
              stroke="#1D4ED8"
              strokeWidth="2"
              className="filo-flow-line"
            />
            <path
              d="M450 0 V66"
              fill="none"
              stroke="#57534E"
              strokeWidth="2"
              strokeOpacity="0.55"
              className="filo-flow-line"
            />
            <path
              d="M450 0 V28 C450 44 750 32 750 66"
              fill="none"
              stroke="#57534E"
              strokeWidth="2"
              strokeOpacity="0.55"
              className="filo-flow-line"
            />

            {/* Branch arrows */}
            <polygon points="145,63 155,63 150,72" fill="#1D4ED8" />
            <polygon points="445,63 455,63 450,72" fill="#57534E" />
            <polygon points="745,63 755,63 750,72" fill="#57534E" />
          </svg>

          {/* Compact mobile vertical connector */}
          <svg
            aria-hidden="true"
            viewBox="0 0 40 36"
            className="h-[36px] w-10 overflow-visible md:hidden"
          >
            <line
              x1="20"
              y1="0"
              x2="20"
              y2="30"
              stroke="#1D4ED8"
              strokeWidth="2"
              className="filo-flow-line"
            />
            <polygon points="15,27 25,27 20,35" fill="#1D4ED8" />
          </svg>

          {/* Row 3: 3 Parallel Branches (Phases 3, 4, 5) */}
          <div className="grid w-full gap-4 md:grid-cols-3 md:gap-5">
            {branches.map((phase) => (
              <FlowNode
                key={phase.id}
                phase={phase}
                isSelected={activePhase.id === phase.id}
                onSelect={() => setSelectedPhaseId(phase.id)}
              />
            ))}
          </div>
        </div>

        {/* Selected Phase Capability Detail Panel */}
        <div
          key={activePhase.id}
          data-testid="roadmap-phase-detail"
          className="filo-phase-enter mt-8 rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-5 shadow-[0_20px_54px_rgba(20,20,19,0.05)] sm:mt-10 sm:rounded-[22px] sm:p-10"
        >
          <div className="grid gap-7 sm:gap-9 lg:grid-cols-12">
            <div className="min-w-0 lg:col-span-5">
              <div className="inline-flex items-center gap-2 rounded-full bg-[#F5F2EC] px-3 py-1 text-[12px] font-medium text-[#141413]">
                {phaseIcon(activePhase.id, 'h-3.5 w-3.5')}
                <span>
                  {activePhase.shortName} · {activePhase.badge}
                </span>
              </div>

              <h2 className="font-editorial mt-4 text-[30px] leading-[1.12] font-normal text-[#141413] sm:text-[36px]">
                {activePhase.title}
              </h2>
              <p className="mt-3 text-[15.5px] leading-[1.65] text-[#57534E]">
                {activePhase.summary}
              </p>

              <div className="mt-6 border-t border-[rgba(20,20,19,0.08)] pt-4">
                <div className="text-[12px] font-semibold text-[#8C877E]">What this unlocks</div>
                <p className="mt-1 text-[14.5px] leading-[1.55] font-medium text-[#141413]">
                  {activePhase.outcome}
                </p>
              </div>
            </div>

            <div className="min-w-0 lg:col-span-7">
              <div className="flex items-center justify-between gap-3 border-b border-[rgba(20,20,19,0.08)] pb-3">
                <span className="text-[14px] font-semibold text-[#141413]">
                  Key Capabilities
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

              <ul className="mt-3 divide-y divide-[rgba(20,20,19,0.07)]">
                {activePhase.capabilities.map((cap) => (
                  <li
                    key={cap}
                    className="flex items-start gap-3 py-3.5 text-[14.5px] leading-[1.6] text-[#141413]"
                  >
                    <span
                      className={`mt-2 h-2 w-2 shrink-0 rounded-full ${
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

      {/* Plain-English Cross-Platform Note */}
      <section className="mt-12 flex flex-wrap items-center justify-between gap-6 rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-[#F4F0E8] px-7 py-6">
        <div className="max-w-[680px]">
          <div className="flex items-center gap-2 text-[#141413]">
            <Laptop className="h-4.5 w-4.5" />
            <h3 className="text-[17px] font-semibold">Built for macOS, Windows &amp; Linux</h3>
          </div>
          <p className="mt-1.5 text-[14.5px] leading-[1.6] text-[#57534E]">
            Every computer gets the same fast, private search engine—reading documents, screenshots,
            and spreadsheets locally without ever touching the cloud.
          </p>
        </div>
        <button
          type="button"
          onClick={onGoHomeDownload}
          className="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-[#141413] px-5 py-2.5 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#141413]/88"
        >
          Try on macOS <ArrowRight className="h-3.5 w-3.5" />
        </button>
      </section>
    </main>
  )
}

function FlowNode({
  phase,
  isSelected,
  isHub = false,
  onSelect,
}: {
  phase: RoadmapPhase
  isSelected: boolean
  isHub?: boolean
  onSelect: () => void
}) {
  const isShipped = phase.status === 'shipped'
  const isNext = phase.status === 'next'

  return (
    <button
      type="button"
      data-testid={`roadmap-step-${phase.id}`}
      onClick={onSelect}
      className={`group flex w-full flex-col rounded-[18px] border p-5 text-left transition-all duration-200 hover:-translate-y-0.5 ${
        isSelected
          ? isHub
            ? 'filo-node-active border-[#141413] bg-[#141413] text-[#FAF8F5]'
            : 'border-[#141413] bg-[#141413] text-[#FAF8F5] shadow-[0_18px_40px_rgba(20,20,19,0.16)]'
          : isHub
            ? 'border-[#1D4ED8]/35 bg-white text-[#141413] shadow-[0_12px_32px_rgba(29,78,216,0.08)] hover:border-[#1D4ED8]'
            : 'border-[rgba(20,20,19,0.09)] bg-white text-[#141413] shadow-[0_8px_24px_rgba(20,20,19,0.03)] hover:border-[rgba(20,20,19,0.26)]'
      }`}
    >
      <div className="flex items-center justify-between gap-3">
        <span
          className={`inline-flex h-8 w-8 items-center justify-center rounded-full transition-transform duration-200 group-hover:scale-105 ${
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
          className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11.5px] font-medium ${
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
          {phase.id === 4 && (
            <span className="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-current" />
          )}
          {isShipped ? 'Complete' : isNext ? 'Up Next' : 'Planned'}
        </span>
      </div>

      <div
        className={`mt-3.5 text-[12px] font-medium ${
          isSelected ? 'text-[#FAF8F5]/65' : 'text-[#8C877E]'
        }`}
      >
        {phase.shortName}
        {phase.id === 4 ? ' · You are here' : ''}
      </div>
      <div className="mt-1 text-[17px] leading-[1.25] font-semibold">{phase.title}</div>
      <p
        className={`mt-1.5 line-clamp-2 text-[13.5px] leading-[1.5] ${
          isSelected ? 'text-[#FAF8F5]/75' : 'text-[#57534E]'
        }`}
      >
        {phase.goal}
      </p>
    </button>
  )
}
