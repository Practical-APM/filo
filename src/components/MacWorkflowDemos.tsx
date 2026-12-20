import { useEffect, useState } from 'react'
import {
  Check,
  FileSpreadsheet,
  FileText,
  Mail,
  MessageSquare,
  Mic,
  Pause,
  Play,
  Terminal,
} from 'lucide-react'
import { Wordmark } from './Wordmark'

export interface WorkflowDemoSpec {
  id: 'gmail' | 'excel' | 'slack' | 'mcp'
  tabLabel: string
  title: string
  subtitle: string
  hotkeyLabel: string
  steps: [string, string, string]
}

const WORKFLOW_DEMOS: WorkflowDemoSpec[] = [
  {
    id: 'gmail',
    tabLabel: 'Gmail Draft',
    title: 'Attach to Gmail without leaving your draft',
    subtitle: 'Summon Fi/o directly over Chrome, match a contract, and drop it inline.',
    hotkeyLabel: '⌥ Space',
    steps: [
      'Press ⌥ Space inside Gmail Compose — Chrome never loses focus.',
      'Type "vendor" to surface Signed_Vendor_Agreement.pdf in < 2ms.',
      'Drag straight into the compose box on your very first click.',
    ],
  },
  {
    id: 'excel',
    tabLabel: 'Excel Cell Voice',
    title: 'Find one cell inside a 1,000-row Excel workbook',
    subtitle: 'Speak a row ID or vendor name; Fi/o highlights exact sheet, row, and value.',
    hotkeyLabel: '⌥ ⇧ Space',
    steps: [
      'Press ⌥ ⇧ Space from any app to open Fi/o straight into Voice mode.',
      'Say "invoice 8849" and pause — listening stops automatically.',
      'See Sheet1 · Row 412 · Invoice_ID: 8849 and drag the ledger out.',
    ],
  },
  {
    id: 'slack',
    tabLabel: 'Slack & Claude',
    title: 'First-click drag into Slack or Claude',
    subtitle: 'Zero extra focus clicks, zero Finder windows, zero upload dialogs.',
    hotkeyLabel: '⌥ Space',
    steps: [
      'Hit ⌥ Space right over Slack or Claude Desktop.',
      'Pick a file by filename, folder, or meaning across custom project roots.',
      'Drop directly onto the message bar — the overlay vanishes immediately.',
    ],
  },
  {
    id: 'mcp',
    tabLabel: 'Developers (MCP)',
    title: 'Query local files directly inside Claude or Cursor',
    subtitle: 'Run `filo --mcp` over stdio or localhost for instant read-only handles.',
    hotkeyLabel: 'filo --mcp',
    steps: [
      'Copy the 1-click MCP JSON snippet inside Fi/o Command Center.',
      'Ask Claude or Cursor to call search_local_files("design_fundamentals").',
      'Receive deterministic local paths via get_file_handle with zero cloud upload.',
    ],
  },
]

