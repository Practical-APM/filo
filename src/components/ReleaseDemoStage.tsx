import { useEffect, useState } from 'react'
import {
  ArrowRight,
  BatteryCharging,
  Check,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  Lock,
  Mail,
  Mic,
  Pause,
  Play,
  RotateCcw,
  ScanText,
  Search,
  ShieldCheck,
  Sparkles,
  Terminal,
  UploadCloud,
  VideoOff,
} from 'lucide-react'

export type ReleaseDemoId =
  | 'v0.4.4'
  | 'v0.4.3'
  | 'v0.4.1'
  | 'v0.4.0'
  | 'v0.3.6'
  | 'v0.3.2'
  | 'v0.3.1'
  | 'v0.3.0'
  | 'v0.2.5'
  | 'v0.2.0'
  | 'v0.1.5'
  | 'v0.1.0'

interface ReleaseSceneTab {
  label: string
  caption: string
}

const DEMO_TABS: Record<ReleaseDemoId, ReleaseSceneTab[]> = {
  'v0.4.4': [
    {
      label: 'Isolated Batch',
      caption: 'Staging 2 files from Downloads creates an isolated mini-folder—surrounding files and cloud-only stubs stay untouched.',
    },
    {
      label: '25p PDF & Word',
      caption: 'PDF compression preserves every page past page 20, keeps accents readable, and stops repeated paragraphs.',
    },
    {
      label: 'Vault & Clipboard',
      caption: 'Password managers stay skipped automatically, local AI connections lock with a secret key, and screenshots auto-clean.',
    },
  ],
  'v0.4.3': [
    {
      label: 'Hey Fi/o + Mail',
      caption: 'Say “Hey Fi/o” hands-free while reading an email—Fi/o sees the active subject without any typing.',
    },
    {
      label: 'Say “paste it”',
      caption: 'A preview waits for your verbal confirmation before attaching, and pauses if you switch windows mid-sentence.',
    },
    {
      label: 'Call & Battery Shield',
      caption: 'Automatically steps back during Zoom calls, low battery, or tinny Bluetooth headsets—with Windows icon & setup parity.',
    },
  ],
  'v0.4.1': [
    {
      label: '3s Corner Pill',
      caption: 'Fresh screenshots slide into a quiet 3-second corner pill with Shrink, PDF, and Grab buttons ready.',
    },
    {
      label: 'Fix & ⌥1/2/3',
      caption: 'Change your mind mid-sentence (“resume wait no cover letter”) and trigger per-file prep shortcuts with Option+1/2/3.',
    },
    {
      label: 'Cursor @path',
      caption: 'Inside Cursor or Terminal, pressing Enter drops clean project-relative @paths while ⌘↵ still copies the file.',
    },
  ],
  'v0.4.0': [
    {
      label: '⌘K Actions Menu',
      caption: 'Convert PDFs to Word, strip photo backgrounds, or merge receipts into one PDF right inside Fi/o.',
    },
    {
      label: 'Voice Nicknames',
      caption: 'Pin everyday names like “my PAN card” so saying it once always jumps that file straight to #1.',
    },
    {
      label: 'Sensitive Guardrail',
      caption: 'Passwords, private keys, and custom blocked words stay hidden across search and AI tools automatically.',
    },
  ],
  'v0.3.6': [
    {
      label: '⌘⇧C Copy Row',
      caption: 'Pull a single invoice line straight from a workbook into chat without dragging the whole spreadsheet.',
    },
    {
      label: '⌘O Show in Folder',
      caption: 'Jump straight to any file inside Finder or Explorer on a single keystroke while staying read-only.',
    },
    {
      label: 'Calm Controls',
      caption: 'Everyday voice toggles sit cleanly at top while advanced tuning stays neatly collapsed below.',
    },
  ],
  'v0.3.2': [
    {
      label: '15s Fix-It Card',
      caption: 'Pick a plain-English symptom card instead of filing technical bug reports.',
    },
    {
      label: 'Zero-File Receipt',
      caption: 'Inspect every sent line beforehand: zero filenames, paths, queries, or audio ever leave.',
    },
    {
      label: 'Scoped AI Folders',
      caption: 'Check exactly which folders Claude or Cursor can browse in Command Center → MCP.',
    },
  ],
  'v0.3.1': [
    {
      label: 'Stay-Active Mic',
      caption: 'Onboarding Test Mic listens cleanly until you stop, and Esc cancels listening immediately.',
    },
    {
      label: 'Open Tab Upload',
      caption: 'Chrome & Edge extension injects staged files directly into already-open web upload boxes.',
    },
    {
      label: 'Open Rig Proof',
      caption: 'Run the local suite to export .json/.csv/.md speed reports and drop them onto /performance.',
    },
  ],
  'v0.3.0': [
    {
      label: 'Multi-Folder Stage',
      caption: 'Checkmark PDFs and spreadsheets from different folders into one drag-or-paste tray.',
    },
    {
      label: 'Direct Upload Drop',
      caption: 'Press ⌘↵ to hand off your staged files straight into open upload zones.',
    },
    {
      label: 'Claude/Cursor Bridge',
      caption: 'Local AI tools read exact spreadsheet rows offline in sub-millisecond time.',
    },
  ],
  'v0.2.5': [
    {
      label: 'Folder Choice',
      caption: 'Start with specific folders or Full Access—Apple Music and Photos are never touched.',
    },
    {
      label: 'Cross-Folder Picks',
      caption: 'Keep checkmarks alive across separate queries to build a multi-file batch.',
    },
    {
      label: 'Honest Empty State',
      caption: 'Shows an explicit empty state when nothing matches instead of guessing.',
    },
  ],
  'v0.2.0': [
    {
      label: 'Wide-Band Mic',
      caption: 'Skips muffled Bluetooth headsets automatically and isolates your voice from café chatter.',
    },
    {
      label: 'Offline Speech',
      caption: 'Converts natural voice queries cleanly on-device—even with Apple Dictation turned off.',
    },
    {
      label: '0.13s Meaning Rank',
      caption: 'Understands phrases like “last Excel file I edited” while staying under 70 MB idle.',
    },
  ],
  'v0.1.5': [
    {
      label: 'Camera Filenames',
      caption: 'Unhelpful names like IMG_4821.png give zero clue what receipt is inside.',
    },
    {
      label: 'Built-In OCR Scan',
      caption: 'On-device Vision OCR indexes store names, amounts, and invoice codes quietly.',
    },
    {
      label: 'Find Any Scan',
      caption: 'Search printed words inside receipts or scanned contracts like plain text.',
    },
  ],
  'v0.1.0': [
    {
      label: 'Instant Wake',
      caption: 'Press Option+Space over any open app to wake the floating search bar in milliseconds.',
    },
    {
      label: '60k Cell Search',
      caption: 'Jump straight to invoice #8849 inside Sheet1 Row 412 in 0.31 ms.',
    },
    {
      label: '1-Click Drop',
      caption: 'Drag any result straight out on first click—Fi/o vanishes right behind your cursor.',
    },
  ],
}

