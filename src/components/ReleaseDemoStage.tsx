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
  | 'v0.5.0'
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
  'v0.5.0': [
    {
      label: 'Hold Right ⌥ Voice',
      caption: 'Zero 24/7 background mic dot by default — hold Right Option / Right Alt for boosted offline speech.',
    },
    {
      label: 'AI Cutouts & PDFs',
      caption: 'Local AI background removal, crisp Word text extraction, and lossless smaller PDFs without touching originals.',
    },
    {
      label: '4-Step Setup & Settings',
      caption: 'Uncluttered 4-step studio onboarding, calm 3-tab Fi/o Settings, and macOS + Windows 10/11 feature parity.',
    },
  ],
  'v0.4.4': [
    {
      label: 'Pick Exact Files',
      caption: 'Sharing two files sends only what you picked—nothing else nearby.',
    },
    {
      label: 'Full-PDF Shrink',
      caption: 'Shrinks long PDFs completely without dropping later pages.',
    },
    {
      label: 'Private by Default',
      caption: 'Skips password apps automatically and leaves cloud-only files untouched.',
    },
  ],
  'v0.4.3': [
    {
      label: 'Say “Hey Fi/o”',
      caption: 'Say “Hey Fi/o” hands-free while reading an email—no typing needed.',
    },
    {
      label: 'Say “paste it”',
      caption: 'Shows a quick preview first and attaches only when you say “paste it.”',
    },
    {
      label: 'Call & Battery Smart',
      caption: 'Pauses during video calls or low battery—and refreshes the Windows setup.',
    },
  ],
  'v0.4.1': [
    {
      label: 'Corner Grab',
      caption: 'New screenshots appear in the corner so you can shrink or grab them fast.',
    },
    {
      label: 'Voice Corrections',
      caption: 'Follows mid-sentence changes and lets you shrink or convert with one key.',
    },
    {
      label: 'Code Paths',
      caption: 'Pastes clean file links in coding tools, or the real file with ⌘↵.',
    },
  ],
  'v0.4.0': [
    {
      label: 'Quick Convert',
      caption: 'Turn PDFs into Word files or combine receipts into one PDF right away.',
    },
    {
      label: 'Voice Nicknames',
      caption: 'Save nicknames like “my PAN card” so saying it always finds that file first.',
    },
    {
      label: 'Private Filter',
      caption: 'Passwords and private folders stay hidden across searches and AI apps.',
    },
  ],
  'v0.3.6': [
    {
      label: 'Copy One Line',
      caption: 'Grab one invoice row from a spreadsheet without opening the whole file.',
    },
    {
      label: 'Open Folder',
      caption: 'Jump straight to where a file lives in Finder or Explorer in one keystroke.',
    },
    {
      label: 'Simpler Settings',
      caption: 'Everyday microphone options stay upfront while extra toggles stay tucked away.',
    },
  ],
  'v0.3.2': [
    {
      label: 'Quick Feedback',
      caption: 'Tap what went wrong in plain English and send a note in seconds.',
    },
    {
      label: 'Zero Files Sent',
      caption: 'See the short summary first—zero filenames or searches ever leave.',
    },
    {
      label: 'Pick AI Folders',
      caption: 'Choose the exact folders AI apps can read—nothing else is visible.',
    },
  ],
  'v0.3.1': [
    {
      label: 'Smooth Mic Test',
      caption: 'Mic testing listens smoothly until you stop, and Esc cancels right away.',
    },
    {
      label: 'Browser Helper',
      caption: 'Sends your picked files straight into open browser upload boxes.',
    },
    {
      label: 'Check Your Speed',
      caption: 'Measure Fi/o on your own laptop and view the results right on our site.',
    },
  ],
  'v0.3.0': [
    {
      label: 'Multi-Folder Picks',
      caption: 'Pick files across different folders together and drop them as one bundle.',
    },
    {
      label: 'Skip File Popups',
      caption: 'Press ⌘↵ to fill open upload windows without clicking through folders.',
    },
    {
      label: 'AI Folder Share',
      caption: 'Let Claude or Cursor answer questions straight from local spreadsheets and PDFs.',
    },
  ],
  'v0.2.5': [
    {
      label: 'Pick Your Folders',
      caption: 'Choose specific folders calmly—Music and Photos libraries are never touched.',
    },
    {
      label: 'Multi-Search Batch',
      caption: 'Keep files selected across multiple searches to send everything together.',
    },
    {
      label: 'No Guessing',
      caption: 'Shows “No results found” cleanly when nothing matches your search.',
    },
  ],
  'v0.2.0': [
    {
      label: 'Clear Mic Pick',
      caption: 'Skips muffled headset mics and separates your voice from background chatter.',
    },
    {
      label: 'Offline Voice',
      caption: 'Understands spoken requests directly on your laptop with no internet.',
    },
    {
      label: 'Search by Meaning',
      caption: 'Understands phrases like “last Excel file I edited” in a split second.',
    },
  ],
  'v0.1.5': [
    {
      label: 'Random Filenames',
      caption: 'Names like IMG_4821.png give zero clue which receipt is inside.',
    },
    {
      label: 'Reads Pictures',
      caption: 'Reads store names and invoice numbers printed inside photos offline.',
    },
    {
      label: 'Find Any Scan',
      caption: 'Search words inside receipts and scanned PDFs just like regular docs.',
    },
  ],
  'v0.1.0': [
    {
      label: 'Instant Wake',
      caption: 'Press Option + Space over any app to bring up search right away.',
    },
    {
      label: 'Spreadsheet Search',
      caption: 'Jump straight to invoice #8849 inside Sheet1 Row 412 immediately.',
    },
    {
      label: '1-Click Drop',
      caption: 'Grab any result on the first click—Fi/o steps out of the way behind you.',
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
        {releaseId === 'v0.5.0' && <DemoV050 step={stepIdx} />}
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

function DemoV050({ step }: { step: number }) {
  if (step === 0) {
    return (
      <div className="space-y-3 rounded-[12px] border border-black/10 bg-white p-4 shadow-md">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2.5 text-[11.5px]">
          <span className="flex items-center gap-1.5 font-semibold text-[#141413]">
            <Mic className="h-3.5 w-3.5 text-[#1D4ED8]" /> Hold Right ⌥ / Right Alt to Speak
          </span>
          <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 font-mono text-[10px] font-medium text-[#15803D]">
            Zero 24/7 mic dot
          </span>
        </div>
        <div className="rounded-[10px] border border-[#1D4ED8]/20 bg-[#FAF8F5] p-3">
          <div className="text-[11px] text-[#57534E]">Whispered query · Offline Parakeet</div>
          <div className="mt-1 font-mono text-[13px] font-semibold text-[#141413]">
            “northwind invoice february”
          </div>
        </div>
        <div className="flex items-center justify-between rounded-[10px] bg-[#EEF5F0] px-3 py-2 text-[11.5px]">
          <span className="font-medium text-[#141413]">Northwind_Invoice_Feb_2026.pdf</span>
          <span className="font-mono text-[10.5px] font-semibold text-[#15803D]">Matched #1 · ⌘↵ Paste</span>
        </div>
      </div>
    )
  }

  if (step === 1) {
    return (
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-sm">
          <div className="flex items-center justify-between text-[11.5px] font-semibold text-[#141413]">
            <span className="flex items-center gap-1.5">
              <ImageIcon className="h-3.5 w-3.5 text-[#1D4ED8]" /> AI Cutout (PNG)
            </span>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 font-mono text-[10px] text-[#1D4ED8]">
              100% Local
            </span>
          </div>
          <div className="mt-2.5 rounded-lg bg-[#FAF8F5] p-2.5 text-[11px] text-[#57534E]">
            Clean subject mask &amp; feathering for photos, logos, and product shots — zero cloud uploads.
          </div>
        </div>
        <div className="rounded-[12px] border border-black/10 bg-white p-3.5 shadow-sm">
          <div className="flex items-center justify-between text-[11.5px] font-semibold text-[#141413]">
            <span className="flex items-center gap-1.5">
              <FileText className="h-3.5 w-3.5 text-[#15803D]" /> Lossless PDF Shrink
            </span>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 font-mono text-[10px] text-[#15803D]">
              Text sharp
            </span>
          </div>
          <div className="mt-2.5 rounded-lg bg-[#FAF8F5] p-2.5 text-[11px] text-[#57534E]">
            Keeps text selectable and crisp while trimming bloat, plus honest Extract text to Word (.docx).
          </div>
        </div>
      </div>
    )
  }

  return (
    <div className="rounded-[12px] border border-black/10 bg-white p-4 shadow-md text-[11.5px]">
      <div className="flex items-center justify-between border-b border-black/8 pb-2">
        <span className="font-semibold text-[#141413]">Studio 4-Step Setup &amp; Fi/o Settings</span>
        <span className="rounded-full bg-[#EFF6FF] px-2.5 py-0.5 text-[10px] font-medium text-[#1D4ED8]">
          Mac + Windows Parity
        </span>
      </div>
      <div className="mt-3 grid grid-cols-3 gap-2 text-center font-medium">
        {['Overview', 'Files & Actions', 'Voice & Safety'].map((tab) => (
          <div key={tab} className="rounded-lg border border-black/8 bg-[#FAF8F5] px-2 py-2.5 text-[#141413]">
            {tab}
          </div>
        ))}
      </div>
      <div className="mt-2.5 flex items-center justify-between rounded-lg bg-[#FAF8F5] px-3 py-2 text-[#57534E]">
        <span>Free &amp; complete locally · Verified via SHA-256</span>
        <span className="font-mono text-[10px] text-[#15803D]">v0.5.0</span>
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
            Matches open email (Beta): “Horizon Vendor Renewal”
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
        <ShieldCheck className="h-4 w-4" /> Passwords &amp; Private Keys Stay Hidden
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
      <div className="font-semibold">Fi/o Settings · Voice &amp; Local AI</div>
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
          0.13 s · Light Memory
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