export function MacWorkflowDemos() {
  const [activeId, setActiveId] = useState<WorkflowDemoSpec['id']>('gmail')
  const [stepIdx, setStepIdx] = useState<0 | 1 | 2>(0)
  const [playing, setPlaying] = useState(true)

  const active = WORKFLOW_DEMOS.find((d) => d.id === activeId) ?? WORKFLOW_DEMOS[0]

  useEffect(() => {
    if (!playing) return
    const id = window.setInterval(() => {
      setStepIdx((prev) => ((prev + 1) % 3) as 0 | 1 | 2)
    }, 2400)
    return () => window.clearInterval(id)
  }, [playing, activeId])

  const selectDemo = (id: WorkflowDemoSpec['id']) => {
    setActiveId(id)
    setStepIdx(0)
  }

  return (
    <div data-testid="mac-workflow-demos" className="mx-auto max-w-[960px]">
      {/* Workflow Selector Tabs */}
      <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-2">
          {WORKFLOW_DEMOS.map((demo) => {
            const isCurrent = demo.id === activeId
            return (
              <button
                key={demo.id}
                type="button"
                data-testid={`demo-tab-${demo.id}`}
                onClick={() => selectDemo(demo.id)}
                className={`rounded-full px-4 py-1.5 text-[13px] transition ${
                  isCurrent
                    ? 'bg-[#141413] font-medium text-[#FAF8F5]'
                    : 'border border-[rgba(20,20,19,0.1)] bg-white text-[#57534E] hover:text-[#141413]'
                }`}
              >
                {demo.tabLabel}
              </button>
            )
          })}
        </div>

        <button
          type="button"
          data-testid="demo-play-toggle"
          onClick={() => setPlaying((p) => !p)}
          className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-3 py-1 text-[12px] text-[#57534E] hover:text-[#141413]"
        >
          {playing ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5" />}
          {playing ? 'Auto-playing' : 'Paused'}
        </button>
      </div>

      {/* macOS Screen Frame */}
      <div className="overflow-hidden rounded-[20px] border border-[rgba(20,20,19,0.12)] bg-[#1C1B19] shadow-[0_28px_72px_rgba(20,20,19,0.18)]">
        {/* Authentic macOS Menu Bar */}
        <div className="flex h-7 items-center justify-between bg-[#141413] px-4 text-[11px] text-[#FAF8F5]/80">
          <div className="flex items-center gap-4">
            <span className="font-semibold"></span>
            <span className="font-medium">
              {activeId === 'gmail'
                ? 'Google Chrome'
                : activeId === 'excel' || activeId === 'slack'
                  ? 'Slack'
                  : 'Cursor'}
            </span>
            <span className="hidden text-[#FAF8F5]/45 sm:inline">File</span>
            <span className="hidden text-[#FAF8F5]/45 sm:inline">Edit</span>
          </div>
          <div className="flex items-center gap-3 font-mono text-[10.5px]">
            <span className="rounded bg-white/10 px-1.5 py-0.5 text-[#FAF8F5]">Fi/o</span>
            <span className="text-[#FAF8F5]/55">{active.hotkeyLabel}</span>
          </div>
        </div>

        {/* Interactive App Viewport */}
        <div className="relative min-h-[370px] bg-gradient-to-br from-[#2B2926] to-[#1A1917] p-5 sm:p-8">
          {/* Background Native App Canvas */}
          {activeId === 'mcp' ? (
            <div className="mx-auto max-w-[740px] rounded-[14px] border border-white/10 bg-[#141413] p-5 text-left font-mono text-[12px] text-[#E7E3DC] shadow-xl">
              <div className="mb-3 flex items-center gap-2 text-[11px] text-[#8C877E]">
                <Terminal className="h-3.5 w-3.5 text-[#1D4ED8]" />
                <span>filo --mcp · JSON-RPC 2.0 over stdio</span>
              </div>
              <div className="space-y-2">
                <div className="text-[#8C877E]">
                  → tools/call{' '}
                  <span className="text-[#FAF8F5]">search_local_files</span>
                  (&quot;design_fundamentals&quot;)
                </div>
                {stepIdx >= 1 && (
                  <div className="rounded-[8px] bg-white/5 p-3 text-[#A7F3D0]">
                    {`{ "fileId": "0194...", "filename": "design_fundamentals.md", "parent": "sakar/Filo", "latencyMs": 1.4 }`}
                  </div>
                )}
                {stepIdx >= 2 && (
                  <div className="text-[#8C877E]">
                    → tools/call{' '}
                    <span className="text-[#FAF8F5]">get_file_handle</span> →{' '}
                    <span className="text-[#1D4ED8]">/Users/sakar/Filo/design_fundamentals.md</span>
                  </div>
                )}
              </div>
            </div>
          ) : (
            <div className="mx-auto max-w-[740px] rounded-[14px] border border-white/10 bg-white/95 p-4 text-left shadow-xl">
              <div className="flex items-center justify-between border-b border-[rgba(20,20,19,0.08)] pb-2.5">
                <div className="flex items-center gap-2 text-[12.5px] font-medium text-[#141413]">
                  {activeId === 'gmail' ? (
                    <>
                      <Mail className="h-4 w-4 text-[#1D4ED8]" /> New Message · Q4 Renewal
                    </>
                  ) : (
                    <>
                      <MessageSquare className="h-4 w-4 text-[#15803D]" /> #finance-ops · Slack
                    </>
                  )}
                </div>
                <span className="font-mono text-[11px] text-[#8C877E]">Draft open</span>
              </div>

              <div className="mt-3 space-y-2 text-[13px] text-[#57534E]">
                <p>
                  {activeId === 'gmail'
                    ? 'Hi Maya — attaching the executed agreement below for final sign-off.'
                    : activeId === 'excel'
                      ? 'Here is the updated Q4 vendor invoice ledger with row 412 verified:'
                      : 'Dropping the latest technical spec right into our thread:'}
                </p>

                <div
                  className={`mt-3 flex h-14 items-center justify-between rounded-[10px] border border-dashed px-3.5 transition-all ${
                    stepIdx === 2
                      ? 'border-[#15803D]/45 bg-[#EEF5F0] text-[#15803D]'
                      : 'border-[rgba(20,20,19,0.16)] bg-[#FAF8F5] text-[#8C877E]'
                  }`}
                >
                  {stepIdx === 2 ? (
                    <span className="flex items-center gap-2 text-[12.5px] font-medium">
                      <Check className="h-4 w-4" />
                      Attached{' '}
                      {activeId === 'excel'
                        ? 'Q4_Vendor_Ledger.xlsx'
                        : activeId === 'slack'
                          ? 'design_fundamentals.md'
                          : 'Signed_Vendor_Agreement.pdf'}
                    </span>
                  ) : (
                    <span className="text-[12px]">Drop file here to attach — no Finder needed</span>
                  )}
                  <span className="font-mono text-[10.5px]">
                    {stepIdx === 2 ? 'Dropped' : 'Waiting'}
                  </span>
                </div>
              </div>
            </div>
          )}

          {/* Floating Fi/o Spotlight Overlay over the Mac Stage */}
          {activeId !== 'mcp' && (
            <div
              className={`mx-auto mt-5 max-w-[540px] rounded-[14px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] p-3 text-left shadow-2xl transition-all duration-300 ${
                stepIdx === 2 ? 'translate-y-1 opacity-40' : 'translate-y-0 opacity-100'
              }`}
            >
              <div className="flex items-center justify-between border-b border-[rgba(20,20,19,0.08)] pb-2">
                <div className="flex items-center gap-2.5">
                  <Wordmark size="sm" />
                  <span className="text-[14px] text-[#141413]">
                    {activeId === 'gmail'
                      ? stepIdx === 0
                        ? 'ven|'
                        : 'vendor agreement'
                      : activeId === 'excel'
                        ? stepIdx === 0
                          ? 'Listening…'
                          : '8849'
                        : stepIdx === 0
                          ? 'design|'
                          : 'design_fundamentals.md'}
                  </span>
                </div>
                <span
                  className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] ${
                    activeId === 'excel' && stepIdx === 0
                      ? 'bg-[#1D4ED8]/15 text-[#1D4ED8]'
                      : 'bg-[#F2EFE9] text-[#57534E]'
                  }`}
                >
                  <Mic className="h-3 w-3" /> {active.hotkeyLabel}
                </span>
              </div>

              <div className="mt-2 flex items-center justify-between rounded-[9px] bg-white px-3 py-2 shadow-xs">
                <div className="flex min-w-0 items-center gap-2.5">
                  {activeId === 'excel' ? (
                    <FileSpreadsheet className="h-4 w-4 shrink-0 text-[#15803D]" />
                  ) : (
                    <FileText className="h-4 w-4 shrink-0 text-[#1D4ED8]" />
                  )}
                  <div className="min-w-0">
                    <div className="truncate text-[13px] font-medium text-[#141413]">
                      {activeId === 'excel'
                        ? 'Q4_Vendor_Ledger.xlsx'
                        : activeId === 'slack'
                          ? 'design_fundamentals.md'
                          : 'Signed_Vendor_Agreement.pdf'}
                    </div>
                    <div className="truncate text-[11px] text-[#8C877E]">
                      {activeId === 'excel'
                        ? 'Sheet1 · Row 412 · Invoice_ID: 8849'
                        : activeId === 'slack'
                          ? 'sakar/Filo · Design craft rules'
                          : 'Documents/Contracts · Page 1'}
                    </div>
                  </div>
                </div>
                <span className="rounded bg-[#F2EFE9] px-2 py-0.5 font-mono text-[10.5px] text-[#57534E]">
                  {stepIdx === 2 ? 'Dragging…' : '1st-click drag'}
                </span>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Interactive 3-Step Visual Playbook */}
      <div className="mt-6 grid gap-3 md:grid-cols-3">
        {active.steps.map((desc, idx) => {
          const current = idx === stepIdx
          return (
            <button
              key={desc}
              type="button"
              onClick={() => {
                setPlaying(false)
                setStepIdx(idx as 0 | 1 | 2)
              }}
              className={`rounded-[14px] border p-4 text-left transition ${
                current
                  ? 'border-[#1D4ED8]/45 bg-white shadow-xs'
                  : 'border-[rgba(20,20,19,0.08)] bg-white/55 hover:bg-white'
              }`}
            >
              <div className="flex items-center justify-between">
                <span
                  className={`font-mono text-[11px] font-medium ${
                    current ? 'text-[#1D4ED8]' : 'text-[#8C877E]'
                  }`}
                >
                  Step 0{idx + 1}
                </span>
                {current && <span className="h-1.5 w-1.5 rounded-full bg-[#1D4ED8]" />}
              </div>
              <p className="mt-2 text-[13.5px] leading-[1.55] text-[#141413]">{desc}</p>
            </button>
          )
        })}
      </div>
    </div>
  )
}