export function ReleaseDemoStage({ releaseId }: { releaseId: ReleaseDemoId }) {
  const tabs = DEMO_TABS[releaseId]
  const [stepIdx, setStepIdx] = useState(0)
  const [playing, setPlaying] = useState(true)

  useEffect(() => {
    setStepIdx(0)
  }, [releaseId])

  useEffect(() => {
    if (!playing) return
    const timer = window.setInterval(() => {
      setStepIdx((prev) => (prev + 1) % tabs.length)
    }, 3400)
    return () => window.clearInterval(timer)
  }, [playing, tabs.length])

  const activeTab = tabs[stepIdx] ?? tabs[0]

  return (
    <div
      data-testid={`release-demo-${releaseId}`}
      className="overflow-hidden rounded-[20px] border border-[rgba(20,20,19,0.12)] bg-[#F2EFE9] text-[#141413] shadow-[0_22px_54px_rgba(20,20,19,0.09)]"
    >
      {/* Realistic Desktop Window Chrome */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] px-4 py-2.5">
        <div className="flex items-center gap-2.5">
          <div className="flex items-center gap-1.5" aria-hidden="true">
            <span className="h-2.5 w-2.5 rounded-full bg-[#FF5F57]" />
            <span className="h-2.5 w-2.5 rounded-full bg-[#FEBC2E]" />
            <span className="h-2.5 w-2.5 rounded-full bg-[#28C840]" />
          </div>
          <span className="font-mono text-[11px] font-medium text-[#57534E]">
            Fi/o {releaseId} · Interactive Demo
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            aria-label={playing ? 'Pause prototype animation' : 'Play prototype animation'}
            onClick={() => setPlaying((p) => !p)}
            className="inline-flex h-7 items-center gap-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-2.5 text-[11px] font-medium text-[#141413] transition hover:bg-[#FAF8F5]"
          >
            {playing ? <Pause className="h-3 w-3 text-[#1D4ED8]" /> : <Play className="h-3 w-3 text-[#1D4ED8]" />}
            <span>{playing ? 'Pause' : 'Play'}</span>
          </button>
          <button
            type="button"
            aria-label="Replay prototype from step 1"
            onClick={() => {
              setStepIdx(0)
              setPlaying(true)
            }}
            className="inline-flex h-7 w-7 items-center justify-center rounded-full border border-[rgba(20,20,19,0.12)] bg-white text-[#57534E] transition hover:text-[#141413]"
          >
            <RotateCcw className="h-3 w-3" />
          </button>
        </div>
      </div>

      {/* Live Realistic Desktop Canvas */}
      <div className="relative min-h-[272px] bg-gradient-to-br from-[#EAE6DC] via-[#E3DEC9] to-[#D8D2C5] p-3.5 sm:min-h-[288px] sm:p-5">
        {releaseId === 'v0.4.4' && <DemoV044 step={stepIdx} />}
        {releaseId === 'v0.4.3' && <DemoV043 step={stepIdx} />}
        {releaseId === 'v0.4.1' && <DemoV041 step={stepIdx} />}
        {releaseId === 'v0.4.0' && <DemoV040 step={stepIdx} />}
        {releaseId === 'v0.3.6' && <DemoV036 step={stepIdx} />}
        {releaseId === 'v0.3.2' && <DemoV032 step={stepIdx} />}
        {releaseId === 'v0.3.1' && <DemoV031 step={stepIdx} />}
        {releaseId === 'v0.3.0' && <DemoV030 step={stepIdx} />}
        {releaseId === 'v0.2.5' && <DemoV025 step={stepIdx} />}
        {releaseId === 'v0.2.0' && <DemoV020 step={stepIdx} />}
        {releaseId === 'v0.1.5' && <DemoV015 step={stepIdx} />}
        {releaseId === 'v0.1.0' && <DemoV010 step={stepIdx} />}
      </div>

      {/* Clean Scene Switcher Bar */}
      <div className="border-t border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] px-4 py-3">
        <div className="inline-flex flex-wrap gap-1 rounded-[12px] bg-[#EFECE4] p-1">
          {tabs.map((tab, idx) => {
            const active = idx === stepIdx
            return (
              <button
                key={tab.label}
                type="button"
                onClick={() => {
                  setStepIdx(idx)
                  setPlaying(false)
                }}
                className={`rounded-[9px] px-2.5 py-1 text-[11.5px] font-medium transition ${
                  active
                    ? 'bg-white text-[#141413] shadow-xs'
                    : 'text-[#57534E] hover:text-[#141413]'
                }`}
              >
                {tab.label}
              </button>
            )
          })}
        </div>
        <p className="mt-2.5 text-[12.5px] leading-[1.5] text-[#57534E]">{activeTab.caption}</p>
      </div>
    </div>
  )
}

