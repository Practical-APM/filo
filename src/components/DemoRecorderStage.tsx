import { useEffect, useState } from 'react'
import {
  Check,
  FileSpreadsheet,
  FileText,
  GripVertical,
  Hash,
  Image as ImageIcon,
  Inbox,
  Lock,
  Mail,
  Mic,
  Paperclip,
  RotateCw,
  Send,
  Sparkles,
  Terminal,
} from 'lucide-react'
import { Wordmark } from './Wordmark'

export type DemoSceneId = 'gmail' | 'excel' | 'ocr' | 'mcp'

interface MockHit {
  id: string
  filename: string
  ext: 'pdf' | 'xlsx' | 'md' | 'png'
  meta: string
  cellVal?: string
}

const SCENE_RESULTS: Record<'gmail' | 'excel' | 'ocr', MockHit[]> = {
  gmail: [
    {
      id: 'g1',
      filename: 'Signed_Vendor_Agreement_2026.pdf',
      ext: 'pdf',
      meta: 'Documents/Contracts · 1.4 MB',
    },
    {
      id: 'g2',
      filename: 'Vendor_Security_Questionnaire.xlsx',
      ext: 'xlsx',
      meta: 'Documents/Compliance · 410 KB',
    },
  ],
  excel: [
    {
      id: 'e1',
      filename: 'Q4_Vendor_Ledger.xlsx',
      ext: 'xlsx',
      meta: 'Sheet1 · Row 412 · Invoice_ID',
      cellVal: '8849',
    },
    {
      id: 'e2',
      filename: 'Accounts_Payable_Dec.xlsx',
      ext: 'xlsx',
      meta: 'Finance/Ledgers · 2.1 MB',
    },
  ],
  ocr: [
    {
      id: 'o1',
      filename: 'IMG_4821.png',
      ext: 'png',
      meta: 'Desktop/Receipts · OCR · STARBUCKS COFFEE · RECEIPT 6194',
    },
    {
      id: 'o2',
      filename: 'scan_009.pdf',
      ext: 'pdf',
      meta: 'Downloads · Page 1 (OCR) · VENDOR CONTRACT 7742',
    },
  ],
}

function hitPalette(ext: MockHit['ext']) {
  if (ext === 'xlsx') return 'bg-[#EEF5F0] text-[#15803D]'
  if (ext === 'pdf') return 'bg-[#EFF6FF] text-[#1D4ED8]'
  if (ext === 'png') return 'bg-[#FEF6E8] text-[#B45309]'
  return 'bg-[#F2EFE9] text-[#57534E]'
}

function HitIcon({ ext, small = false }: { ext: MockHit['ext']; small?: boolean }) {
  const cls = small ? 'h-4 w-4' : 'h-[18px] w-[18px]'
  if (ext === 'xlsx') return <FileSpreadsheet className={cls} />
  if (ext === 'png') return <ImageIcon className={cls} />
  return <FileText className={cls} />
}

