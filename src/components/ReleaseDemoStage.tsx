import { useEffect, useState } from 'react'
import {
  Check,
  Chrome,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Image as ImageIcon,
  Mic,
  Pause,
  Play,
  RotateCcw,
  ScanText,
  Search,
  ShieldCheck,
  Sparkles,
  UploadCloud,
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

interface ReleaseStepMeta {
  label: string
  caption: string
}

const DEMO_STEPS: Record<ReleaseDemoId, ReleaseStepMeta[]> = {
  'v0.4.4': [
    {
      label: '1. Lock privacy & folder picks',
      caption: 'Locks local AI connections with a secret key, isolates multi-file uploads safely, and skips cloud-only iCloud/OneDrive placeholders.',
    },
    {
      label: '2. Clean PDF & doc prep',
      caption: 'Compresses PDFs of any length without dropping pages, stops repeated paragraphs in Word exports, and keeps portrait phone photos upright.',
    },
    {
      label: '3. Private clipboard & honest UI',
      caption: 'Skips password managers automatically, makes screenshot saving opt-in (24h auto-clean), and clearly marks Beta features.',
    },
  ],
  'v0.4.3': [
    {
      label: '1. Say "Hey Fi/o" & Screen Context',
      caption: 'Say "Hey Fi/o, send her the latest contract" and Fi/o checks the email or chat you have open—no typing needed.',
    },
    {
      label: '2. Confirm "paste it" safely',
      caption: 'Say "paste it" or "second one" to attach cleanly—and if you switch apps mid-sentence, Fi/o waits safely first.',
    },
    {
      label: '3. Smart Call Shield & Windows Setup',
      caption: 'Pauses listening automatically during video calls or low battery, and gives Windows the new Fi/o icon and modern setup.',
    },
  ],
  'v0.4.1': [
    {
      label: '1. One-Key Wake & Corner Pill',
      caption: 'Tap Right Option to type, hold it to speak, or grab new screenshots right off the 3-second corner preview.',
    },
    {
      label: '2. Smart Learning & Option+1/2/3',
      caption: 'Correct yourself mid-sentence, let Fi/o remember favorite picks, and press Option+1/2/3 to prep files fast.',
    },
    {
      label: '3. Editor Paths & Team Sharing',
      caption: 'Paste short project paths straight into code editors, share saved nicknames with teammates, and track free usage.',
    },
  ],
  'v0.4.0': [
    {
      label: '1. Quick convert (⌘K)',
      caption: 'Press ⌘K on any file—or add /pdf after your search—to convert, combine receipts, or copy all its text safely.',
    },
    {
      label: '2. Voice nicknames',
      caption: 'Save "my PAN card" or "Q4 deck" on any file in Settings or Actions so saying it always brings that file up first.',
    },
    {
      label: '3. Private file protection',
      caption: 'Password lists, private keys, and blocked folders stay hidden automatically in both search and connected AI apps.',
    },
  ],
  'v0.3.6': [
    {
      label: '1. Copy row text',
      caption: 'Press ⌘⇧C (or Ctrl+Shift+C) to grab the exact invoice row or OCR line without dragging.',
    },
    {
      label: '2. Open containing folder',
      caption: 'Press ⌘O (or click the folder icon) to jump straight to the file in Finder or Explorer.',
    },
    {
      label: '3. Calmer Voice setup',
      caption: 'Everyday voice controls sit cleanly up front, with advanced engine toggles tucked below.',
    },
  ],
  'v0.3.2': [
    {
      label: '1. Tap a symptom',
      caption: 'Pick what went wrong in everyday English—no jargon or bug-tracker setup.',
    },
    {
      label: '2. Preview zero files',
      caption: 'Inspect the safe receipt beforehand: zero filenames, paths, or searches included.',
    },
    {
      label: '3. Scope AI folders',
      caption: 'Limit Claude or Cursor cleanly to specific folders inside Command Center → MCP.',
    },
  ],
  'v0.3.1': [
    {
      label: '1. Mic & keys',
      caption: 'Clicking Test Mic stays active cleanly, and Esc cancels voice immediately.',
    },
    {
      label: '2. Pre-open tabs',
      caption: 'The browser extension attaches files even into tabs opened before setup.',
    },
    {
      label: '3. Upload speed proof',
      caption: 'Drop your JSON, CSV, or Markdown benchmark onto the Performance page anytime.',
    },
  ],
  'v0.3.0': [
    {
      label: '1. Stage files',
      caption: 'Pick one file—or collect files across folders into a multi-file batch.',
    },
    {
      label: '2. Direct handoff',
      caption: 'Press ⌘↵ to drop files straight into open upload forms or emails.',
    },
    {
      label: '3. AI memory',
      caption: 'Claude, Cursor, and custom scripts read exact local spreadsheet rows privately.',
    },
  ],
  'v0.2.5': [
    {
      label: '1. Calm onboarding',
      caption: 'Choose folders yourself—macOS never surprises you with Apple Music popups.',
    },
    {
      label: '2. Multi-folder batch',
      caption: 'Click checkmarks across separate searches to collect a multi-file bundle.',
    },
    {
      label: '3. Honest empty state',
      caption: 'Shows a clear “No results found” message instead of guessing random files.',
    },
  ],
  'v0.2.0': [
    {
      label: '1. Room cleanup',
      caption: 'Skips muffled Bluetooth mics and isolates your voice from background chatter.',
    },
    {
      label: '2. Natural voice',
      caption: 'Understands plain questions offline—even when Siri & Dictation are turned off.',
    },
    {
      label: '3. Meaning + speed',
      caption: 'Matches exact intent at #1 in 0.13s while staying ultra-light in idle memory.',
    },
  ],
  'v0.1.5': [
    {
      label: '1. Blurry names',
      caption: 'Screenshots like IMG_4821.png give no clue what is actually inside them.',
    },
    {
      label: '2. Private reading',
      caption: 'Built-in offline OCR reads printed words inside photos and scans silently.',
    },
    {
      label: '3. Instant recall',
      caption: 'Type any printed merchant, date, or contract code to pull up the right scan.',
    },
  ],
  'v0.1.0': [
    {
      label: '1. Press Option+Space',
      caption: 'Wakes immediately over any active window without cluttering your screen.',
    },
    {
      label: '2. Cell-level lookup',
      caption: 'Finds a single invoice number hidden inside a huge Excel sheet in 0.3 ms.',
    },
    {
      label: '3. Drag & disappear',
      caption: 'Drop the file straight into your email or chat and return right to work.',
    },
  ],
}

export function ReleaseDemoStage({ releaseId }: { releaseId: ReleaseDemoId }) {
  const steps = DEMO_STEPS[releaseId]
  const [stepIdx, setStepIdx] = useState(0)
  const [playing, setPlaying] = useState(true)

  useEffect(() => {
    setStepIdx(0)
  }, [releaseId])

  useEffect(() => {
    if (!playing) return
    const timer = window.setInterval(() => {
      setStepIdx((prev) => (prev + 1) % steps.length)
    }, 2900)
    return () => window.clearInterval(timer)
  }, [playing, steps.length])

  const activeMeta = steps[stepIdx] ?? steps[0]

  return (
    <div
      data-testid={`release-demo-${releaseId}`}
      className="overflow-hidden rounded-[18px] border border-[rgba(20,20,19,0.1)] bg-[#141413] text-[#FAF8F5] shadow-[0_18px_46px_rgba(20,20,19,0.12)]"
    >
      {/* Top Player Chrome */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[#1B1A19] px-3.5 py-2.5 sm:px-4">
        <div className="flex items-center gap-2">
          <span className="inline-flex h-2 w-2 rounded-full bg-[#34D399] animate-pulse" />
          <span className="text-[11.5px] font-medium text-[#E7E3DA]">
            Interactive Prototype · {releaseId}
          </span>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            aria-label={playing ? 'Pause prototype animation' : 'Play prototype animation'}
            onClick={() => setPlaying((p) => !p)}
            className="inline-flex h-7 items-center gap-1 rounded-full bg-white/10 px-2.5 text-[11px] font-medium text-white transition hover:bg-white/18"
          >
            {playing ? <Pause className="h-3 w-3" /> : <Play className="h-3 w-3" />}
            <span>{playing ? 'Pause' : 'Play'}</span>
          </button>
          <button
            type="button"
            aria-label="Replay prototype from step 1"
            onClick={() => {
              setStepIdx(0)
              setPlaying(true)
            }}
            className="inline-flex h-7 w-7 items-center justify-center rounded-full bg-white/10 text-white transition hover:bg-white/18"
          >
            <RotateCcw className="h-3 w-3" />
          </button>
        </div>
      </div>

      {/* Live Visual Stage Canvas */}
      <div className="relative min-h-[248px] bg-gradient-to-br from-[#201F1D] via-[#191816] to-[#121211] p-3.5 sm:min-h-[264px] sm:p-5">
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

      {/* Interactive Step Scrubber + Plain-English Caption */}
      <div className="border-t border-white/10 bg-[#1B1A19] px-3.5 py-3 sm:px-4">
        <div className="flex flex-wrap gap-1.5">
          {steps.map((s, idx) => {
            const active = idx === stepIdx
            return (
              <button
                key={s.label}
                type="button"
                onClick={() => {
                  setStepIdx(idx)
                  setPlaying(false)
                }}
                className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
                  active
                    ? 'bg-[#1D4ED8] text-white'
                    : 'bg-white/8 text-[#C7C2B8] hover:bg-white/15 hover:text-white'
                }`}
              >
                {s.label}
              </button>
            )
          })}
        </div>
        <p className="mt-2 text-[12.5px] leading-[1.5] text-[#D6D1C7]">{activeMeta.caption}</p>
      </div>
    </div>
  )
}

function DemoV044({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold">
              <ShieldCheck className="h-3.5 w-3.5 text-[#15803D]" />
              2 files selected from Downloads
            </span>
            <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 text-[10.5px] font-medium text-[#15803D]">
              Isolated batch · 0 siblings exposed
            </span>
          </div>
          <div className="mt-2.5 space-y-1.5 rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[11.5px] text-[#57534E]">
            <div>• Stages only the 2 chosen files cleanly before opening upload dialogs</div>
            <div>• Skips evicted iCloud/OneDrive placeholders so indexing never triggers downloads</div>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold">
              <FileText className="h-3.5 w-3.5 text-[#1D4ED8]" />
              25-Page Contract · Compress &amp; Export
            </span>
            <span className="rounded-full bg-[#EFF6FF] px-2.5 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
              25 / 25 pages kept
            </span>
          </div>
          <div className="mt-2.5 space-y-1.5 rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[11.5px] text-[#57534E]">
            <div>• Never cuts long PDFs at page 20 or inflates already-small PDFs</div>
            <div>• Word &amp; PDF exports keep accents cleanly with zero repeated lines</div>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold">
              <Sparkles className="h-3.5 w-3.5 text-[#B45309]" />
              Privacy-First Controls &amp; Beta Labels
            </span>
            <span className="rounded-full bg-[#FEF6E8] px-2.5 py-0.5 text-[10.5px] font-medium text-[#B45309]">
              2FA &amp; Vaults skipped
            </span>
          </div>
          <div className="mt-2.5 space-y-1.5 rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[11.5px] text-[#57534E]">
            <div>• Clipboard screenshot capture is opt-in and auto-deletes after 24 hours</div>
            <div>• Hands-Free Wake &amp; Screen Context are marked clearly as Beta</div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV043({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold">
              <Mic className="h-3.5 w-3.5 text-[#1D4ED8]" />
              “Hey Fi/o, send the latest vendor agreement”
            </span>
            <span className="rounded-full bg-[#EFF6FF] px-2.5 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
              Reading Mail · Horizon Vendor Renewal
            </span>
          </div>
          <div className="mt-2.5 flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2">
            <div>
              <div className="text-[12.5px] font-semibold">Signed_Vendor_Agreement_2026.pdf</div>
              <div className="font-mono text-[10.5px] text-[#57534E]">
                Matched open email topic · 1.4 MB · Hands-free ready
              </div>
            </div>
            <span className="rounded bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-medium text-[#15803D]">
              #1 Match
            </span>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold">
              <Check className="h-3.5 w-3.5 text-[#15803D]" />
              Listening for “paste it” or “second one”…
            </span>
            <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 text-[10.5px] font-medium text-[#15803D]">
              Target window verified
            </span>
          </div>
          <div className="mt-2.5 flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[12px]">
            <span className="font-medium text-[#141413]">Pasted straight into Mail reply</span>
            <span className="font-mono text-[10.5px] text-[#57534E]">Cancel · Pauses if you switch apps</span>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[11.5px] font-semibold">
              <ShieldCheck className="h-3.5 w-3.5 text-[#1D4ED8]" />
              Smart Pause &amp; Cross-Platform Parity
            </span>
            <span className="rounded-full bg-[#FEF6E8] px-2.5 py-0.5 text-[10.5px] font-medium text-[#B45309]">
              Paused during Zoom call
            </span>
          </div>
          <div className="mt-2.5 space-y-1.5 rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[11.5px] text-[#57534E]">
            <div>• Protects Bluetooth headphones, battery under 20%, and locked screens</div>
            <div>• Windows matches macOS features with the crisp Fi/o icon &amp; modern installer</div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV041({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="font-mono text-[11.5px] font-semibold">Right Option · Tap or Hold</span>
            <span className="inline-flex items-center gap-1 rounded-full bg-[#EEF5F0] px-2.5 py-0.5 text-[10.5px] font-medium text-[#15803D]">
              Just landed · Drag
            </span>
          </div>
          <div className="mt-2.5 flex items-center justify-between rounded-full border border-[#D9D5CE] bg-white px-3 py-1.5 shadow-xs">
            <div className="flex items-center gap-2">
              <span className="h-2 w-2 rounded-full bg-emerald-500" />
              <ImageIcon className="h-3.5 w-3.5 text-[#1D4ED8]" />
              <span className="text-[12px] font-medium">Screenshot_2026_12_24.png</span>
            </div>
            <div className="flex items-center gap-1.5">
              <span className="rounded-full border border-black/10 bg-[#FAF8F5] px-2 py-0.5 text-[10px] font-medium text-[#1D4ED8]">
                PDF
              </span>
              <span className="rounded-full bg-[#141413] px-2.5 py-0.5 text-[10.5px] font-medium text-white">
                Grab
              </span>
            </div>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="font-mono text-[11.5px]">“resume wait no cover letter”</span>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10px] font-medium text-[#1D4ED8]">
              Understood
            </span>
          </div>
          <div className="mt-2.5 flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2">
            <div>
              <div className="text-[12.5px] font-semibold">Sakar_Cover_Letter_2026.pdf</div>
              <div className="font-mono text-[10.5px] text-[#57534E]">
                Remembered from last picks · Option+1 Shrink · Option+2 Pages · Option+3 Word
              </div>
            </div>
            <span className="rounded bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-medium text-[#15803D]">
              #1 Match
            </span>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="inline-flex items-center gap-1.5 text-[12px] font-semibold">
              <Sparkles className="h-3.5 w-3.5 text-[#1D4ED8]" />
              Cursor open · Enter pastes file path
            </span>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 font-mono text-[10px] font-medium text-[#1D4ED8]">
              Cmd+Enter copies file
            </span>
          </div>
          <div className="mt-2.5 rounded-[10px] border border-black/10 bg-white px-3 py-2 font-mono text-[11.5px] text-[#141413]">
            @src/search/mod.rs
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px] text-[#57534E]">
            <span>Unlimited search forever · Clear weekly usage bar</span>
            <span className="font-medium text-[#15803D]">Team nicknames ready</span>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV040({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <div className="flex items-center gap-2">
              <span className="font-mono text-[11.5px] font-semibold text-[#141413]">
                vendor contract
              </span>
              <span className="rounded-full bg-[#F2EFE9] px-2 py-0.5 text-[10px] font-medium text-[#57534E]">
                ⌘K Quick Actions
              </span>
            </div>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
              Originals untouched
            </span>
          </div>
          <div className="mt-2.5 rounded-[10px] border border-black/10 bg-white p-3">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <FileText className="h-4 w-4 text-[#1D4ED8]" />
                <span className="text-[12.5px] font-semibold">Q4_Vendor_Contract.pdf</span>
                <span className="rounded-full bg-[#F2EFE9] px-2 py-0.5 font-mono text-[10px] text-[#57534E]">
                  1.4 MB
                </span>
              </div>
              <span className="rounded-full bg-[#141413] px-2.5 py-0.5 text-[10px] font-medium text-[#FAF8F5]">
                Convert &amp; Paste
              </span>
            </div>
            <div className="mt-2.5 flex flex-wrap gap-1.5 text-[10.5px]">
              <span className="rounded-full border border-[#1D4ED8]/35 bg-[#EFF6FF] px-2 py-0.5 font-medium text-[#1D4ED8]">
                Save as Word
              </span>
              <span className="rounded-full border border-black/12 bg-white px-2 py-0.5 text-[#57534E]">
                Combine Photos → PDF
              </span>
              <span className="rounded-full border border-black/12 bg-white px-2 py-0.5 text-[#57534E]">
                Copy Full Text
              </span>
              <span className="rounded-full border border-black/12 bg-white px-2 py-0.5 text-[#57534E]">
                Shrink Screenshot
              </span>
            </div>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="font-mono text-[12px] text-[#141413]">my PAN card</span>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
              Nickname · #1 Match
            </span>
          </div>
          <div className="mt-2.5 flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2.5">
            <div>
              <div className="text-[12.5px] font-semibold">scan_doc_2024_final.pdf</div>
              <div className="text-[11px] text-[#57534E]">
                Saved nickname · &ldquo;my PAN card&rdquo; · Documents/Identity
              </div>
            </div>
            <span className="rounded bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
              Always on top
            </span>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center gap-2 text-[12px] font-semibold">
            <ShieldCheck className="h-4 w-4 text-[#15803D]" />
            <span>Private File Protection · On</span>
          </div>
          <div className="mt-2.5 space-y-1.5 rounded-[10px] border border-black/8 bg-white p-3 text-[11.5px]">
            <div className="flex items-center justify-between text-[#8C877E]">
              <span>Password files, private keys &amp; blocked folders</span>
              <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10px] font-medium text-[#15803D]">
                Hidden
              </span>
            </div>
            <div className="flex items-center justify-between text-[#141413]">
              <span>Kept hidden in both Fi/o Search &amp; connected AI apps</span>
              <Check className="h-3.5 w-3.5 text-[#15803D]" />
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV036({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="font-mono text-[12px] text-[#57534E]">8849</span>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 font-mono text-[10.5px] font-medium text-[#15803D]">
              ⌘⇧C Snippet copied
            </span>
          </div>
          <div className="mt-2.5 flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2.5">
            <div className="flex items-center gap-2.5">
              <FileSpreadsheet className="h-4 w-4 text-[#15803D]" />
              <div>
                <div className="text-[12.5px] font-semibold">Q4_Vendor_Ledger.xlsx</div>
                <div className="text-[11px] text-[#57534E]">Sheet1 · Row 412 · Invoice_ID: 8849</div>
              </div>
            </div>
            <span className="rounded bg-[#E8F0FE] px-2 py-0.5 font-mono text-[10.5px] font-medium text-[#1E40AF]">
              ⌘⇧C
            </span>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2.5">
            <div className="flex items-center gap-2.5">
              <FileText className="h-4 w-4 text-[#1D4ED8]" />
              <div>
                <div className="text-[12.5px] font-semibold">Signed_Vendor_Agreement_2026.pdf</div>
                <div className="text-[11px] text-[#8C877E]">Documents/Contracts · 1.4 MB</div>
              </div>
            </div>
            <div className="flex items-center gap-1.5">
              <span className="inline-flex items-center gap-1 rounded bg-[#EFF6FF] px-2 py-0.5 font-mono text-[10.5px] text-[#1D4ED8]">
                <FolderOpen className="h-3 w-3" /> ⌘O Show
              </span>
              <span className="rounded bg-[#F2EFE9] px-2 py-0.5 font-mono text-[10.5px] text-[#141413]">
                ↵ Copy
              </span>
            </div>
          </div>
          <div className="mt-2 flex items-center gap-1.5 px-1 text-[11px] text-[#15803D]">
            <Check className="h-3.5 w-3.5" /> Zero artificial Enter lag + direct Finder reveal
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="text-[12px] font-semibold">Voice &amp; Local AI</div>
          <div className="mt-2 divide-y divide-black/6 rounded-[10px] border border-black/8 bg-white text-[11.5px]">
            <div className="flex items-center justify-between px-3 py-2">
              <span>Offline Voice Search</span>
              <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10px] text-[#15803D]">
                Ready offline
              </span>
            </div>
            <div className="flex items-center justify-between px-3 py-2">
              <span>Room Noise Cleanup</span>
              <span className="font-mono text-[10.5px] text-[#57534E]">Auto</span>
            </div>
            <div className="flex items-center justify-between px-3 py-2 text-[#8C877E]">
              <span>Advanced local search &amp; OCR engines</span>
              <span className="font-mono text-[10px]">Show 4 toggles ▾</span>
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV032({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="text-[12px] font-semibold">Tell Fi/o What Happened</span>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
              1-tap cards
            </span>
          </div>
          <div className="mt-2.5 grid grid-cols-2 gap-2 text-[11px]">
            <div className="rounded-lg border border-[#1D4ED8] bg-[#EFF6FF] p-2 font-medium">
              Voice heard wrong words
            </div>
            <div className="rounded-lg border border-black/10 bg-white p-2 text-[#57534E]">
              Missed a known file
            </div>
          </div>
          <div className="mt-2 rounded-lg border border-black/8 bg-white px-2.5 py-2 text-[11px] text-[#57534E]">
            &ldquo;Tried pulling Q4 invoice in a noisy café…&rdquo;
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-black/10 bg-white p-3.5 text-[#141413] shadow-xl">
          <div className="flex items-center gap-2 text-[11.5px] font-semibold text-[#15803D]">
            <ShieldCheck className="h-4 w-4" />
            <span>Zero filenames or search words included</span>
          </div>
          <div className="mt-2.5 rounded-lg bg-[#141413] p-2.5 font-mono text-[10.5px] leading-[1.55] text-[#FAF8F5]">
            <div>App: Fi/o v0.4.0 (macOS / aarch64)</div>
            <div>Voice: Offline Neural · Noise: Auto</div>
            <div>Index: 1,420 files · Wake: 0.41 ms</div>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="text-[12px] font-semibold">MCP Folder Scope</span>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-semibold text-[#15803D]">
              Least-privilege
            </span>
          </div>
          <div className="mt-3 flex flex-wrap gap-1.5 font-mono text-[11px]">
            <span className="inline-flex items-center gap-1 rounded-full border border-[#1D4ED8] bg-[#EFF6FF] px-2.5 py-1 font-medium text-[#1D4ED8]">
              <Check className="h-3 w-3" /> ~/Documents/Finance
            </span>
            <span className="inline-flex items-center gap-1 rounded-full border border-black/12 bg-white px-2.5 py-1 text-[#57534E]">
              <FolderOpen className="h-3 w-3" /> ~/Downloads
            </span>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV031({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="text-[12px] font-semibold">Voice Setup &amp; Shortcut Safety</span>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-semibold text-[#15803D]">
              Listening cleanly
            </span>
          </div>
          <div className="mt-2.5 space-y-2 text-[11.5px]">
            <div className="flex items-center justify-between rounded-lg border border-[#1D4ED8]/25 bg-[#EFF6FF] px-3 py-2">
              <span className="flex items-center gap-2 font-medium">
                <Mic className="h-3.5 w-3.5 text-[#1D4ED8]" /> Tap Test Mic → stays active until you pause
              </span>
              <span className="rounded-full bg-[#1D4ED8] px-2 py-0.5 text-[10px] text-white">Stop</span>
            </div>
            <div className="flex items-center justify-between rounded-lg border border-black/8 bg-white px-3 py-2">
              <span>Press Esc → cancels voice right away</span>
              <span className="font-mono text-[10.5px] text-[#15803D]">Safe rollback</span>
            </div>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-white/12 bg-white p-3.5 text-[#141413] shadow-xl">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <div className="flex items-center gap-2 text-[11.5px] font-medium text-[#57534E]">
              <Chrome className="h-3.5 w-3.5 text-[#1D4ED8]" />
              <span>Already-open upload tab</span>
            </div>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-semibold text-[#15803D]">
              No refresh needed
            </span>
          </div>
          <div className="mt-3 rounded-[10px] border border-[#1D4ED8]/30 bg-[#EFF6FF]/60 p-3 text-[12px]">
            <div className="font-semibold text-[#141413]">Attached exact 2 staged files cleanly</div>
            <div className="mt-1 text-[11px] text-[#57534E]">
              ⌘↵ sends only what you selected—and skips files over 25 MB safely without errors.
            </div>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-white/12 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-xl">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <span className="text-[12px] font-semibold">Performance · Your Rig Report</span>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 font-mono text-[10.5px] font-medium text-[#1D4ED8]">
              .json · .csv · .md
            </span>
          </div>
          <div className="mt-2.5 grid grid-cols-2 gap-2 text-[11px]">
            <div className="rounded-lg border border-black/8 bg-white p-2.5">
              <div className="text-[#8C877E]">Exact Search</div>
              <div className="mt-0.5 font-mono font-semibold text-[#15803D]">0.31 ms p50</div>
            </div>
            <div className="rounded-lg border border-black/8 bg-white p-2.5">
              <div className="text-[#8C877E]">Local AI Tools</div>
              <div className="mt-0.5 font-mono font-semibold text-[#1D4ED8]">0.19 ms p50</div>
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV030({ step }: { step: number }) {
  return (
    <div className="space-y-3">
      {step === 0 && (
        <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3 text-[#141413] shadow-lg">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <div className="flex items-center gap-2 text-[12px] font-medium">
              <Search className="h-3.5 w-3.5 text-[#1D4ED8]" />
              <span>vendor contract 2026</span>
            </div>
            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-semibold text-[#1D4ED8]">
              2 selected
            </span>
          </div>
          <div className="mt-2 space-y-1.5">
            <div className="flex items-center justify-between rounded-[9px] border border-[#1D4ED8]/30 bg-[#EFF6FF] px-2.5 py-2">
              <div className="flex min-w-0 items-center gap-2">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md bg-[#1D4ED8] text-white">
                  <Check className="h-3.5 w-3.5" />
                </span>
                <div className="min-w-0">
                  <div className="truncate text-[12px] font-semibold">
                    Signed_Vendor_Agreement.pdf
                  </div>
                  <div className="truncate text-[10.5px] text-[#57534E]">Documents/Contracts</div>
                </div>
              </div>
              <span className="ml-2 shrink-0 font-mono text-[10.5px] text-[#1D4ED8]">0.3 ms</span>
            </div>
            <div className="flex items-center justify-between rounded-[9px] border border-[#1D4ED8]/30 bg-[#EFF6FF] px-2.5 py-2">
              <div className="flex min-w-0 items-center gap-2">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md bg-[#1D4ED8] text-white">
                  <Check className="h-3.5 w-3.5" />
                </span>
                <div className="min-w-0">
                  <div className="truncate text-[12px] font-semibold">Q4_Vendor_Ledger.xlsx</div>
                  <div className="truncate text-[10.5px] text-[#57534E]">Downloads/Finance</div>
                </div>
              </div>
              <span className="ml-2 shrink-0 rounded bg-[#1D4ED8] px-2 py-0.5 text-[10.5px] font-medium text-white">
                ⌘↵ Send 2
              </span>
            </div>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="rounded-[14px] border border-white/12 bg-white p-3.5 text-[#141413] shadow-xl">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <div className="flex items-center gap-2 text-[11.5px] font-medium text-[#57534E]">
              <Chrome className="h-3.5 w-3.5 text-[#1D4ED8]" />
              <span>portal.northwind.io/upload-audit</span>
            </div>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-semibold text-[#15803D]">
              Attached via ⌘↵
            </span>
          </div>
          <div className="mt-3 rounded-[10px] border border-dashed border-[#1D4ED8]/45 bg-[#EFF6FF]/60 p-3 text-center">
            <UploadCloud className="mx-auto h-5 w-5 text-[#1D4ED8]" />
            <div className="mt-1 text-[12px] font-semibold">
              2 files dropped straight into upload form
            </div>
            <div className="mt-2 flex flex-wrap justify-center gap-1.5">
              <span className="rounded-md border border-black/10 bg-white px-2 py-1 text-[11px] font-medium">
                Signed_Vendor_Agreement.pdf
              </span>
              <span className="rounded-md border border-black/10 bg-white px-2 py-1 text-[11px] font-medium">
                Q4_Vendor_Ledger.xlsx
              </span>
            </div>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="rounded-[14px] border border-white/12 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-xl">
          <div className="flex items-center justify-between border-b border-black/8 pb-2">
            <div className="flex items-center gap-2 text-[12px] font-semibold">
              <Sparkles className="h-3.5 w-3.5 text-[#1D4ED8]" />
              <span>Claude / Cursor · Local AI Bridge</span>
            </div>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
              Read-only · 0 uploads
            </span>
          </div>
          <div className="mt-2.5 space-y-2 text-[11.5px]">
            <div className="rounded-lg bg-white p-2.5 border border-black/8">
              <div className="font-mono text-[10.5px] text-[#1D4ED8]">
                read_spreadsheet_rows · 0.4 ms
              </div>
              <div className="mt-1 text-[#141413]">
                Found exact match inside <strong>Q4_Vendor_Ledger.xlsx</strong> → Sheet1, Row 412,
                Invoice <strong>#8849</strong> ($14,200).
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV025({ step }: { step: number }) {
  return (
    <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
      {step === 0 && (
        <div className="space-y-2">
          <div className="text-[12.5px] font-semibold">Ready in ten seconds — You choose</div>
          <div className="flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[11.5px]">
            <span>Folders: Desktop, Documents, Downloads</span>
            <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-semibold text-[#15803D]">
              Selected
            </span>
          </div>
          <div className="flex items-center justify-between rounded-[10px] border border-black/10 bg-white px-3 py-2 text-[11.5px]">
            <span>Apple Music &amp; Photos libraries</span>
            <span className="rounded-full bg-[#F2EFE9] px-2 py-0.5 text-[10.5px] font-medium text-[#57534E]">
              Untouched
            </span>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="space-y-2">
          <div className="flex items-center justify-between text-[12px] font-semibold">
            <span>Multi-Folder Batch Tray</span>
            <span className="rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[10.5px] text-white">
              3 files from 3 folders
            </span>
          </div>
          <div className="space-y-1.5 text-[11.5px]">
            <div className="flex items-center justify-between rounded-lg bg-white px-2.5 py-1.5 border border-[#1D4ED8]/30">
              <span className="truncate font-medium">1. NDA_2026.pdf · Documents</span>
              <Check className="h-3.5 w-3.5 shrink-0 text-[#1D4ED8]" />
            </div>
            <div className="flex items-center justify-between rounded-lg bg-white px-2.5 py-1.5 border border-[#1D4ED8]/30">
              <span className="truncate font-medium">2. IMG_4821.png · Desktop</span>
              <Check className="h-3.5 w-3.5 shrink-0 text-[#1D4ED8]" />
            </div>
            <div className="flex items-center justify-between rounded-lg bg-white px-2.5 py-1.5 border border-[#1D4ED8]/30">
              <span className="truncate font-medium">3. Invoice_8849.xlsx · Downloads</span>
              <Check className="h-3.5 w-3.5 shrink-0 text-[#1D4ED8]" />
            </div>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="space-y-2.5">
          <div className="flex items-center gap-2 rounded-lg border border-black/10 bg-white px-3 py-2 text-[12px]">
            <Search className="h-3.5 w-3.5 text-[#57534E]" />
            <span>not_a_real_document_xyz</span>
          </div>
          <div className="rounded-[10px] border border-black/8 bg-white px-3 py-5 text-center">
            <div className="text-[12.5px] font-semibold text-[#141413]">No matching files found</div>
            <div className="mt-0.5 text-[11px] text-[#57534E]">
              Fi/o stays honest instead of guessing unrelated files.
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV020({ step }: { step: number }) {
  return (
    <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
      <div className="flex items-center justify-between border-b border-black/8 pb-2">
        <div className="flex items-center gap-2 text-[12px] font-semibold">
          <Mic className="h-3.5 w-3.5 text-[#D97757]" />
          <span>{step === 0 ? 'Smart Mic & Room Filter' : step === 1 ? 'Listening Offline…' : 'Voice Search Match'}</span>
        </div>
        <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
          0.13s warm
        </span>
      </div>

      {step === 0 && (
        <div className="mt-3 space-y-2 text-[11.5px]">
          <div className="flex items-center justify-between rounded-lg border border-[#15803D]/25 bg-[#EEF5F0] px-3 py-2">
            <span>MacBook Wide-Band Mic + Noise Cleanup</span>
            <span className="font-semibold text-[#15803D]">Active</span>
          </div>
          <div className="flex items-center justify-between rounded-lg border border-black/8 bg-white px-3 py-2 text-[#8C877E]">
            <span>Background chatter &amp; muffled headset</span>
            <span>Filtered out</span>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="mt-4 space-y-3 text-center">
          <div className="flex h-8 items-center justify-center gap-1">
            {[16, 26, 20, 30, 18, 28, 22, 14, 24, 18].map((h, i) => (
              <span
                key={i}
                style={{ height: h, animationDelay: `${i * 75}ms` }}
                className="filo-wave-bar w-1.5 rounded-full bg-[#1D4ED8]"
              />
            ))}
          </div>
          <div className="text-[13px] font-medium text-[#141413]">
            “Can you find the last excel file I edited”
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="mt-3 space-y-2">
          <div className="flex items-center justify-between rounded-[10px] border border-[#1D4ED8]/30 bg-white px-3 py-2.5 shadow-xs">
            <div className="flex min-w-0 items-center gap-2.5">
              <FileSpreadsheet className="h-4 w-4 shrink-0 text-[#15803D]" />
              <div className="min-w-0">
                <div className="truncate text-[12.5px] font-semibold">Q4_Vendor_Ledger.xlsx</div>
                <div className="truncate text-[11px] text-[#57534E]">
                  Top #1 match · Edited 14 mins ago
                </div>
              </div>
            </div>
            <span className="ml-2 shrink-0 rounded-full bg-[#EEF5F0] px-2 py-0.5 font-mono text-[10.5px] text-[#15803D]">
              67 MB RAM
            </span>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV015({ step }: { step: number }) {
  return (
    <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
      {step === 0 && (
        <div className="space-y-2 text-[11.5px]">
          <div className="flex items-center gap-2 font-semibold text-[#57534E]">
            <FolderOpen className="h-3.5 w-3.5" />
            <span>Unreadable Filenames in Desktop &amp; Downloads</span>
          </div>
          <div className="flex items-center justify-between rounded-lg bg-white px-3 py-2 border border-black/8">
            <span className="flex items-center gap-2">
              <ImageIcon className="h-4 w-4 text-[#B45309]" />
              IMG_4821.png
            </span>
            <span className="text-[#8C877E]">Receipt photo</span>
          </div>
          <div className="flex items-center justify-between rounded-lg bg-white px-3 py-2 border border-black/8">
            <span className="flex items-center gap-2">
              <FileText className="h-4 w-4 text-[#1D4ED8]" />
              scan_009.pdf
            </span>
            <span className="text-[#8C877E]">Scanned PDF</span>
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="space-y-2.5 text-[12px]">
          <div className="flex items-center justify-between font-semibold">
            <span className="flex items-center gap-1.5 text-[#1D4ED8]">
              <ScanText className="h-4 w-4" />
              Reading printed text locally…
            </span>
            <span className="flex items-center gap-1 text-[10.5px] text-[#15803D]">
              <ShieldCheck className="h-3.5 w-3.5" /> Offline
            </span>
          </div>
          <div className="rounded-lg border border-[#1D4ED8]/25 bg-white p-3 font-mono text-[11px] leading-[1.6] text-[#141413]">
            IMG_4821.png → “<mark className="rounded bg-[#FEF08A] px-1">STARBUCKS #6194</mark> ·
            TOTAL <mark className="rounded bg-[#FEF08A] px-1">$18.40</mark> · OCT 14”
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="space-y-2">
          <div className="flex items-center gap-2 rounded-lg border border-black/10 bg-white px-3 py-2 text-[12px]">
            <Search className="h-3.5 w-3.5 text-[#1D4ED8]" />
            <span>starbucks 18.40</span>
          </div>
          <div className="flex items-center justify-between rounded-lg border border-[#1D4ED8]/30 bg-white px-3 py-2.5">
            <div className="min-w-0">
              <div className="truncate text-[12.5px] font-semibold">IMG_4821.png</div>
              <div className="truncate text-[11px] text-[#57534E]">
                Matched printed text inside receipt · Desktop
              </div>
            </div>
            <span className="ml-2 shrink-0 text-[11px] font-medium text-[#1D4ED8]">Drag out →</span>
          </div>
        </div>
      )}
    </div>
  )
}

function DemoV010({ step }: { step: number }) {
  return (
    <div className="rounded-[14px] border border-black/10 bg-[#FAF8F5] p-3.5 text-[#141413] shadow-lg">
      {step === 0 && (
        <div className="flex min-h-[142px] flex-col items-center justify-center text-center">
          <span className="rounded-full border border-black/12 bg-white px-3.5 py-1.5 font-mono text-[12.5px] font-semibold shadow-xs">
            ⌥ Option + Space
          </span>
          <div className="mt-2.5 text-[12px] text-[#57534E]">
            Wakes right over Chrome, Slack, or Email in under 30 ms.
          </div>
        </div>
      )}

      {step === 1 && (
        <div className="space-y-2">
          <div className="flex items-center justify-between rounded-lg border border-black/10 bg-white px-3 py-2 text-[12px]">
            <span className="flex items-center gap-2">
              <Search className="h-3.5 w-3.5 text-[#1D4ED8]" />
              <span>8849</span>
            </span>
            <span className="font-mono text-[10.5px] text-[#15803D]">0.31 ms</span>
          </div>
          <div className="flex items-center justify-between rounded-lg border border-[#1D4ED8]/30 bg-white px-3 py-2.5">
            <div className="min-w-0">
              <div className="truncate text-[12.5px] font-semibold">Q4_Vendor_Ledger.xlsx</div>
              <div className="truncate text-[11px] text-[#57534E]">
                Sheet1 · Row 412 · Invoice #8849
              </div>
            </div>
            <span className="ml-2 shrink-0 rounded bg-[#EFF6FF] px-2 py-0.5 font-mono text-[10.5px] text-[#1D4ED8]">
              8849
            </span>
          </div>
        </div>
      )}

      {step === 2 && (
        <div className="space-y-2 text-[12px]">
          <div className="rounded-lg border border-[#15803D]/30 bg-[#EEF5F0] px-3 py-2.5 font-medium text-[#15803D]">
            ✓ Attached Q4_Vendor_Ledger.xlsx in 1 click
          </div>
          <div className="rounded-lg border border-black/8 bg-white px-3 py-2 text-[#57534E]">
            Fi/o overlay closes immediately—your cursor stays right inside your draft.
          </div>
        </div>
      )}
    </div>
  )
}