function DemoV044({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="grid gap-3 sm:grid-cols-12">
        {/* Source Finder Folder */}
        <div className="rounded-[12px] border border-black/10 bg-white p-3 shadow-sm sm:col-span-7">
          <div className="flex items-center justify-between border-b border-black/8 pb-2 text-[11px] font-semibold">
            <span className="flex items-center gap-1.5">
              <FolderOpen className="h-3.5 w-3.5 text-[#1D4ED8]" /> ~/Downloads (22 files)
            </span>
            <span className="font-mono text-[10px] text-[#8C877E]">Finder</span>
          </div>
          <div className="mt-2 space-y-1.5 text-[11px]">
            <div className="flex items-center justify-between rounded-md bg-[#EFF6FF] px-2 py-1 font-medium text-[#1D4ED8]">
              <span>✓ Contract_2026.pdf</span>
              <span className="font-mono text-[9.5px]">Staged</span>
            </div>
            <div className="flex items-center justify-between rounded-md bg-[#EFF6FF] px-2 py-1 font-medium text-[#1D4ED8]">
              <span>✓ Tax_Return.pdf</span>
              <span className="font-mono text-[9.5px]">Staged</span>
            </div>
            <div className="flex items-center justify-between rounded-md bg-[#FAF8F5] px-2 py-1 text-[#8C877E]">
              <span>Passport_Scan.png</span>
              <span className="font-mono text-[9.5px]">Left behind</span>
            </div>
            <div className="flex items-center justify-between rounded-md bg-[#FAF8F5] px-2 py-1 text-[#8C877E]">
              <span>Q4_Archive.icloud</span>
              <span className="font-mono text-[9.5px]">Cloud skipped</span>
            </div>
          </div>
        </div>
        {/* Isolated Target Drop */}
        <div className="flex flex-col justify-between rounded-[12px] border border-[#15803D]/30 bg-[#EEF5F0] p-3 shadow-sm sm:col-span-5">
          <div>
            <div className="text-[11px] font-semibold text-[#15803D]">Isolated Upload Box</div>
            <div className="mt-2 space-y-1.5 text-[11px]">
              <div className="rounded-md bg-white px-2.5 py-1.5 font-medium shadow-xs">Contract_2026.pdf</div>
              <div className="rounded-md bg-white px-2.5 py-1.5 font-medium shadow-xs">Tax_Return.pdf</div>
            </div>
          </div>
          <div className="mt-3 rounded-md bg-white/80 px-2.5 py-1.5 font-mono text-[10px] text-[#15803D]">
            0 sibling files exposed ✓
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md">
        <div className="flex items-center justify-between border-b border-black/8 pb-2">
          <div className="flex items-center gap-2 text-[12px] font-semibold">
            <FileText className="h-4 w-4 text-[#1D4ED8]" />
            <span>Vendor_MSA_Long.pdf · 25 Pages</span>
          </div>
          <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 font-mono text-[10.5px] font-semibold text-[#15803D]">
            8.4 MB → 1.9 MB
          </span>
        </div>
        <div className="mt-3 grid grid-cols-5 gap-2 text-center font-mono text-[10px]">
          {[
            { page: 'p. 1–10', ok: true },
            { page: 'p. 11–20', ok: true },
            { page: 'p. 21', ok: true },
            { page: 'p. 24', ok: true },
            { page: 'p. 25 ✓', ok: true },
          ].map((slot) => (
            <div
              key={slot.page}
              className="flex h-16 flex-col items-center justify-center rounded-lg border border-[#15803D]/30 bg-[#EEF5F0]/70 font-semibold text-[#15803D]"
            >
              <span>{slot.page}</span>
              <span className="mt-1 text-[9px] font-normal">Preserved</span>
            </div>
          ))}
        </div>
        <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-lg bg-[#FAF8F5] px-3 py-2 text-[11px]">
          <span>Word export: “Résumé Café — Clause 4”</span>
          <span className="font-mono text-[#1D4ED8]">0 repeated lines · Accents crisp ✓</span>
        </div>
      </div>
    )
  }

  return (
    <div className="space-y-2.5">
      <div className="flex items-center justify-between rounded-[12px] border border-black/10 bg-white px-3.5 py-2.5 shadow-sm">
        <div className="flex items-center gap-2.5 text-[12px]">
          <Lock className="h-4 w-4 text-[#15803D]" />
          <div>
            <div className="font-semibold">Local AI Bridge Token</div>
            <div className="font-mono text-[10.5px] text-[#57534E]">Authorization: Bearer filo_*** · Origin locked</div>
          </div>
        </div>
        <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 text-[10.5px] font-semibold text-[#15803D]">
          Verified
        </span>
      </div>
      <div className="grid grid-cols-2 gap-2.5 text-[11.5px]">
        <div className="rounded-[12px] border border-black/10 bg-white p-3 shadow-sm">
          <div className="font-semibold text-[#B45309]">1Password / Private Tab</div>
          <div className="mt-1 text-[#57534E]">Clipboard skipped automatically</div>
        </div>
        <div className="rounded-[12px] border border-black/10 bg-white p-3 shadow-sm">
          <div className="font-semibold text-[#1D4ED8]">Clipboard Capture</div>
          <div className="mt-1 text-[#57534E]">Opt-in · auto-cleans in 24h</div>
        </div>
      </div>
    </div>
  )
}

function DemoV043({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="relative rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md">
        <div className="flex items-center justify-between border-b border-black/8 pb-2 text-[11.5px]">
          <span className="flex items-center gap-1.5 font-semibold">
            <Mail className="h-3.5 w-3.5 text-[#1D4ED8]" /> Mail — Re: Horizon Vendor Renewal
          </span>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[10.5px] font-medium text-white">
            <Mic className="h-3 w-3 animate-pulse" /> “Hey Fi/o…”
          </span>
        </div>
        <div className="mt-3 rounded-[10px] border border-[#1D4ED8]/25 bg-[#FAF8F5] p-2.5">
          <div className="text-[10.5px] font-medium text-[#1D4ED8]">
            Screen Context (Beta): Matched subject “Horizon Vendor Renewal”
          </div>
          <div className="mt-1.5 flex items-center justify-between rounded-lg bg-white px-3 py-2 shadow-xs">
            <span className="text-[12px] font-semibold">Signed_Vendor_Agreement_2026.pdf</span>
            <span className="rounded bg-[#EEF5F0] px-2 py-0.5 font-mono text-[10px] text-[#15803D]">#1 Match</span>
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md">
        <div className="flex items-center justify-between border-b border-black/8 pb-2 text-[12px] font-semibold">
          <span>Preview Guardrail · Active Window Locked</span>
          <span className="rounded-full bg-[#EFF6FF] px-2.5 py-0.5 text-[10.5px] text-[#1D4ED8]">
            Target: Chrome Mail
          </span>
        </div>
        <div className="mt-3 flex items-center justify-between rounded-[10px] border border-[#15803D]/30 bg-[#EEF5F0] px-3.5 py-3">
          <div>
            <div className="text-[12.5px] font-semibold">Spoken: “paste it” ✓</div>
            <div className="text-[11px] text-[#57534E]">Attached Signed_Vendor_Agreement_2026.pdf</div>
          </div>
          <Check className="h-5 w-5 text-[#15803D]" />
        </div>
      </div>
    )
  }

  return (
    <div className="grid grid-cols-2 gap-2.5 text-[11.5px]">
      <div className="rounded-[12px] border border-[#B45309]/25 bg-white p-3 shadow-sm">
        <div className="flex items-center gap-1.5 font-semibold text-[#B45309]">
          <VideoOff className="h-4 w-4" /> Zoom Call Active
        </div>
        <div className="mt-1.5 text-[#57534E]">Hands-free listener paused automatically so meetings stay uninterrupted.</div>
      </div>
      <div className="rounded-[12px] border border-[#15803D]/25 bg-white p-3 shadow-sm">
        <div className="flex items-center gap-1.5 font-semibold text-[#15803D]">
          <BatteryCharging className="h-4 w-4" /> Battery &amp; Windows Parity
        </div>
        <div className="mt-1.5 text-[#57534E]">Pauses under 20% battery; Windows matches macOS dark Fi/o emblem &amp; setup.</div>
      </div>
    </div>
  )
}

function DemoV041({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="flex flex-col items-end justify-center space-y-3 pt-4">
        <div className="rounded-md bg-[#141413]/10 px-2.5 py-1 font-mono text-[10.5px] text-[#57534E]">
          Desktop Top-Right · 3-Second Corner Drop Pill
        </div>
        <div className="flex w-full items-center justify-between gap-2 rounded-full border border-[#D9D5CE] bg-white px-3.5 py-2.5 shadow-lg">
          <div className="flex items-center gap-2.5 min-w-0">
            <span className="h-2 w-2 rounded-full bg-[#15803D]" />
            <span className="flex h-8 w-7 shrink-0 flex-col justify-between rounded-[4px] border border-black/15 bg-[#FAF8F5] p-0.5 font-mono text-[6px]">
              <span className="font-bold">PNG</span>
              <span>428K</span>
            </span>
            <div className="min-w-0">
              <div className="truncate text-[12px] font-semibold">Screenshot_2026_12_24.png</div>
              <div className="text-[10px] text-[#57534E]">Just landed on Desktop</div>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <span className="rounded-full border border-black/12 px-2.5 py-1 text-[10.5px] font-medium text-[#1D4ED8]">
              PDF
            </span>
            <span className="rounded-full bg-[#141413] px-3 py-1 text-[10.5px] font-medium text-white">
              Grab
            </span>
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-[#FAF8F5] p-3.5 shadow-md">
        <div className="flex items-center gap-2 rounded-lg border border-black/10 bg-white px-3 py-2 text-[12.5px]">
          <Mic className="h-3.5 w-3.5 text-[#1D4ED8]" />
          <span className="text-[#8C877E] line-through">resume wait no</span>
          <span className="font-semibold text-[#141413]">cover letter</span>
        </div>
        <div className="mt-2.5 flex items-center justify-between rounded-lg border border-[#1D4ED8]/25 bg-white px-3 py-2.5">
          <div>
            <div className="text-[12.5px] font-semibold">Sakar_Cover_Letter_2026.pdf</div>
            <div className="font-mono text-[10.5px] text-[#57534E]">Learned #1 pick · Quick prep hotkeys ready</div>
          </div>
          <span className="rounded bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-semibold text-[#15803D]">#1 Match</span>
        </div>
        <div className="mt-2 flex flex-wrap gap-1.5 font-mono text-[10px]">
          <span className="rounded-full border border-black/10 bg-white px-2.5 py-0.5">⌥1 Shrink PDF</span>
          <span className="rounded-full border border-black/10 bg-white px-2.5 py-0.5">⌥2 PNG Pages</span>
          <span className="rounded-full border border-black/10 bg-white px-2.5 py-0.5">⌥3 Save as Word</span>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-white/15 bg-[#18181B] p-4 font-mono text-[11.5px] text-[#E4E4E7] shadow-lg">
      <div className="flex items-center justify-between border-b border-white/10 pb-2 text-[11px] text-[#A1A1AA]">
        <span>Cursor IDE — Chat Composer</span>
        <span className="text-[#86EFAC]">Enter → @filepath · ⌘↵ → Copy file</span>
      </div>
      <div className="mt-3 rounded-lg border border-white/10 bg-[#27272A] px-3 py-2.5">
        Review <span className="rounded bg-[#1D4ED8]/30 px-1.5 py-0.5 text-[#93C5FD]">@src/search/mod.rs</span> for recency ranking edge cases.
      </div>
      <div className="mt-3 flex items-center justify-between text-[10.5px] text-[#A1A1AA]">
        <span>Weekly free allowance meter</span>
        <span className="text-[#86EFAC]">Shareable .filo-aliases team pack</span>
      </div>
    </div>
  )
}

function DemoV040({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-[#FAF8F5] p-3.5 shadow-md">
        <div className="flex items-center justify-between border-b border-black/8 pb-2 text-[12px] font-semibold">
          <span>⌘K Action Drawer · Q4_Vendor_Contract.pdf</span>
          <span className="font-mono text-[10.5px] text-[#15803D]">Originals untouched</span>
        </div>
        <div className="mt-3 grid grid-cols-2 gap-2 text-[11px]">
          <div className="rounded-lg border border-[#1D4ED8] bg-[#EFF6FF] p-2.5 font-medium text-[#1D4ED8]">
            PDF → Word (.docx)
          </div>
          <div className="rounded-lg border border-black/10 bg-white p-2.5 font-medium">
            Combine Photos → PDF
          </div>
          <div className="rounded-lg border border-black/10 bg-white p-2.5 font-medium">
            Remove Image BG
          </div>
          <div className="rounded-lg border border-black/10 bg-white p-2.5 font-medium">
            Slice 50k Excel Rows
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-[#FAF8F5] p-3.5 shadow-md">
        <div className="flex items-center gap-2 rounded-lg border border-black/10 bg-white px-3 py-2 text-[12px]">
          <Mic className="h-3.5 w-3.5 text-[#1D4ED8]" />
          <span className="font-medium">“my PAN card”</span>
        </div>
        <div className="mt-2.5 flex items-center justify-between rounded-lg border border-[#15803D]/30 bg-white px-3 py-2.5">
          <div>
            <div className="text-[12.5px] font-semibold">scan_doc_2024_final.pdf</div>
            <div className="text-[10.5px] text-[#57534E]">Pinned Voice Nickname → Always #1</div>
          </div>
          <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 text-[10px] font-semibold text-[#15803D]">Alias Match</span>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
      <div className="flex items-center gap-2 font-semibold text-[#15803D]">
        <ShieldCheck className="h-4 w-4" /> Automatic Vault &amp; Private Key Guardrail
      </div>
      <div className="mt-3 space-y-1.5 font-mono text-[11px]">
        <div className="flex items-center justify-between rounded-md bg-[#FEF2F2] px-2.5 py-1.5 text-[#B91C1C]">
          <span>~/.ssh/id_ed25519 · passwords_backup.txt</span>
          <span>Blocked</span>
        </div>
        <div className="flex items-center justify-between rounded-md bg-[#EEF5F0] px-2.5 py-1.5 text-[#15803D]">
          <span>~/Documents/Contracts/Agreement.pdf</span>
          <span>Visible</span>
        </div>
      </div>
    </div>
  )
}

function DemoV036({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md">
        <div className="flex items-center justify-between border-b border-black/8 pb-2 text-[11.5px]">
          <span className="flex items-center gap-1.5 font-semibold">
            <FileSpreadsheet className="h-4 w-4 text-[#15803D]" /> Q4_Vendor_Ledger.xlsx · Sheet1
          </span>
          <span className="rounded bg-[#1D4ED8] px-2 py-0.5 font-mono text-[10px] text-white">⌘⇧C Copied Row</span>
        </div>
        <div className="mt-2.5 space-y-1 font-mono text-[10.5px]">
          <div className="grid grid-cols-3 rounded px-2 py-1 text-[#8C877E]">
            <span>Row 411</span>
            <span>#8848</span>
            <span>$4,100</span>
          </div>
          <div className="grid grid-cols-3 rounded border border-[#1D4ED8]/35 bg-[#EFF6FF] px-2 py-1.5 font-semibold text-[#1D4ED8]">
            <span>Row 412</span>
            <span>#8849 ✓</span>
            <span>$14,200</span>
          </div>
          <div className="grid grid-cols-3 rounded px-2 py-1 text-[#8C877E]">
            <span>Row 413</span>
            <span>#8850</span>
            <span>$980</span>
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md">
        <div className="flex items-center justify-between border-b border-black/8 pb-2 text-[11.5px] font-semibold">
          <span>Finder Jump · Documents / Contracts</span>
          <span className="font-mono text-[10.5px] text-[#1D4ED8]">⌘O Revealed</span>
        </div>
        <div className="mt-3 flex items-center justify-between rounded-lg bg-[#EFF6FF] px-3 py-2.5">
          <span className="flex items-center gap-2 text-[12px] font-semibold text-[#1D4ED8]">
            <FolderOpen className="h-4 w-4" /> Signed_Vendor_Agreement_2026.pdf
          </span>
          <span className="text-[10.5px] text-[#15803D]">Read-only ✓</span>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
      <div className="font-semibold">Command Center · Voice &amp; Local AI</div>
      <div className="mt-2.5 space-y-2">
        <div className="flex items-center justify-between rounded-lg bg-[#FAF8F5] px-3 py-2">
          <span>Voice Search &amp; Noise Cleanup</span>
          <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-semibold text-[#15803D]">Up Front</span>
        </div>
        <div className="flex items-center justify-between rounded-lg border border-dashed border-black/15 px-3 py-2 text-[#8C877E]">
          <span>4 Advanced Engine Toggles</span>
          <span>Collapsed cleanly ▾</span>
        </div>
      </div>
    </div>
  )
}

function DemoV032({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11px]">
        <div className="font-semibold text-[12px]">15-Second Fix-It Card</div>
        <div className="mt-2.5 grid grid-cols-2 gap-2">
          <div className="rounded-lg border-2 border-[#1D4ED8] bg-[#EFF6FF] p-2.5 font-medium text-[#1D4ED8]">
            ✓ Voice heard wrong words
          </div>
          <div className="rounded-lg border border-black/10 bg-[#FAF8F5] p-2.5 text-[#57534E]">
            Missed a known file
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-[#141413] p-3.5 font-mono text-[10.5px] text-[#FAF8F5] shadow-md">
        <div className="mb-2 flex items-center justify-between text-[#86EFAC]">
          <span>Privacy Receipt Preview</span>
          <span>0 File Paths Sent</span>
        </div>
        <div className="line-through text-[#8C877E]">filename: Q4_Tax_Secret.pdf</div>
        <div>engine: Offline Voice · os: macOS · wake: 0.4ms</div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
      <div className="font-semibold">MCP Folder Scope Permissions</div>
      <div className="mt-3 flex flex-wrap gap-2 font-mono text-[11px]">
        <span className="rounded-full border border-[#1D4ED8] bg-[#EFF6FF] px-3 py-1 font-medium text-[#1D4ED8]">
          ✓ ~/Documents/Finance
        </span>
        <span className="rounded-full border border-black/12 bg-[#FAF8F5] px-3 py-1 text-[#8C877E]">
          Desktop (Not Shared)
        </span>
      </div>
    </div>
  )
}

function DemoV031({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[12px]">
        <div className="flex items-center justify-between">
          <span className="flex items-center gap-2 font-semibold text-[#1D4ED8]">
            <Mic className="h-4 w-4 animate-pulse" /> Onboarding Test Mic — Active
          </span>
          <span className="rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[10.5px] text-white">Stop</span>
        </div>
        <div className="mt-3 flex items-center justify-between rounded-lg bg-[#FAF8F5] px-3 py-2 text-[11px]">
          <span>Press Esc anytime</span>
          <span className="font-mono text-[#15803D]">Cancels cleanly ✓</span>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
        <div className="flex items-center justify-between border-b border-black/8 pb-2">
          <span className="font-mono text-[#57534E]">portal.acme.io/upload</span>
          <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-semibold text-[#15803D]">Already-open tab</span>
        </div>
        <div className="mt-3 flex items-center justify-between rounded-lg border-2 border-dashed border-[#1D4ED8]/45 bg-[#EFF6FF] p-3">
          <span className="font-medium text-[#1D4ED8]">2 staged files dropped without reload</span>
          <UploadCloud className="h-4 w-4 text-[#1D4ED8]" />
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
      <div className="flex items-center justify-between">
        <span className="font-semibold">Public Rig Benchmark</span>
        <span className="font-mono text-[10.5px] text-[#1D4ED8]">.json / .csv / .md</span>
      </div>
      <div className="mt-3 grid grid-cols-2 gap-2 font-mono">
        <div className="rounded-lg bg-[#FAF8F5] p-2.5">
          <div className="text-[10px] text-[#8C877E]">Exact Search</div>
          <div className="font-semibold text-[#15803D]">0.31 ms p50</div>
        </div>
        <div className="rounded-lg bg-[#FAF8F5] p-2.5">
          <div className="text-[10px] text-[#8C877E]">7 MCP Tools</div>
          <div className="font-semibold text-[#1D4ED8]">0.19 ms p50</div>
        </div>
      </div>
    </div>
  )
}

function DemoV030({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
        <div className="flex items-center justify-between pb-2 font-semibold">
          <span>Cross-Folder Selection Tray</span>
          <span className="rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[10px] text-white">2 Staged</span>
        </div>
        <div className="space-y-1.5">
          <div className="flex justify-between rounded-md bg-[#EFF6FF] px-2.5 py-1.5">
            <span className="font-medium">Contract_2026.pdf · Documents</span>
            <Check className="h-3.5 w-3.5 text-[#1D4ED8]" />
          </div>
          <div className="flex justify-between rounded-md bg-[#EFF6FF] px-2.5 py-1.5">
            <span className="font-medium">Q4_Ledger.xlsx · Downloads</span>
            <Check className="h-3.5 w-3.5 text-[#1D4ED8]" />
          </div>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-center text-[12px]">
        <UploadCloud className="mx-auto h-6 w-6 text-[#1D4ED8]" />
        <div className="mt-2 font-semibold">Dropped 2 files directly into browser box via ⌘↵</div>
        <div className="mt-1 text-[11px] text-[#57534E]">Zero Finder browse windows opened</div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-white/15 bg-[#18181B] p-3.5 font-mono text-[11px] text-[#E4E4E7] shadow-md">
      <div className="flex items-center gap-1.5 text-[#60A5FA]">
        <Terminal className="h-3.5 w-3.5" /> read_spreadsheet_rows(&quot;Q4_Ledger&quot;, &quot;8849&quot;)
      </div>
      <div className="mt-2 rounded bg-[#27272A] p-2.5 text-[#86EFAC]">
        Row 412 · Invoice #8849 · $14,200 · 0.4 ms local
      </div>
    </div>
  )
}

function DemoV025({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md space-y-2 text-[11.5px]">
        <div className="font-semibold">You Pick Access During Setup</div>
        <div className="flex justify-between rounded-md bg-[#EEF5F0] px-3 py-2 text-[#15803D]">
          <span>Desktop · Documents · Downloads</span>
          <span className="font-semibold">Authorized</span>
        </div>
        <div className="flex justify-between rounded-md bg-[#FAF8F5] px-3 py-2 text-[#8C877E]">
          <span>Apple Music &amp; Photos</span>
          <span>Never Prompted</span>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md text-[11.5px]">
        <div className="font-semibold">Multi-Query Selection Shelf</div>
        <div className="mt-2 flex flex-wrap gap-1.5">
          <span className="rounded-full bg-[#EFF6FF] px-2.5 py-1 text-[#1D4ED8]">1. NDA.pdf</span>
          <span className="rounded-full bg-[#EFF6FF] px-2.5 py-1 text-[#1D4ED8]">2. IMG_4821.png</span>
          <span className="rounded-full bg-[#EFF6FF] px-2.5 py-1 text-[#1D4ED8]">3. Sheet.xlsx</span>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-4 text-center shadow-md">
      <Search className="mx-auto h-5 w-5 text-[#8C877E]" />
      <div className="mt-1.5 text-[12.5px] font-semibold">No matching files found</div>
      <div className="mt-0.5 text-[11px] text-[#57534E]">Explicit honest empty state instead of fake guesses</div>
    </div>
  )
}

function DemoV020({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md space-y-2 text-[11.5px]">
        <div className="flex items-center justify-between">
          <span className="font-semibold text-[#15803D]">Wide-Band Built-In Mic</span>
          <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-semibold text-[#15803D]">Noise Cleaned</span>
        </div>
        <div className="flex items-center gap-1 pt-1">
          {[10, 24, 16, 28, 22, 26, 18, 12, 22, 16].map((h, i) => (
            <span key={i} style={{ height: h }} className="filo-wave-bar w-2 rounded-full bg-[#1D4ED8]" />
          ))}
        </div>
        <div className="text-[10.5px] text-[#8C877E]">Muffled 16kHz Bluetooth HFP &amp; background chatter isolated cleanly</div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-4 text-center shadow-md">
        <div className="inline-flex items-center gap-1.5 rounded-full bg-[#EFF6FF] px-3 py-1 text-[11px] font-medium text-[#1D4ED8]">
          <Sparkles className="h-3.5 w-3.5" /> Offline Parakeet Speech Model
        </div>
        <div className="mt-3 text-[13.5px] font-semibold">“find the last Excel file I edited”</div>
        <div className="mt-1 text-[11px] text-[#57534E]">Works even when macOS Dictation &amp; Siri are off</div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md">
      <div className="flex items-center justify-between">
        <span className="flex items-center gap-2 text-[12.5px] font-semibold">
          <FileSpreadsheet className="h-4 w-4 text-[#15803D]" /> Q4_Vendor_Ledger.xlsx
        </span>
        <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 font-mono text-[10.5px] text-[#15803D]">
          0.13 s · 67 MB RAM
        </span>
      </div>
    </div>
  )
}

function DemoV015({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md space-y-2 text-[12px]">
        <div className="flex items-center justify-between rounded-md bg-[#FAF8F5] px-3 py-2">
          <span className="flex items-center gap-2 font-medium">
            <ImageIcon className="h-4 w-4 text-[#B45309]" /> IMG_4821.png
          </span>
          <span className="text-[11px] text-[#8C877E]">Unlabeled photo</span>
        </div>
        <div className="flex items-center justify-between rounded-md bg-[#FAF8F5] px-3 py-2">
          <span className="flex items-center gap-2 font-medium">
            <FileText className="h-4 w-4 text-[#1D4ED8]" /> scan_009.pdf
          </span>
          <span className="text-[11px] text-[#8C877E]">Image-only scan</span>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-[#1D4ED8]/30 bg-white p-3.5 shadow-md">
        <div className="flex items-center justify-between text-[11px] font-semibold text-[#1D4ED8]">
          <span className="flex items-center gap-1.5">
            <ScanText className="h-4 w-4" /> Offline Vision OCR Pass
          </span>
          <span className="font-mono text-[#15803D]">0 bytes uploaded</span>
        </div>
        <div className="mt-2.5 rounded-lg border border-black/10 bg-[#FAF8F5] p-3 font-mono text-[11px]">
          Detected: <mark className="rounded bg-[#FEF08A] px-1">STARBUCKS #6194</mark> · <mark className="rounded bg-[#FEF08A] px-1">$18.40</mark>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md space-y-2">
      <div className="flex items-center gap-2 rounded-md border border-black/10 px-2.5 py-1.5 text-[12px]">
        <Search className="h-3.5 w-3.5 text-[#1D4ED8]" /> starbucks 18.40
      </div>
      <div className="flex items-center justify-between rounded-md bg-[#EFF6FF] px-3 py-2 text-[12px]">
        <span className="font-semibold">IMG_4821.png</span>
        <span className="font-medium text-[#1D4ED8]">Matched inside photo <ArrowRight className="inline h-3 w-3" /></span>
      </div>
    </div>
  )
}

function DemoV010({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="flex min-h-[160px] flex-col items-center justify-center rounded-[12px] border border-black/10 bg-white p-4 text-center shadow-md">
        <span className="rounded-full border border-black/12 bg-[#FAF8F5] px-4 py-1.5 font-mono text-[13px] font-semibold">
          ⌥ Option + Space
        </span>
        <div className="mt-2.5 text-[12px] text-[#57534E]">
          Wakes cleanly over Mail, Slack, or Chrome without stealing focus.
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-md space-y-2">
        <div className="flex items-center justify-between rounded-md border border-black/10 px-3 py-1.5 text-[12px]">
          <span>8849</span>
          <span className="font-mono text-[10.5px] text-[#15803D]">0.31 ms</span>
        </div>
        <div className="flex items-center justify-between rounded-md bg-[#EEF5F0] px-3 py-2 text-[12px]">
          <span className="font-semibold">Q4_Vendor_Ledger.xlsx</span>
          <span className="font-mono text-[10.5px] text-[#15803D]">Row 412</span>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-[#15803D]/30 bg-white p-4 text-center shadow-md">
      <Check className="mx-auto h-6 w-6 text-[#15803D]" />
      <div className="mt-1.5 text-[12.5px] font-semibold">Dragged &amp; dropped cleanly</div>
      <div className="mt-0.5 text-[11px] text-[#57534E]">Fi/o vanishes right behind your cursor</div>
    </div>
  )
}