/** Realistic macOS Dock modeled cleanly after Apple's native Sonoma/Sequoia Dock. */
function MacDockBar({
  scene,
  onSelectScene,
}: {
  scene: DemoSceneId
  onSelectScene?: (id: DemoSceneId) => void
}) {
  const appCls =
    'relative flex h-[38px] w-[38px] items-center justify-center rounded-[9.5px] shadow-[0_4px_10px_rgba(0,0,0,0.42),inset_0_1px_0.5px_rgba(255,255,255,0.45)] transition-transform duration-200'

  return (
    <div
      data-testid="macos-dock-bar"
      className="absolute bottom-2 left-1/2 z-20 flex -translate-x-1/2 items-end gap-[7px] rounded-[18px] border border-white/22 bg-[#1D1C1E]/76 px-2.5 pt-1.5 pb-[10px] backdrop-blur-2xl shadow-[0_14px_34px_rgba(0,0,0,0.52),inset_0_1px_0_rgba(255,255,255,0.16)]"
    >
      {/* Finder */}
      <div className={`${appCls} overflow-hidden bg-gradient-to-b from-[#6CC4FF] to-[#136EE6]`}>
        <svg viewBox="0 0 38 38" className="h-full w-full">
          <path d="M20 0h18v38H18.5c-2.6-6.2-2.8-13.5-1.2-19.5h3.2C18.8 12.2 18.8 5.8 20 0Z" fill="#EFF6FF" />
          <path d="M12.5 11.5v3M25.5 11.5v3" stroke="#1E293B" strokeWidth="2.1" strokeLinecap="round" />
          <path d="M11 24.5c3.5 4.2 12.5 4.2 16 0" fill="none" stroke="#1E293B" strokeWidth="2" strokeLinecap="round" />
        </svg>
        <span className="absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full bg-white/85" />
      </div>

      {/* Safari */}
      <div className={`${appCls} bg-gradient-to-b from-white to-[#EAEFF5]`}>
        <svg viewBox="0 0 38 38" className="h-[30px] w-[30px]">
          <defs>
            <linearGradient id="safariBg" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="#3AB7FF" />
              <stop offset="100%" stopColor="#1463DF" />
            </linearGradient>
          </defs>
          <circle cx="19" cy="19" r="15" fill="url(#safariBg)" />
          <circle cx="19" cy="19" r="13.2" fill="none" stroke="#FFFFFF" strokeOpacity="0.45" strokeWidth="0.9" strokeDasharray="1.5 2.4" />
          <polygon points="19,19 26.5,11.5 21,21" fill="#EF4444" />
          <polygon points="19,19 11.5,26.5 17,17" fill="#FFFFFF" />
        </svg>
      </div>

      {/* Messages */}
      <div className={`${appCls} bg-gradient-to-b from-[#69F07E] to-[#1EB639]`}>
        <svg viewBox="0 0 38 38" className="h-[24px] w-[24px]">
          <path
            d="M19 7C11.3 7 5 11.9 5 18c0 3.2 1.7 6.1 4.4 8.1-.4 2.1-1.3 3.7-2 4.6 2.5-.2 5-1.1 6.7-2.2 1.5.4 3.2.6 4.9.6 7.7 0 14-4.9 14-11S26.7 7 19 7Z"
            fill="#FFFFFF"
          />
        </svg>
      </div>

      {/* Calendar (Fri 18) */}
      <div className={`${appCls} flex-col overflow-hidden bg-white`}>
        <span className="flex h-[10px] w-full items-center justify-center bg-[#EF4444] text-[6.5px] font-bold tracking-[0.06em] text-white">
          FRI
        </span>
        <span className="flex flex-1 items-center justify-center text-[17px] leading-none font-semibold text-[#18181B]">
          18
        </span>
      </div>

      {/* System Settings */}
      <div className={`${appCls} bg-gradient-to-b from-[#D4D6DC] to-[#8C9099]`}>
        <svg viewBox="0 0 38 38" className="h-[26px] w-[26px]">
          <circle cx="19" cy="19" r="10.5" fill="none" stroke="#3F424A" strokeWidth="3.5" strokeDasharray="3.2 2.2" />
          <circle cx="19" cy="19" r="6" fill="#555861" />
          <circle cx="19" cy="19" r="3" fill="#CBD0D8" />
        </svg>
      </div>

      <span className="mx-[2px] h-[28px] w-[1px] self-center bg-white/22" />

      {/* 1. Chrome (Emails) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('gmail')}
        title="Emails"
        className={`${appCls} bg-white ${
          scene === 'gmail' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 38 38" className="h-[30px] w-[30px]">
          <path d="M19 4a15 15 0 0 1 13.6 8.7H19Z" fill="#EA4335" />
          <path d="M32.6 12.7A15 15 0 0 1 19 34l6.5-11.3H19Z" fill="#FBBC05" />
          <path d="M19 34A15 15 0 0 1 5.4 12.7L12.5 24l6.5-11.3Z" fill="#34A853" />
          <circle cx="19" cy="19" r="6.8" fill="#FFFFFF" />
          <circle cx="19" cy="19" r="5.3" fill="#1A73E8" />
        </svg>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'gmail' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* 2. Slack (Team Chats) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('excel')}
        title="Team Chats"
        className={`${appCls} bg-white ${
          scene === 'excel' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 38 38" className="h-[25px] w-[25px]">
          <rect x="8" y="13" width="9" height="4" rx="2" fill="#36C5F0" />
          <rect x="13" y="6" width="4" height="9" rx="2" fill="#36C5F0" />
          <rect x="21" y="6" width="4" height="9" rx="2" fill="#2EB67D" />
          <rect x="21" y="13" width="9" height="4" rx="2" fill="#2EB67D" />
          <rect x="21" y="21" width="9" height="4" rx="2" fill="#ECB22E" />
          <rect x="21" y="23" width="4" height="9" rx="2" fill="#ECB22E" />
          <rect x="13" y="23" width="4" height="9" rx="2" fill="#E01E5A" />
          <rect x="8" y="21" width="9" height="4" rx="2" fill="#E01E5A" />
        </svg>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'excel' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* 3. Notes & Scans (Screenshots & Scans) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('ocr')}
        title="Screenshots & Scans"
        className={`${appCls} flex-col overflow-hidden bg-white ${
          scene === 'ocr' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <span className="h-[9px] w-full bg-gradient-to-b from-[#FCD34D] to-[#F59E0B]" />
        <span className="flex w-full flex-1 flex-col justify-center gap-[3.5px] bg-[#FFFDF8] px-1.5">
          <span className="h-[1px] w-full bg-[#E5E0D5]" />
          <span className="h-[1px] w-full bg-[#E5E0D5]" />
          <span className="h-[1px] w-3/4 bg-[#E5E0D5]" />
        </span>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'ocr' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* 4. Cursor / Code Editor (AI Tools & Notes) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('mcp')}
        title="AI Tools & Notes"
        className={`${appCls} bg-gradient-to-b from-[#27272B] to-[#111114] ring-1 ring-white/15 ${
          scene === 'mcp' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 38 38" className="h-[24px] w-[24px]">
          <polygon points="19,6 30,12.5 30,25.5 19,32 8,25.5 8,12.5" fill="#1F2937" stroke="#93C5FD" strokeWidth="1.2" />
          <polygon points="19,6 30,12.5 19,19 8,12.5" fill="#60A5FA" fillOpacity="0.85" />
          <polygon points="19,19 30,12.5 30,25.5 19,32" fill="#2563EB" fillOpacity="0.9" />
        </svg>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'mcp' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* Microsoft Excel */}
      <div className={`${appCls} bg-gradient-to-b from-[#E8F5EE] to-[#CBEAD7]`}>
        <svg viewBox="0 0 38 38" className="h-[26px] w-[26px]">
          <rect x="11" y="6" width="21" height="26" rx="3" fill="#21A366" />
          <rect x="11" y="19" width="21" height="13" rx="2" fill="#107C41" />
          <rect x="5" y="11" width="15" height="16" rx="2.5" fill="#185C37" />
          <text x="12.5" y="23" textAnchor="middle" fill="#FFFFFF" fontSize="11" fontWeight="700" fontFamily="sans-serif">
            X
          </text>
        </svg>
      </div>

      <span className="mx-[2px] h-[28px] w-[1px] self-center bg-white/22" />

      {/* macOS Trash */}
      <div className={`${appCls} bg-gradient-to-b from-white/15 to-white/5 ring-1 ring-white/18`}>
        <svg viewBox="0 0 38 38" className="h-[28px] w-[28px]">
          <ellipse cx="19" cy="10" rx="8.5" ry="2.2" fill="#D1D5DB" fillOpacity="0.85" />
          <path d="M10.5 10l1.8 19.5c.2 1.4 3.2 2.3 6.7 2.3s6.5-.9 6.7-2.3L27.5 10Z" fill="#9CA3AF" fillOpacity="0.55" stroke="#E5E7EB" strokeOpacity="0.7" strokeWidth="1" />
          <path d="M15 14l.8 14M19 14v14M23 14l-.8 14" stroke="#E5E7EB" strokeOpacity="0.45" strokeWidth="1.2" strokeLinecap="round" />
        </svg>
      </div>
    </div>
  )
}

export function DemoRecorderStage({
  scene,
  autoPlay = false,
  paused = false,
  onSelectScene,
}: {
  scene: DemoSceneId
  autoPlay?: boolean
  paused?: boolean
  onSelectScene?: (id: DemoSceneId) => void
}) {
  const [hotkeyHud, setHotkeyHud] = useState<string | null>(null)
  const [overlayOpen, setOverlayOpen] = useState(false)
  const [query, setQuery] = useState('')
  const [voiceActive, setVoiceActive] = useState(false)
  const [voicePolishing, setVoicePolishing] = useState(false)
  const [selectedIdx, setSelectedIdx] = useState(0)
  const [draggingFile, setDraggingFile] = useState<MockHit | null>(null)
  const [cursorPos, setCursorPos] = useState({ x: 840, y: 420 })
  const [cursorClicking, setCursorClicking] = useState(false)
  const [dropHover, setDropHover] = useState(false)
  const [attachedFile, setAttachedFile] = useState<string | null>(null)
  const [mcpStep, setMcpStep] = useState<0 | 1 | 2 | 3>(0)
  const [cycle, setCycle] = useState(0)

  useEffect(() => {
    ;(window as unknown as Record<string, unknown>).__DEMO_API__ = {
      flashHotkey: (combo: string) => {
        setHotkeyHud(combo)
        window.setTimeout(() => setHotkeyHud(null), 850)
      },
      openOverlay: () => setOverlayOpen(true),
      closeOverlay: () => {
        setOverlayOpen(false)
        setDraggingFile(null)
        setDropHover(false)
      },
      setQuery: (q: string) => setQuery(q),
      setVoiceState: (listening: boolean, polishing = false) => {
        setVoiceActive(listening)
        setVoicePolishing(polishing)
      },
      setSelectedIdx: (idx: number) => setSelectedIdx(idx),
      startDragFile: (file: MockHit | null) => setDraggingFile(file),
      setDropHover: (hover: boolean) => setDropHover(hover),
      attachFile: (name: string | null) => setAttachedFile(name),
      setMcpStep: (step: 0 | 1 | 2 | 3) => setMcpStep(step),
    }
  }, [])

  // Clean repeating workflow loop for whichever scroll chapter is active
  useEffect(() => {
    if (!autoPlay) return

    const timers: number[] = []
    const at = (ms: number, fn: () => void) => {
      timers.push(window.setTimeout(fn, ms))
    }

    setHotkeyHud(null)
    setOverlayOpen(false)
    setQuery('')
    setVoiceActive(false)
    setVoicePolishing(false)
    setSelectedIdx(0)
    setDraggingFile(null)
    setCursorClicking(false)
    setDropHover(false)
    setAttachedFile(null)
    setMcpStep(0)

    if (paused) {
      if (scene === 'mcp') {
        setMcpStep(3)
      } else {
        setOverlayOpen(true)
        setQuery(scene === 'gmail' ? 'vendor' : scene === 'excel' ? '8849' : 'starbucks 6194')
      }
      return () => timers.forEach(window.clearTimeout)
    }

    if (scene === 'gmail') {
      setCursorPos({ x: 780, y: 430 })
      at(200, () => setHotkeyHud('⌥ Space'))
      at(480, () => setOverlayOpen(true))
      at(900, () => setHotkeyHud(null))
      at(950, () => setQuery('ven'))
      at(1180, () => setQuery('vendor'))
      at(1750, () => setCursorPos({ x: 470, y: 222 }))
      at(2250, () => {
        setCursorClicking(true)
        setDraggingFile(SCENE_RESULTS.gmail[0])
      })
      at(2450, () => setCursorPos({ x: 645, y: 475 }))
      at(2850, () => setDropHover(true))
      at(3350, () => {
        setCursorClicking(false)
        setDraggingFile(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile(SCENE_RESULTS.gmail[0].filename)
      })
      at(5100, () => setCycle((c) => c + 1))
    } else if (scene === 'excel') {
      setCursorPos({ x: 740, y: 460 })
      at(200, () => setHotkeyHud('⌥ ⇧ Space'))
      at(480, () => {
        setOverlayOpen(true)
        setVoiceActive(true)
      })
      at(920, () => setHotkeyHud(null))
      at(1450, () => {
        setVoiceActive(false)
        setVoicePolishing(true)
      })
      at(1750, () => {
        setVoicePolishing(false)
        setQuery('8849')
      })
      at(2150, () => setCursorPos({ x: 470, y: 222 }))
      at(2550, () => {
        setCursorClicking(true)
        setDraggingFile(SCENE_RESULTS.excel[0])
      })
      at(2750, () => setCursorPos({ x: 520, y: 495 }))
      at(3100, () => setDropHover(true))
      at(3550, () => {
        setCursorClicking(false)
        setDraggingFile(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile(SCENE_RESULTS.excel[0].filename)
      })
      at(5200, () => setCycle((c) => c + 1))
    } else if (scene === 'ocr') {
      setCursorPos({ x: 760, y: 480 })
      at(200, () => setHotkeyHud('⌥ Space'))
      at(480, () => setOverlayOpen(true))
      at(900, () => setHotkeyHud(null))
      at(950, () => setQuery('starb'))
      at(1180, () => setQuery('starbucks 6194'))
      at(1780, () => setCursorPos({ x: 470, y: 222 }))
      at(2280, () => {
        setCursorClicking(true)
        setDraggingFile(SCENE_RESULTS.ocr[0])
      })
      at(2480, () => setCursorPos({ x: 590, y: 485 }))
      at(2880, () => setDropHover(true))
      at(3380, () => {
        setCursorClicking(false)
        setDraggingFile(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile(SCENE_RESULTS.ocr[0].filename)
      })
      at(5150, () => setCycle((c) => c + 1))
    } else {
      setCursorPos({ x: 820, y: 420 })
      at(260, () => setHotkeyHud('filo --mcp'))
      at(620, () => setMcpStep(1))
      at(1050, () => setHotkeyHud(null))
      at(1500, () => setMcpStep(2))
      at(2350, () => setMcpStep(3))
      at(5100, () => setCycle((c) => c + 1))
    }

    return () => timers.forEach(window.clearTimeout)
  }, [scene, cycle, autoPlay, paused])

  const allHits =
    scene === 'mcp' ? [] : SCENE_RESULTS[scene === 'gmail' ? 'gmail' : scene === 'excel' ? 'excel' : 'ocr']
  const filteredHits = !query.trim()
    ? []
    : allHits.filter((item) => {
        const hay = `${item.filename} ${item.meta} ${item.cellVal ?? ''}`.toLowerCase()
        const q = query.trim().toLowerCase()
        return q.split(/\s+/).some((tok) => tok.length >= 2 && hay.includes(tok))
      })

  const visibleHits = overlayOpen ? filteredHits.slice(0, 2) : []

  const appName =
    scene === 'gmail'
      ? 'Mail & Chrome'
      : scene === 'excel'
        ? 'Team Chat'
        : scene === 'ocr'
          ? 'Notes & Scans'
          : 'Code Editor'

  return (
    <div
      data-testid="demo-recorder-stage"
      className="relative h-[680px] w-[1120px] overflow-hidden bg-gradient-to-br from-[#2C2824] via-[#221F1C] to-[#171513] select-none"
    >
      {/* Subtle Desktop Ambient Glow */}
      <div
        className="pointer-events-none absolute -top-24 -left-24 h-[480px] w-[480px] rounded-full opacity-25 blur-3xl"
        style={{ background: 'radial-gradient(circle, #1D4ED8 0%, transparent 70%)' }}
      />
      <div
        className="pointer-events-none absolute -right-24 -bottom-24 h-[420px] w-[420px] rounded-full opacity-20 blur-3xl"
        style={{ background: 'radial-gradient(circle, #DBEAFE 0%, transparent 70%)' }}
      />

      {/* macOS Top Menu Bar */}
      <div className="relative z-20 flex h-7 items-center justify-between bg-[#141413]/92 px-4 text-[12px] text-[#FAF8F5]/85 backdrop-blur-md">
        <div className="flex items-center gap-4">
          <span className="text-[13px] font-semibold"></span>
          <span className="font-semibold tracking-[-0.01em]">{appName}</span>
          <span className="text-[#FAF8F5]/55">File</span>
          <span className="text-[#FAF8F5]/55">Edit</span>
          <span className="text-[#FAF8F5]/55">View</span>
          <span className="text-[#FAF8F5]/55">Window</span>
        </div>
        <div className="flex items-center gap-3.5 text-[12px]">
          <img
            src="/filo-logo.png"
            alt="Fi/o"
            className="h-3.5 w-3.5 brightness-0 invert opacity-90"
          />
          <span className="text-[#FAF8F5]/65">Fri 11:29 AM</span>
        </div>
      </div>

      {/* Main Active Application Window */}
      <div
        key={scene}
        className="relative z-10 mx-auto mt-3 h-[568px] w-[1044px] overflow-hidden rounded-[14px] border border-white/15 bg-white shadow-[0_30px_84px_rgba(0,0,0,0.45)]"
      >
        {/* Scene 1: Emails */}
        {scene === 'gmail' && (
          <div className="flex h-full flex-col bg-[#F6F8FC]">
            <div className="flex h-10 items-center justify-between border-b border-[#E1E3E1] bg-[#DFE3EA] px-3">
              <div className="flex items-center gap-2">
                <span className="h-3 w-3 rounded-full bg-[#FF5F57]" />
                <span className="h-3 w-3 rounded-full bg-[#FEBC2E]" />
                <span className="h-3 w-3 rounded-full bg-[#28C840]" />
                <div className="ml-3 flex items-center gap-2 rounded-t-[8px] bg-[#F6F8FC] px-3.5 py-1.5 text-[12.5px] font-medium text-[#1F1F1F]">
                  <Mail className="h-3.5 w-3.5 text-[#1D4ED8]" />
                  Inbox — Vendor Contract Renewal
                </div>
              </div>
              <div className="flex w-[380px] items-center gap-2 rounded-full bg-white px-3.5 py-1 text-[12px] text-[#5F6368]">
                <Lock className="h-3 w-3 text-[#15803D]" />
                <span>mail.northwind.io/inbox</span>
              </div>
              <RotateCw className="mr-2 h-3.5 w-3.5 text-[#5F6368]" />
            </div>

            <div className="flex flex-1 overflow-hidden">
              <div className="w-[180px] border-r border-[#E8EAED] bg-[#F6F8FC] p-4 text-[13px] text-[#444746]">
                <div className="mb-4 inline-flex items-center gap-2 rounded-[14px] bg-[#DBEAFE] px-4 py-2.5 font-medium text-[#1E3A8A]">
                  Compose
                </div>
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between rounded-full bg-[#EFF6FF] px-3 py-1.5 font-medium text-[#1D4ED8]">
                    <span className="flex items-center gap-2">
                      <Inbox className="h-3.5 w-3.5" /> Inbox
                    </span>
                    <span className="text-[11px]">14</span>
                  </div>
                  <div className="px-3 py-1 text-[#5F6368]">Starred</div>
                  <div className="px-3 py-1 text-[#5F6368]">Sent</div>
                  <div className="px-3 py-1 text-[#5F6368]">Drafts</div>
                </div>
              </div>

              <div className="relative flex-1 bg-white p-5">
                <div className="space-y-2.5 text-[13px] text-[#5F6368] opacity-55">
                  <div className="flex justify-between border-b border-[#F1F3F4] pb-2">
                    <span className="font-medium text-[#1F1F1F]">Maya Chen</span>
                    <span>Can you send over the signed vendor agreement today?</span>
                    <span>10:42 AM</span>
                  </div>
                  <div className="flex justify-between border-b border-[#F1F3F4] pb-2">
                    <span className="font-medium text-[#1F1F1F]">Finance Ops</span>
                    <span>Q4 Ledger Reconciliation — Northwind invoice ID</span>
                    <span>9:15 AM</span>
                  </div>
                </div>

                <div
                  data-testid="gmail-compose-dropzone"
                  className={`absolute right-6 bottom-5 w-[560px] overflow-hidden rounded-[12px] border bg-white shadow-[0_12px_36px_rgba(20,20,19,0.14)] transition-all duration-150 ${
                    dropHover
                      ? 'border-2 border-[#1D4ED8] ring-4 ring-[#1D4ED8]/15'
                      : 'border-[#DADCE0]'
                  }`}
                >
                  <div className="flex items-center justify-between bg-[#F2F6FC] px-4 py-2.5 text-[13px] font-medium text-[#1F1F1F]">
                    <span>New Reply</span>
                    <span className="text-[11.5px] text-[#5F6368]">Draft saved</span>
                  </div>
                  <div className="divide-y divide-[#F1F3F4] px-4 text-[13px]">
                    <div className="py-2 text-[#5F6368]">
                      To <span className="ml-2 text-[#1F1F1F]">maya@northwind.io</span>
                    </div>
                    <div className="py-2 font-medium text-[#1F1F1F]">
                      Q4 Vendor Agreement — Signed Copy
                    </div>
                  </div>
                  <div className="min-h-[144px] px-4 py-3 text-[13.5px] leading-[1.6] text-[#1F1F1F]">
                    <p>Hi Maya,</p>
                    <p className="mt-1.5">
                      Attaching the countersigned 2026 vendor agreement right below:
                    </p>

                    <div className="mt-4">
                      {attachedFile ? (
                        <div className="inline-flex items-center gap-2.5 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3.5 py-2 text-[13px] font-medium text-[#141413]">
                          <FileText className="h-4 w-4 text-[#1D4ED8]" />
                          <span>{attachedFile}</span>
                          <span className="font-mono text-[11px] text-[#15803D]">1.4 MB · Attached</span>
                          <Check className="h-3.5 w-3.5 text-[#15803D]" />
                        </div>
                      ) : (
                        <div
                          className={`flex h-11 items-center gap-2 rounded-[8px] border border-dashed px-3.5 text-[13px] transition ${
                            dropHover
                              ? 'border-[#1D4ED8] bg-[#EFF6FF] text-[#1D4ED8]'
                              : 'border-[#DADCE0] bg-[#FAFBFD] text-[#8C877E]'
                          }`}
                        >
                          <Paperclip className="h-3.5 w-3.5" />
                          {dropHover
                            ? 'Release to attach Signed_Vendor_Agreement_2026.pdf'
                            : 'Drop file here to attach…'}
                        </div>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center justify-between border-t border-[#F1F3F4] px-4 py-2.5">
                    <span className="inline-flex items-center gap-1.5 rounded-full bg-[#1D4ED8] px-4 py-1.5 text-[13px] font-medium text-white">
                      <Send className="h-3 w-3" /> Send
                    </span>
                    <Paperclip className="h-4 w-4 text-[#5F6368]" />
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Scene 2: Team Chats */}
        {scene === 'excel' && (
          <div className="flex h-full bg-white text-[#1D1C1D]">
            <div className="w-[215px] bg-[#1E293B] p-4 text-[#CBD5E1]">
              <div className="mb-5 text-[15.5px] font-semibold text-white">Northwind Team</div>
              <div className="text-[11px] uppercase tracking-[0.06em] text-white/50">Channels</div>
              <div className="mt-2 space-y-1 text-[13.5px]">
                <div className="flex items-center gap-1.5 rounded-[6px] bg-[#1D4ED8] px-2.5 py-1.5 font-medium text-white">
                  <Hash className="h-3.5 w-3.5" /> finance-ops
                </div>
                <div className="flex items-center gap-1.5 px-2.5 py-1 opacity-75">
                  <Hash className="h-3.5 w-3.5" /> legal-reviews
                </div>
                <div className="flex items-center gap-1.5 px-2.5 py-1 opacity-75">
                  <Hash className="h-3.5 w-3.5" /> product-launch
                </div>
              </div>
            </div>

            <div className="flex flex-1 flex-col">
              <div className="flex h-12 items-center justify-between border-b border-[#E8E8E8] px-5">
                <div className="flex items-center gap-1.5 text-[15.5px] font-semibold">
                  <Hash className="h-4 w-4 text-[#616061]" /> finance-ops
                </div>
                <span className="text-[12.5px] text-[#616061]">8 members</span>
              </div>

              <div className="flex-1 space-y-4 p-6 text-[14.5px]">
                <div className="flex gap-3">
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[7px] bg-[#EEF5F0] text-[12.5px] font-semibold text-[#15803D]">
                    AL
                  </div>
                  <div>
                    <div className="font-semibold">
                      Alex Lin <span className="ml-1.5 text-[11.5px] font-normal text-[#616061]">11:24 AM</span>
                    </div>
                    <p className="mt-1 text-[#1D1C1D]">
                      Which spreadsheet holds invoice <code className="rounded bg-[#F2EFE9] px-1.5 py-0.5 font-mono text-[13px]">8849</code> from December? Audit needs the file.
                    </p>
                  </div>
                </div>
              </div>

              <div className="p-6 pt-0">
                <div
                  data-testid="slack-composer-dropzone"
                  className={`rounded-[12px] border p-4 transition-all ${
                    dropHover
                      ? 'border-2 border-[#1D4ED8] bg-[#EFF6FF]/45'
                      : 'border-[#C7C7C7] bg-white'
                  }`}
                >
                  <div className="text-[14px] text-[#1D1C1D]">
                    Here is the workbook — invoice 8849 is right on Sheet1, Row 412:
                  </div>
                  <div className="mt-3">
                    {attachedFile ? (
                      <div className="inline-flex items-center gap-2 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3.5 py-2 text-[13px] font-medium text-[#141413]">
                        <FileSpreadsheet className="h-4 w-4 text-[#15803D]" />
                        <span>{attachedFile}</span>
                        <span className="font-mono text-[11px] text-[#15803D]">Sheet1 · Row 412 · Ready</span>
                      </div>
                    ) : (
                      <div className="flex h-11 items-center gap-2 rounded-[8px] border border-dashed border-[#D0D0D0] px-3.5 text-[13px] text-[#8C877E]">
                        <Paperclip className="h-3.5 w-3.5" />
                        {dropHover ? 'Drop Q4_Vendor_Ledger.xlsx into chat' : 'Drop spreadsheet here to share in #finance-ops'}
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Scene 3: Screenshots & Scans */}
        {scene === 'ocr' && (
          <div className="flex h-full bg-[#FAF8F5] text-[#141413]">
            <div className="w-[215px] border-r border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/75 p-4">
              <div className="mb-5 flex items-center gap-2 text-[14.5px] font-semibold">
                <Sparkles className="h-4 w-4 text-[#1D4ED8]" /> Expenses &amp; Scans
              </div>
              <div className="space-y-1.5 text-[13px] text-[#57534E]">
                <div className="rounded-[8px] bg-white px-3 py-2 font-medium text-[#141413] shadow-xs">
                  December coffee receipt
                </div>
                <div className="px-3 py-1.5">Signed paper scan</div>
                <div className="px-3 py-1.5">Travel reimbursement</div>
              </div>
            </div>

            <div className="flex flex-1 flex-col justify-between p-8">
              <div className="mx-auto w-full max-w-[600px] space-y-2 text-center">
                <h3 className="font-editorial text-[34px] leading-[1.1] text-[#141413]">
                  Find photos by words inside them.
                </h3>
                <p className="text-[14px] text-[#57534E]">
                  Even unnamed screenshots like IMG_4821.png match from printed text.
                </p>
              </div>

              <div
                data-testid="claude-composer-dropzone"
                className={`mx-auto w-full max-w-[650px] rounded-[16px] border bg-white p-5 shadow-sm transition-all ${
                  dropHover
                    ? 'border-2 border-[#1D4ED8] ring-4 ring-[#1D4ED8]/12'
                    : 'border-[rgba(20,20,19,0.12)]'
                }`}
              >
                <div className="text-[14.5px] text-[#141413]">
                  Add the receipt photo from Starbucks #6194 to my expense report:
                </div>
                <div className="mt-3.5">
                  {attachedFile ? (
                    <div className="inline-flex items-center gap-2.5 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3.5 py-2 text-[13px] font-medium text-[#141413]">
                      <ImageIcon className="h-4 w-4 text-[#B45309]" />
                      <span>{attachedFile}</span>
                      <span className="font-mono text-[11px] text-[#15803D]">OCR matched · Attached</span>
                      <Check className="h-3.5 w-3.5 text-[#15803D]" />
                    </div>
                  ) : (
                    <div className="flex h-11 items-center gap-2 rounded-[8px] border border-dashed border-[rgba(20,20,19,0.15)] px-3.5 text-[13px] text-[#8C877E]">
                      <Paperclip className="h-3.5 w-3.5" />
                      {dropHover ? 'Drop IMG_4821.png here' : 'Drop receipt photo or scanned PDF here…'}
                    </div>
                  )}
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Scene 4: AI Tools & Notes */}
        {scene === 'mcp' && (
          <div className="flex h-full bg-[#161615] text-[#E7E3DC]">
            <div className="w-[240px] border-r border-white/10 bg-[#1B1B19] p-4 font-mono text-[12px]">
              <div className="mb-3 flex items-center gap-2 text-[11px] uppercase tracking-[0.08em] text-[#8C877E]">
                <Terminal className="h-3.5 w-3.5 text-[#60A5FA]" /> Local MCP
              </div>
              <div className="rounded-[10px] border border-[#15803D]/35 bg-[#15803D]/15 px-3 py-2 text-[#A7F3D0]">
                ✓ filo --mcp (stdio)
              </div>
              <div className="mt-4 space-y-1.5 text-[12px] text-[#8C877E]">
                <div className="text-[#FAF8F5]">Available locally:</div>
                <div>• search_local_files</div>
                <div>• get_file_handle</div>
              </div>
            </div>

            <div className="flex flex-1 flex-col justify-between p-6">
              <div className="space-y-4">
                <div className="ml-auto max-w-[500px] rounded-[12px] bg-[#2B2926] px-4 py-3 text-[14px] text-[#FAF8F5]">
                  Find our onboarding spacing ergonomics notes using meaning search.
                </div>

                {mcpStep >= 1 && (
                  <div className="max-w-[680px] rounded-[12px] border border-white/10 bg-[#1E1E1C] p-4 font-mono text-[12.5px]">
                    <div className="flex items-center justify-between text-[#8C877E]">
                      <span>
                        → tool call: <span className="text-[#FAF8F5]">search_local_files</span>(
                        <span className="text-[#60A5FA]">&quot;onboarding ergonomics&quot;</span>)
                      </span>
                      <span className="text-[#A7F3D0]">23.4 ms</span>
                    </div>
                    {mcpStep >= 2 && (
                      <pre className="mt-2.5 rounded-[8px] bg-black/35 p-3 text-[12px] text-[#A7F3D0]">
{`{
  "filename": "design_fundamentals.md",
  "matchType": "semantic",
  "snippet": "Minimalist overlay craft, onboarding ergonomics, zero clutter"
}`}
                      </pre>
                    )}
                    {mcpStep >= 3 && (
                      <div className="mt-2.5 flex items-center justify-between rounded-[8px] border border-[#15803D]/30 bg-[#15803D]/15 px-3 py-2 text-[#FAF8F5]">
                        <span>
                          get_file_handle → <span className="text-[#60A5FA]">/Users/sakar/Filo/Docs/design_fundamentals.md</span>
                        </span>
                        <span className="text-[11.5px] text-[#A7F3D0]">read-only ✓</span>
                      </div>
                    )}
                  </div>
                )}
              </div>

              <div className="rounded-[12px] border border-white/10 bg-[#1E1E1C] px-4 py-3 text-[13px] text-[#8C877E]">
                {mcpStep >= 3
                  ? '✓ Verified local read-only file handle returned — zero cloud uploads.'
                  : 'Searching locally by meaning…'}
              </div>
            </div>
          </div>
        )}
      </div>

      <MacDockBar scene={scene} onSelectScene={onSelectScene} />

      {/* Centered Crisp Fi/o Floating Overlay (max 2 results) */}
      {overlayOpen && (
        <div
          data-testid="demo-filo-overlay"
          className="absolute top-[110px] left-1/2 z-30 w-[610px] -translate-x-1/2 overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5]/[0.98] backdrop-blur-2xl shadow-[0_26px_70px_rgba(0,0,0,0.42)] transition-all duration-150"
        >
          <div className="flex h-[66px] items-center gap-3.5 px-5">
            <Wordmark size="md" />
            <div className="flex-1 text-[17px] text-[#141413]">
              {query ? (
                <span>
                  {query}
                  <span className="ml-[1px] inline-block h-4 w-[1.5px] animate-pulse bg-[#1D4ED8] align-middle" />
                </span>
              ) : voiceActive ? (
                <span className="text-[#8C877E]">Listening — speak naturally…</span>
              ) : (
                <span className="text-[#8C877E]">Search files, cells, or tap Tab to speak</span>
              )}
            </div>
            <div
              className={`flex h-8 items-center gap-1.5 rounded-full border px-3 ${
                voiceActive
                  ? 'border-[#1D4ED8]/45 bg-[#1D4ED8]/12 text-[#1D4ED8]'
                  : voicePolishing
                    ? 'border-[#1D4ED8]/25 bg-[#F2EFE9] text-[#57534E]'
                    : 'border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/85 text-[#57534E]'
              }`}
            >
              {voiceActive ? (
                <span className="flex h-4 items-center gap-[3px]">
                  {[0, 1, 2, 3, 4].map((bar) => (
                    <span
                      key={bar}
                      className="filo-wave-bar h-3.5 w-[2.5px] rounded-full bg-[#1D4ED8]"
                      style={{ animationDelay: `${bar * 0.1}s` }}
                    />
                  ))}
                </span>
              ) : voicePolishing ? (
                <span className="text-[11.5px] font-medium text-[#1D4ED8]">Polishing…</span>
              ) : (
                <>
                  <Mic className="h-3.5 w-3.5 text-[#1D4ED8]" />
                  <kbd className="font-mono text-[11px] text-[#8C877E]">Tab</kbd>
                </>
              )}
            </div>
          </div>

          {visibleHits.length > 0 && (
            <div className="space-y-1 border-t border-[rgba(20,20,19,0.08)] p-2">
              {visibleHits.map((hit, idx) => {
                const selected = idx === selectedIdx
                const isDragging = draggingFile?.id === hit.id
                return (
                  <div
                    key={hit.id}
                    data-testid={`demo-overlay-row-${idx}`}
                    className={`flex h-[56px] items-center justify-between gap-3 rounded-[10px] border px-3 transition ${
                      isDragging ? 'scale-[0.98] opacity-55' : ''
                    } ${
                      selected
                        ? 'border-[rgba(20,20,19,0.12)] bg-white shadow-xs'
                        : 'border-transparent'
                    }`}
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-3">
                      <div
                        className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] ${hitPalette(hit.ext)}`}
                      >
                        <HitIcon ext={hit.ext} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-[14px] font-medium text-[#141413]">
                          {hit.filename}
                        </div>
                        <div className="mt-0.5 flex items-center gap-1.5 text-[12px]">
                          <span className="truncate text-[#8C877E]">{hit.meta}</span>
                          {hit.cellVal && (
                            <span className="shrink-0 rounded-[5px] bg-[#E8F0FE] px-1.5 py-[1px] font-mono text-[11px] font-medium text-[#1E40AF]">
                              {hit.cellVal}
                            </span>
                          )}
                        </div>
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      {selected && (
                        <span className="rounded-[6px] bg-[#F2EFE9] px-2 py-0.5 font-mono text-[11px] text-[#57534E]">
                          ↩ Copy
                        </span>
                      )}
                      <GripVertical className="h-4 w-4 text-[#8C877E]" />
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </div>
      )}

      {/* Floating Hotkey HUD Badge */}
      {hotkeyHud && (
        <div className="absolute bottom-20 left-1/2 z-40 -translate-x-1/2 rounded-full border border-white/15 bg-[#141413]/92 px-5 py-2 font-mono text-[13px] font-medium text-[#FAF8F5] shadow-2xl backdrop-blur-md">
          {hotkeyHud}
        </div>
      )}

      {/* Dragging File Preview Ghost + Animated Cursor */}
      {draggingFile && (
        <div
          className="pointer-events-none absolute z-50 flex items-center gap-2 rounded-[10px] border border-[rgba(20,20,19,0.16)] bg-white/95 px-3 py-1.5 text-[12.5px] font-medium text-[#141413] shadow-xl backdrop-blur-md transition-all duration-300 ease-out"
          style={{ left: cursorPos.x + 14, top: cursorPos.y + 12 }}
        >
          <span
            className={
              draggingFile.ext === 'xlsx'
                ? 'text-[#15803D]'
                : draggingFile.ext === 'png'
                  ? 'text-[#B45309]'
                  : 'text-[#1D4ED8]'
            }
          >
            <HitIcon ext={draggingFile.ext} small />
          </span>
          <span>{draggingFile.filename}</span>
        </div>
      )}

      <svg
        width="24"
        height="24"
        viewBox="0 0 24 24"
        fill="none"
        className="pointer-events-none absolute z-50 drop-shadow-[0_2px_4px_rgba(0,0,0,0.45)] transition-all duration-300 ease-out"
        style={{
          left: cursorPos.x,
          top: cursorPos.y,
          transform: cursorClicking ? 'scale(0.88)' : 'scale(1)',
        }}
      >
        <path
          d="M5 3L19 12L12.5 13.8L9.8 20L5 3Z"
          fill="#141413"
          stroke="#FFFFFF"
          strokeWidth="1.6"
          strokeLinejoin="round"
        />
      </svg>
    </div>
  )
}
