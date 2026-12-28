import { useEffect, useState } from 'react'
import {
  Bell,
  Bold,
  Check,
  ChevronDown,
  FileCode2,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  GripVertical,
  Hash,
  Image as ImageIcon,
  Inbox,
  Italic,
  Lock,
  Mail,
  Menu,
  Mic,
  Paperclip,
  Plus,
  RotateCw,
  Search,
  Send,
  Settings,
  SlidersHorizontal,
  Sparkles,
  Star,
  Terminal,
  UploadCloud,
  Wifi,
} from 'lucide-react'
import { Wordmark } from './Wordmark'

export type DemoSceneId = 'gmail' | 'excel' | 'ocr' | 'dialog' | 'mcp'

interface MockHit {
  id: string
  filename: string
  ext: 'pdf' | 'xlsx' | 'md' | 'png'
  meta: string
  cellVal?: string
}

const SCENE_RESULTS: Record<'gmail' | 'excel' | 'ocr' | 'dialog', MockHit[]> = {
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
      meta: 'Desktop/Receipts · OCR · STARBUCKS #6194 · $18.40',
    },
    {
      id: 'o2',
      filename: 'scan_009.pdf',
      ext: 'pdf',
      meta: 'Downloads · Page 1 OCR · VENDOR CONTRACT 7742',
    },
  ],
  dialog: [
    {
      id: 'd1',
      filename: 'Northwind_Tuesday_Bill.pdf',
      ext: 'pdf',
      meta: 'Documents/Tax · Modified last Tue · #9941',
    },
    {
      id: 'd2',
      filename: 'Q4_Forecast_Model.xlsx',
      ext: 'xlsx',
      meta: 'Documents/Finance · Modified last Fri',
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

/** Realistic translucent macOS Dock floating cleanly over full-screen active windows. */
function MacDockBar({
  scene,
  onSelectScene,
}: {
  scene: DemoSceneId
  onSelectScene?: (id: DemoSceneId) => void
}) {
  const appCls =
    'relative flex h-[36px] w-[36px] items-center justify-center rounded-[9px] shadow-[0_4px_12px_rgba(0,0,0,0.45),inset_0_1px_0.5px_rgba(255,255,255,0.45)] transition-transform duration-200'

  return (
    <div
      data-testid="macos-dock-bar"
      className="absolute bottom-2 left-1/2 z-30 flex -translate-x-1/2 items-end gap-[7px] rounded-[17px] border border-white/25 bg-[#1C1B1E]/78 px-2.5 pt-1.5 pb-[9px] backdrop-blur-2xl shadow-[0_14px_34px_rgba(0,0,0,0.48),inset_0_1px_0_rgba(255,255,255,0.18)]"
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
        <svg viewBox="0 0 38 38" className="h-[28px] w-[28px]">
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

      {/* Mail */}
      <div className={`${appCls} bg-gradient-to-b from-[#69B4FF] to-[#1D6CE6]`}>
        <Mail className="h-5 w-5 text-white" />
      </div>

      <span className="mx-[2px] h-[26px] w-[1px] self-center bg-white/25" />

      {/* 1. Chrome (Gmail) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('gmail')}
        title="Google Chrome — Gmail"
        className={`${appCls} bg-white ${
          scene === 'gmail' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 38 38" className="h-[28px] w-[28px]" aria-hidden="true">
          <path
            d="M6.43 10.82 A15 15 0 0 1 32.37 12.2 L19 12.2 A6.8 6.8 0 0 0 13.11 22.4 Z"
            fill="#EA4335"
          />
          <path
            d="M32.37 12.2 A15 15 0 0 1 18.20 33.98 L24.89 22.4 A6.8 6.8 0 0 0 19 12.2 Z"
            fill="#FBBC05"
          />
          <path
            d="M18.20 33.98 A15 15 0 0 1 6.43 10.82 L13.11 22.4 A6.8 6.8 0 0 0 24.89 22.4 Z"
            fill="#34A853"
          />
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
        title="Slack — #finance-ops"
        className={`${appCls} bg-white ${
          scene === 'excel' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 36 36" className="h-[27px] w-[27px]" aria-hidden="true">
          {/* Top-left Cyan */}
          <rect x="5.8" y="12.0" width="10.6" height="4.4" rx="2.2" fill="#36C5F0" />
          <circle cx="14.2" cy="7.8" r="2.2" fill="#36C5F0" />
          <rect x="14.2" y="7.8" width="2.2" height="2.2" fill="#36C5F0" />
          {/* Top-right Green */}
          <rect x="19.6" y="5.8" width="4.4" height="10.6" rx="2.2" fill="#2EB67D" />
          <circle cx="28.2" cy="14.2" r="2.2" fill="#2EB67D" />
          <rect x="26.0" y="14.2" width="2.2" height="2.2" fill="#2EB67D" />
          {/* Bottom-right Yellow */}
          <rect x="19.6" y="19.6" width="10.6" height="4.4" rx="2.2" fill="#ECB22E" />
          <circle cx="21.8" cy="28.2" r="2.2" fill="#ECB22E" />
          <rect x="19.6" y="26.0" width="2.2" height="2.2" fill="#ECB22E" />
          {/* Bottom-left Red */}
          <rect x="12.0" y="19.6" width="4.4" height="10.6" rx="2.2" fill="#E01E5A" />
          <circle cx="7.8" cy="21.8" r="2.2" fill="#E01E5A" />
          <rect x="7.8" y="19.6" width="2.2" height="2.2" fill="#E01E5A" />
        </svg>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'excel' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* 3. Expense Upload / Receipts */}
      <button
        type="button"
        onClick={() => onSelectScene?.('ocr')}
        title="Expenses Portal — OCR & Multi-File Upload"
        className={`${appCls} flex-col overflow-hidden bg-gradient-to-b from-[#FFFDF8] to-[#F3EDE0] ${
          scene === 'ocr' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <span className="h-[9px] w-full bg-gradient-to-b from-[#FCD34D] to-[#F59E0B]" />
        <span className="flex w-full flex-1 flex-col justify-center gap-[3px] px-1.5">
          <span className="h-[1px] w-full bg-[#D6D3CD]" />
          <span className="h-[1px] w-full bg-[#D6D3CD]" />
          <span className="h-[1px] w-3/4 bg-[#D6D3CD]" />
        </span>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'ocr' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* 4. Notion (File Popup Handoff & Date Search) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('dialog')}
        title="Notion — File Popup Injection"
        className={`${appCls} bg-white text-[#141413] ${
          scene === 'dialog' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 36 36" className="h-[24px] w-[24px]" aria-hidden="true">
          <rect x="6" y="6" width="24" height="24" rx="4" fill="#FFFFFF" stroke="#141413" strokeWidth="2.1" />
          <path d="M12.5 24V12.5h2.2l6.8 8.2V12.5H23.5V24h-2.1l-6.9-8.3V24h-2Z" fill="#141413" />
        </svg>
        <span
          className={`absolute -bottom-[6px] h-[3.5px] w-[3.5px] rounded-full ${
            scene === 'dialog' ? 'bg-white' : 'bg-white/55'
          }`}
        />
      </button>

      {/* 5. Cursor IDE (Local MCP) */}
      <button
        type="button"
        onClick={() => onSelectScene?.('mcp')}
        title="Cursor — Local MCP Coworker"
        className={`${appCls} bg-gradient-to-b from-[#27272B] to-[#111114] ring-1 ring-white/15 ${
          scene === 'mcp' ? '-translate-y-[2px] scale-[1.08]' : 'hover:-translate-y-0.5'
        }`}
      >
        <svg viewBox="0 0 38 38" className="h-[22px] w-[22px]">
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

      {/* Excel */}
      <div className={`${appCls} bg-gradient-to-b from-[#E8F5EE] to-[#CBEAD7]`}>
        <svg viewBox="0 0 38 38" className="h-[24px] w-[24px]">
          <rect x="11" y="6" width="21" height="26" rx="3" fill="#21A366" />
          <rect x="11" y="19" width="21" height="13" rx="2" fill="#107C41" />
          <rect x="5" y="11" width="15" height="16" rx="2.5" fill="#185C37" />
          <text x="12.5" y="23" textAnchor="middle" fill="#FFFFFF" fontSize="11" fontWeight="700" fontFamily="sans-serif">
            X
          </text>
        </svg>
      </div>

      <span className="mx-[2px] h-[26px] w-[1px] self-center bg-white/25" />

      {/* Trash */}
      <div className={`${appCls} bg-gradient-to-b from-white/15 to-white/5 ring-1 ring-white/18`}>
        <svg viewBox="0 0 38 38" className="h-[26px] w-[26px]">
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
  const [multiStagedCount, setMultiStagedCount] = useState(0)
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
        window.setTimeout(() => setHotkeyHud(null), 900)
      },
      openOverlay: () => {
        setOverlayOpen(true)
        setSelectedIdx(0)
      },
      closeOverlay: () => setOverlayOpen(false),
      setQuery,
      setVoice: (active: boolean, polishing = false) => {
        setVoiceActive(active)
        setVoicePolishing(polishing)
      },
      setSelectedIndex: setSelectedIdx,
      moveCursor: (x: number, y: number, clicking = false) => {
        setCursorPos({ x, y })
        setCursorClicking(clicking)
      },
      startDragFile: (idx: number) => {
        if (scene === 'mcp') return
        const list = SCENE_RESULTS[scene]
        if (list[idx]) setDraggingFile(list[idx])
      },
      endDragAndAttach: (filename: string) => {
        setDraggingFile(null)
        setOverlayOpen(false)
        setDropHover(false)
        setAttachedFile(filename)
      },
      setDropHover,
      setMcpStep,
    }
  }, [scene])

  useEffect(() => {
    setHotkeyHud(null)
    setOverlayOpen(false)
    setQuery('')
    setVoiceActive(false)
    setVoicePolishing(false)
    setSelectedIdx(0)
    setMultiStagedCount(0)
    setDraggingFile(null)
    setDropHover(false)
    setAttachedFile(null)
    setMcpStep(0)

    if (!autoPlay || paused) return
    const timers: number[] = []
    const after = (ms: number, fn: () => void) => {
      timers.push(window.setTimeout(fn, ms))
    }

    if (scene === 'gmail') {
      setCursorPos({ x: 760, y: 480 })
      after(450, () => {
        setHotkeyHud('Say "Hey Fi/o" · or ⌥ Space')
        setOverlayOpen(true)
        setVoiceActive(true)
      })
      after(1050, () => setHotkeyHud(null))
      const spoken = 'send the latest vendor agreement'
      for (let i = 1; i <= 3; i += 1) {
        const end = Math.min(spoken.length, Math.round((spoken.length * i) / 3))
        after(1100 + i * 320, () => setQuery(spoken.slice(0, end)))
      }
      after(2150, () => {
        setVoiceActive(false)
        setCursorPos({ x: 540, y: 215 })
      })
      after(2550, () => {
        setHotkeyHud('Say "paste it" · or ⌘↵')
        setDropHover(true)
      })
      after(3350, () => {
        setHotkeyHud(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile('Signed_Vendor_Agreement_2026.pdf')
      })
      after(6600, () => setCycle((c) => c + 1))
    } else if (scene === 'excel') {
      setCursorPos({ x: 720, y: 460 })
      after(500, () => {
        setHotkeyHud('⌥ ⇧ Space · Voice')
        setOverlayOpen(true)
        setVoiceActive(true)
      })
      after(1100, () => setHotkeyHud(null))
      after(1550, () => setQuery('last excel'))
      after(2100, () => setQuery('last excel file I edited · 8849'))
      after(2450, () => {
        setVoiceActive(false)
        setVoicePolishing(true)
      })
      after(2850, () => setVoicePolishing(false))
      after(3200, () => setCursorPos({ x: 520, y: 215 }))
      after(3500, () => {
        setCursorClicking(true)
        setDraggingFile(SCENE_RESULTS.excel[0])
      })
      after(3950, () => {
        setCursorPos({ x: 540, y: 560 })
        setDropHover(true)
      })
      after(4450, () => {
        setCursorClicking(false)
        setDraggingFile(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile('Q4_Vendor_Ledger.xlsx')
      })
      after(7200, () => setCycle((c) => c + 1))
    } else if (scene === 'ocr') {
      setCursorPos({ x: 700, y: 470 })
      after(500, () => {
        setHotkeyHud('⌥ Space')
        setOverlayOpen(true)
      })
      after(1000, () => setHotkeyHud(null))
      const word = 'receipt 6194'
      for (let i = 1; i <= word.length; i += 1) {
        after(1100 + i * 70, () => setQuery(word.slice(0, i)))
      }
      after(2250, () => setMultiStagedCount(2))
      after(2550, () => setCursorPos({ x: 640, y: 225 }))
      after(2850, () => {
        setHotkeyHud('⌘↵ Inject 2 Files')
        setDropHover(true)
      })
      after(3650, () => {
        setHotkeyHud(null)
        setCursorClicking(false)
        setDraggingFile(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile('IMG_4821.png + scan_009.pdf')
      })
      after(6800, () => setCycle((c) => c + 1))
    } else if (scene === 'dialog') {
      setCursorPos({ x: 740, y: 455 })
      after(500, () => {
        setHotkeyHud('⌥ Space over Open Dialog')
        setOverlayOpen(true)
      })
      after(1050, () => setHotkeyHud(null))
      const phrase = 'invoice from last Tuesday'
      for (let i = 1; i <= phrase.length; i += 1) {
        after(1120 + i * 48, () => setQuery(phrase.slice(0, i)))
      }
      after(2600, () => setCursorPos({ x: 560, y: 215 }))
      after(2950, () => {
        setHotkeyHud('⌘↵ Auto-Fill Popup')
        setDropHover(true)
      })
      after(3650, () => {
        setHotkeyHud(null)
        setDropHover(false)
        setOverlayOpen(false)
        setAttachedFile('Northwind_Tuesday_Bill.pdf')
      })
      after(7000, () => setCycle((c) => c + 1))
    } else if (scene === 'mcp') {
      setCursorPos({ x: 880, y: 380 })
      after(700, () => setMcpStep(1))
      after(1650, () => setMcpStep(2))
      after(2650, () => setMcpStep(3))
      after(6800, () => setCycle((c) => c + 1))
    }

    return () => timers.forEach((t) => window.clearTimeout(t))
  }, [scene, autoPlay, paused, cycle])

  const allHits = scene === 'mcp' ? [] : SCENE_RESULTS[scene]
  const filteredHits = !query.trim()
    ? []
    : allHits.filter((item) => {
        if (scene === 'dialog') return query.trim().length >= 5
        const hay = `${item.filename} ${item.meta} ${item.cellVal ?? ''}`.toLowerCase()
        const q = query.trim().toLowerCase()
        return q.split(/\s+/).some((tok) => tok.length >= 2 && hay.includes(tok))
      })

  const visibleHits = overlayOpen ? filteredHits.slice(0, 2) : []

  const appName =
    scene === 'gmail'
      ? 'Google Chrome'
      : scene === 'excel'
        ? 'Slack'
        : scene === 'ocr'
          ? 'Google Chrome'
          : scene === 'dialog'
            ? 'Notion'
            : 'Cursor'

  const menuBarDark = scene === 'mcp' || scene === 'excel'

  return (
    <div
      data-testid="demo-recorder-stage"
      className="relative h-[680px] w-[1120px] overflow-hidden bg-[#141413] select-none"
    >
      {/* Edge-to-Edge macOS Menu Bar (Left & Right of Physical Camera Notch) */}
      <div
        className={`relative z-30 flex h-[26px] w-full items-center justify-between px-4 text-[12px] ${
          menuBarDark
            ? 'border-b border-white/10 bg-[#18181B] text-[#F4F4F5]/90'
            : 'border-b border-black/10 bg-[#DDE2EB] text-[#1F2937]'
        }`}
      >
        <div className="flex items-center gap-4">
          <span className="text-[13px] font-semibold"></span>
          <span className="font-semibold tracking-[-0.01em]">{appName}</span>
          <span className="opacity-70">File</span>
          <span className="opacity-70">Edit</span>
          <span className="opacity-70">View</span>
          <span className="opacity-70">History</span>
          <span className="opacity-70">Window</span>
        </div>
        <div className="flex items-center gap-3 text-[11.5px]">
          <img
            src="/filo-logo.png"
            alt="Fi/o"
            className={`h-3.5 w-3.5 ${menuBarDark ? 'brightness-0 invert opacity-90' : 'opacity-85'}`}
          />
          <Wifi className="h-3.5 w-3.5 opacity-80" />
          <span className="font-medium opacity-85">Fri 11:29 AM</span>
        </div>
      </div>

      {/* Edge-to-Edge Active Full-Screen App Canvas (1120 x 654 — ZERO side/bottom gaps) */}
      <div key={scene} className="relative h-[654px] w-full overflow-hidden">
        {/* Scene 1: Real Full-Screen Google Chrome + Gmail */}
        {scene === 'gmail' && (
          <div className="flex h-full w-full flex-col bg-[#F6F8FC] text-[#1F1F1F]">
            {/* Chrome Tab Bar */}
            <div className="flex h-[36px] items-end gap-1.5 bg-[#DDE2EB] px-3 pt-1.5">
              <div className="flex items-center gap-1.5 self-center pr-2">
                <span className="h-3 w-3 rounded-full bg-[#FF5F57]" />
                <span className="h-3 w-3 rounded-full bg-[#FEBC2E]" />
                <span className="h-3 w-3 rounded-full bg-[#28C840]" />
              </div>
              <div className="flex h-[30px] w-[240px] items-center justify-between rounded-t-[10px] bg-white px-3 text-[12px] font-medium text-[#1F1F1F] shadow-xs">
                <span className="flex items-center gap-2 truncate">
                  <svg viewBox="0 0 18 14" className="h-3.5 w-3.5 shrink-0" aria-hidden="true">
                    <rect x="0.5" y="1" width="17" height="12" rx="2" fill="#FFFFFF" stroke="#DADCE0" />
                    <path d="M1.5 2.5L9 8L16.5 2.5" fill="none" stroke="#EA4335" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
                  </svg>
                  Inbox (14) – Gmail
                </span>
                <span className="text-[11px] text-[#5F6368]">×</span>
              </div>
              <div className="flex h-[28px] w-[180px] items-center gap-2 rounded-t-[8px] px-3 text-[12px] text-[#5F6368]">
                <span className="h-2.5 w-2.5 rounded-full bg-[#1D4ED8]/70" />
                <span className="truncate">Northwind Contract Hub</span>
              </div>
              <Plus className="ml-1 mb-1.5 h-3.5 w-3.5 text-[#5F6368]" />
            </div>

            {/* Chrome Address & Bookmark Bar */}
            <div className="flex h-[38px] items-center gap-3 border-b border-[#E1E3E1] bg-white px-3">
              <div className="flex items-center gap-2 text-[#5F6368]">
                <RotateCw className="h-3.5 w-3.5" />
              </div>
              <div className="flex flex-1 items-center gap-2 rounded-full bg-[#EFF3F8] px-3.5 py-1 text-[12.5px] text-[#1F1F1F]">
                <Lock className="h-3 w-3 text-[#15803D]" />
                <span>mail.google.com</span>
                <span className="text-[#5F6368]">/mail/u/0/#inbox</span>
              </div>
              <div className="flex h-6 w-6 items-center justify-center rounded-full bg-[#1D4ED8] text-[10.5px] font-semibold text-white">
                SB
              </div>
            </div>

            {/* Gmail Top Bar + Sidebar + Inbox */}
            <div className="flex flex-1 overflow-hidden">
              {/* Gmail Left Nav */}
              <div className="flex w-[216px] flex-col bg-[#F6F8FC] p-3 text-[13px]">
                <div className="mb-3 flex items-center gap-3 px-2 py-1 text-[#444746]">
                  <Menu className="h-4 w-4" />
                  <span className="text-[16px] font-semibold tracking-[-0.02em] text-[#1F1F1F]">
                    Gmail
                  </span>
                </div>
                <div className="mb-4 inline-flex w-fit items-center gap-2.5 rounded-[16px] bg-[#C2E7FF] px-4 py-3 text-[13.5px] font-medium text-[#001D35] shadow-xs">
                  <span>Compose</span>
                </div>
                <div className="space-y-0.5">
                  <div className="flex items-center justify-between rounded-full bg-[#D3E3FD] px-3.5 py-1.5 font-semibold text-[#001D35]">
                    <span className="flex items-center gap-2.5">
                      <Inbox className="h-3.5 w-3.5" /> Inbox
                    </span>
                    <span className="text-[12px]">14</span>
                  </div>
                  <div className="flex items-center gap-2.5 px-3.5 py-1.5 text-[#444746]">
                    <Star className="h-3.5 w-3.5" /> Starred
                  </div>
                  <div className="flex items-center gap-2.5 px-3.5 py-1.5 text-[#444746]">
                    <Send className="h-3.5 w-3.5" /> Sent
                  </div>
                  <div className="flex items-center gap-2.5 px-3.5 py-1.5 text-[#444746]">
                    <FileText className="h-3.5 w-3.5" /> Drafts
                  </div>
                </div>
              </div>

              {/* Gmail Inbox Thread List + Compose Overlay */}
              <div className="relative flex flex-1 flex-col bg-[#F6F8FC] pr-4 pb-4">
                <div className="my-2 flex h-[38px] max-w-[620px] items-center justify-between rounded-full bg-[#EAF1FB] px-4 text-[13px] text-[#5F6368]">
                  <span className="flex items-center gap-2.5">
                    <Search className="h-3.5 w-3.5" /> Search mail
                  </span>
                  <SlidersHorizontal className="h-3.5 w-3.5" />
                </div>

                <div className="flex-1 overflow-hidden rounded-[16px] border border-[#E1E5EB] bg-white">
                  {[
                    {
                      sender: 'Maya Chen',
                      subject: 'Re: Signed Vendor Agreement 2026',
                      snippet: ' — Can you attach the countersigned PDF before legal closes at 4?',
                      time: '11:18 AM',
                      unread: true,
                    },
                    {
                      sender: 'Finance Ops',
                      subject: 'Q4 Vendor Ledger Reconciliation',
                      snippet: ' — Northwind invoice #8849 cleared wire validation',
                      time: '10:42 AM',
                      unread: true,
                    },
                    {
                      sender: 'SOC2 Audit Team',
                      subject: 'Vendor Security Questionnaire Sign-off',
                      snippet: ' — Uploaded latest workbook copy for partner review',
                      time: '9:15 AM',
                      unread: false,
                    },
                    {
                      sender: 'GitHub',
                      subject: '[Practical-APM/filo] Release workflow check passed',
                      snippet: ' — macOS universal DMG build completed cleanly',
                      time: 'Yesterday',
                      unread: false,
                    },
                    {
                      sender: 'Brex Receipts',
                      subject: 'Monthly corporate card reconciliation',
                      snippet: ' — 3 missing receipt images from travel folder',
                      time: 'Dec 19',
                      unread: false,
                    },
                  ].map((row) => (
                    <div
                      key={row.sender}
                      className={`flex items-center gap-4 border-b border-[#F1F3F4] px-4 py-2.5 text-[13px] ${
                        row.unread ? 'bg-white font-semibold text-[#1F1F1F]' : 'bg-[#F8FAFC] text-[#5F6368]'
                      }`}
                    >
                      <span className="w-[150px] truncate">{row.sender}</span>
                      <span className="min-w-0 flex-1 truncate">
                        <span>{row.subject}</span>
                        <span className="font-normal text-[#5F6368]">{row.snippet}</span>
                      </span>
                      <span className="shrink-0 text-[11.5px]">{row.time}</span>
                    </div>
                  ))}
                </div>

                {/* Gmail Floating Compose Box Bottom-Right */}
                <div
                  data-testid="gmail-compose-dropzone"
                  className={`absolute right-8 bottom-[72px] w-[540px] overflow-hidden rounded-t-[12px] border bg-white shadow-[0_18px_46px_rgba(20,20,19,0.2)] transition-all duration-150 ${
                    dropHover
                      ? 'border-2 border-[#1D4ED8] ring-4 ring-[#1D4ED8]/18'
                      : 'border-[#DADCE0]'
                  }`}
                >
                  <div className="flex items-center justify-between bg-[#F2F6FC] px-4 py-2 text-[12.5px] font-semibold text-[#1F1F1F]">
                    <span>New Message</span>
                    <span className="text-[11px] font-normal text-[#5F6368]">Draft saved</span>
                  </div>
                  <div className="divide-y divide-[#F1F3F4] px-4 text-[12.5px]">
                    <div className="flex items-center gap-2 py-1.5 text-[#5F6368]">
                      <span>To</span>
                      <span className="rounded-full bg-[#EFF3F8] px-2.5 py-0.5 font-medium text-[#1F1F1F]">
                        maya@northwind.io
                      </span>
                    </div>
                    <div className="py-1.5 font-medium text-[#1F1F1F]">
                      Q4 Vendor Agreement — Countersigned PDF
                    </div>
                  </div>
                  <div className="min-h-[126px] px-4 py-3 text-[13px] leading-[1.55] text-[#1F1F1F]">
                    <p>Hi Maya,</p>
                    <p className="mt-1">
                      Attached is the countersigned 2026 vendor agreement for legal review.
                    </p>
                    <div className="mt-3.5">
                      {attachedFile ? (
                        <div className="inline-flex items-center gap-2.5 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3 py-1.5 text-[12.5px] font-medium text-[#141413]">
                          <FileText className="h-4 w-4 text-[#1D4ED8]" />
                          <span>{attachedFile}</span>
                          <span className="font-mono text-[11px] text-[#15803D]">Pasted via ⌘↵ ✓</span>
                        </div>
                      ) : (
                        <div
                          className={`flex h-10 items-center gap-2 rounded-[8px] border border-dashed px-3 text-[12.5px] transition ${
                            dropHover
                              ? 'border-[#1D4ED8] bg-[#EFF6FF] text-[#1D4ED8]'
                              : 'border-[#DADCE0] bg-[#FAFBFD] text-[#8C877E]'
                          }`}
                        >
                          <Paperclip className="h-3.5 w-3.5" />
                          {dropHover
                            ? 'Release to attach Signed_Vendor_Agreement_2026.pdf'
                            : 'Drop file from Fi/o here to attach…'}
                        </div>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center justify-between border-t border-[#F1F3F4] px-4 py-2">
                    <div className="flex items-center gap-3">
                      <span className="inline-flex items-center gap-1.5 rounded-full bg-[#0B57D0] px-4 py-1 text-[12.5px] font-medium text-white">
                        Send
                      </span>
                      <Bold className="h-3.5 w-3.5 text-[#5F6368]" />
                      <Italic className="h-3.5 w-3.5 text-[#5F6368]" />
                      <Paperclip className="h-3.5 w-3.5 text-[#5F6368]" />
                    </div>
                    <span className="text-[11px] text-[#5F6368]">Saved just now</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Scene 2: Real Full-Screen Slack Desktop */}
        {scene === 'excel' && (
          <div className="flex h-full w-full flex-col bg-[#1A1D21] text-[#D1D2D3]">
            {/* Slack Top Search Header */}
            <div className="flex h-[38px] items-center justify-between bg-[#350D36] px-3 text-[12px]">
              <div className="flex items-center gap-2">
                <span className="h-3 w-3 rounded-full bg-[#FF5F57]" />
                <span className="h-3 w-3 rounded-full bg-[#FEBC2E]" />
                <span className="h-3 w-3 rounded-full bg-[#28C840]" />
              </div>
              <div className="flex w-[440px] items-center justify-between rounded-[6px] bg-white/15 px-3 py-1 text-white/85">
                <span className="flex items-center gap-2">
                  <Search className="h-3 w-3" /> Search Northwind Workspace
                </span>
                <span className="font-mono text-[10.5px] text-white/60">⌘G</span>
              </div>
              <div className="flex h-6 w-6 items-center justify-center rounded-[5px] bg-[#15803D] text-[10.5px] font-semibold text-white">
                SB
              </div>
            </div>

            <div className="flex flex-1 overflow-hidden">
              {/* Left Workspace Icon Rail */}
              <div className="flex w-[56px] flex-col items-center gap-3 bg-[#350D36] py-3">
                <div className="flex h-9 w-9 items-center justify-center rounded-[10px] bg-white text-[14px] font-bold text-[#350D36] ring-2 ring-white/40">
                  N
                </div>
                <div className="flex h-9 w-9 items-center justify-center rounded-[10px] bg-white/15 text-white">
                  <Inbox className="h-4 w-4" />
                </div>
                <div className="flex h-9 w-9 items-center justify-center rounded-[10px] bg-white/10 text-white/75">
                  <Bell className="h-4 w-4" />
                </div>
              </div>

              {/* Slack Channel Sidebar */}
              <div className="w-[224px] border-r border-white/10 bg-[#3F0E40] p-3 text-[#E2D4E4]">
                <div className="mb-4 flex items-center justify-between px-1.5 text-[15px] font-bold text-white">
                  <span className="flex items-center gap-1">
                    Northwind <ChevronDown className="h-3.5 w-3.5" />
                  </span>
                </div>
                <div className="text-[11.5px] font-medium text-white/65 px-2">Channels</div>
                <div className="mt-1.5 space-y-0.5 text-[13.5px]">
                  <div className="flex items-center gap-2 rounded-[6px] px-2.5 py-1 opacity-80">
                    <Hash className="h-3.5 w-3.5" /> general
                  </div>
                  <div className="flex items-center justify-between rounded-[6px] bg-[#1164A3] px-2.5 py-1 font-semibold text-white">
                    <span className="flex items-center gap-2">
                      <Hash className="h-3.5 w-3.5" /> finance-ops
                    </span>
                    <span className="rounded-full bg-white/20 px-1.5 text-[10.5px]">2</span>
                  </div>
                  <div className="flex items-center gap-2 rounded-[6px] px-2.5 py-1 opacity-80">
                    <Hash className="h-3.5 w-3.5" /> legal-reviews
                  </div>
                </div>
                <div className="mt-5 text-[11.5px] font-medium text-white/65 px-2">Direct messages</div>
                <div className="mt-1.5 space-y-1 text-[13px]">
                  <div className="flex items-center gap-2 px-2.5 py-1">
                    <span className="h-2 w-2 rounded-full bg-[#2EB67D]" /> Alex Lin
                  </div>
                  <div className="flex items-center gap-2 px-2.5 py-1">
                    <span className="h-2 w-2 rounded-full bg-[#2EB67D]" /> Maya Chen
                  </div>
                </div>
              </div>

              {/* Slack Channel Content (Light Crisp Thread Area) */}
              <div className="flex flex-1 flex-col bg-white text-[#1D1C1D]">
                <div className="flex h-[46px] items-center justify-between border-b border-[#E5E5E5] px-5">
                  <div className="flex items-center gap-1.5 text-[15.5px] font-bold">
                    <Hash className="h-4 w-4 text-[#616061]" /> finance-ops
                  </div>
                  <span className="text-[12px] text-[#616061]">8 members · Q4 Close</span>
                </div>

                <div className="flex-1 space-y-5 p-6 text-[14.5px]">
                  <div className="flex gap-3">
                    <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[7px] bg-[#0B57D0] text-[12px] font-semibold text-white">
                      AL
                    </div>
                    <div>
                      <div className="font-bold">
                        Alex Lin <span className="ml-1.5 text-[11.5px] font-normal text-[#616061]">11:24 AM</span>
                      </div>
                      <p className="mt-1 text-[#1D1C1D]">
                        Can anyone drop the Excel ledger with invoice{' '}
                        <code className="rounded bg-[#F8F6F2] px-1.5 py-0.5 font-mono text-[13px] text-[#1D4ED8]">
                          8849
                        </code>
                        ? Auditors are waiting on the row breakdown.
                      </p>
                    </div>
                  </div>
                </div>

                <div className="px-6 pb-[74px]">
                  <div
                    data-testid="slack-composer-dropzone"
                    className={`rounded-[10px] border p-3.5 transition-all ${
                      dropHover
                        ? 'border-2 border-[#1D4ED8] bg-[#EFF6FF]/45'
                        : 'border-[#C7C7C7] bg-white'
                    }`}
                  >
                    <div className="text-[14px] text-[#1D1C1D]">
                      Here is the workbook — invoice 8849 is on Sheet1, Row 412:
                    </div>
                    <div className="mt-2.5">
                      {attachedFile ? (
                        <div className="inline-flex items-center gap-2 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3 py-1.5 text-[13px] font-medium text-[#141413]">
                          <FileSpreadsheet className="h-4 w-4 text-[#15803D]" />
                          <span>{attachedFile}</span>
                          <span className="font-mono text-[11px] text-[#15803D]">Sheet1 · Row 412 ✓</span>
                        </div>
                      ) : (
                        <div className="flex h-10 items-center gap-2 rounded-[8px] border border-dashed border-[#D0D0D0] px-3 text-[13px] text-[#8C877E]">
                          <Paperclip className="h-3.5 w-3.5" />
                          {dropHover ? 'Drop Q4_Vendor_Ledger.xlsx into #finance-ops' : 'Message #finance-ops or drop spreadsheet…'}
                        </div>
                      )}
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Scene 3: Real Full-Screen Chrome Expense Upload Portal (OCR + Multi-File Batch) */}
        {scene === 'ocr' && (
          <div className="flex h-full w-full flex-col bg-[#F7F8FA] text-[#141413]">
            {/* Chrome Strip */}
            <div className="flex h-[36px] items-end gap-1.5 bg-[#DDE2EB] px-3 pt-1.5">
              <div className="flex items-center gap-1.5 self-center pr-2">
                <span className="h-3 w-3 rounded-full bg-[#FF5F57]" />
                <span className="h-3 w-3 rounded-full bg-[#FEBC2E]" />
                <span className="h-3 w-3 rounded-full bg-[#28C840]" />
              </div>
              <div className="flex h-[30px] w-[240px] items-center justify-between rounded-t-[10px] bg-white px-3 text-[12px] font-medium text-[#1F1F1F] shadow-xs">
                <span className="flex items-center gap-2 truncate">
                  <UploadCloud className="h-3.5 w-3.5 text-[#1D4ED8]" />
                  Expense Submit · Northwind
                </span>
                <span className="text-[11px] text-[#5F6368]">×</span>
              </div>
            </div>
            <div className="flex h-[38px] items-center gap-3 border-b border-[#E1E3E1] bg-white px-3">
              <RotateCw className="h-3.5 w-3.5 text-[#5F6368]" />
              <div className="flex flex-1 items-center gap-2 rounded-full bg-[#EFF3F8] px-3.5 py-1 text-[12.5px] text-[#1F1F1F]">
                <Lock className="h-3 w-3 text-[#15803D]" />
                <span>expenses.northwind.io/claims/new</span>
              </div>
            </div>

            {/* Expense Portal Layout */}
            <div className="flex flex-1 overflow-hidden">
              <div className="w-[220px] border-r border-[#E6E8EC] bg-white p-4 text-[13px]">
                <div className="mb-5 font-semibold text-[#141413]">Northwind Finance</div>
                <div className="space-y-1">
                  <div className="rounded-[8px] bg-[#EFF6FF] px-3 py-2 font-medium text-[#1D4ED8]">
                    Submit Receipt &amp; Proof
                  </div>
                  <div className="px-3 py-1.5 text-[#57534E]">Corporate Card</div>
                  <div className="px-3 py-1.5 text-[#57534E]">Vendor Contracts</div>
                </div>
              </div>

              <div className="flex flex-1 flex-col justify-center px-16 pb-16">
                <div className="mx-auto w-full max-w-[680px] rounded-[16px] border border-[#E2E4E9] bg-white p-7 shadow-sm">
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="text-[12px] font-semibold uppercase tracking-[0.06em] text-[#1D4ED8]">
                        Claim #NW-2041
                      </div>
                      <h3 className="mt-1 text-[22px] font-semibold tracking-[-0.015em]">
                        Attach receipt photo &amp; signed backup scan
                      </h3>
                    </div>
                    <span className="rounded-full bg-[#EEF5F0] px-3 py-1 text-[12px] font-medium text-[#15803D]">
                      $18.40 · Starbucks #6194
                    </span>
                  </div>

                  <div
                    data-testid="claude-composer-dropzone"
                    className={`mt-5 rounded-[14px] border-2 border-dashed p-6 transition-all ${
                      dropHover
                        ? 'border-[#1D4ED8] bg-[#EFF6FF]'
                        : 'border-[#D0D5DD] bg-[#FAFBFD]'
                    }`}
                  >
                    {attachedFile ? (
                      <div className="flex flex-wrap items-center gap-2.5">
                        <div className="inline-flex items-center gap-2 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3 py-2 text-[13px] font-medium text-[#141413]">
                          <ImageIcon className="h-4 w-4 text-[#B45309]" />
                          <span>IMG_4821.png</span>
                          <span className="font-mono text-[11px] text-[#15803D]">OCR · Attached</span>
                        </div>
                        <div className="inline-flex items-center gap-2 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-3 py-2 text-[13px] font-medium text-[#141413]">
                          <FileText className="h-4 w-4 text-[#1D4ED8]" />
                          <span>scan_009.pdf</span>
                          <span className="font-mono text-[11px] text-[#15803D]">Attached ✓</span>
                        </div>
                      </div>
                    ) : (
                      <div className="flex items-center justify-between gap-4">
                        <div className="flex items-center gap-3 text-[13.5px] text-[#57534E]">
                          <UploadCloud className="h-5 w-5 text-[#1D4ED8]" />
                          <span>
                            {dropHover
                              ? 'Release 2 files (IMG_4821.png + scan_009.pdf)'
                              : 'Drop receipt screenshots or scanned PDFs from Fi/o…'}
                          </span>
                        </div>
                        <span className="rounded-full border border-[#D0D5DD] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#141413]">
                          Choose File
                        </span>
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Scene 4: Real Full-Screen Notion Desktop + OS Open File Dialog Injection */}
        {scene === 'dialog' && (
          <div className="relative flex h-full w-full flex-col bg-white text-[#1F1F1D]">
            {/* Notion Sidebar + Workspace */}
            <div className="flex flex-1 overflow-hidden">
              <div className="w-[228px] border-r border-[#EAE9E4] bg-[#F7F6F3] p-3.5 text-[13px] text-[#5F5E5B]">
                <div className="mb-4 flex items-center gap-2 font-semibold text-[#1F1F1D]">
                  <span className="flex h-5 w-5 items-center justify-center rounded bg-[#141413] text-[11px] font-bold text-white">
                    N
                  </span>
                  Northwind Ops
                </div>
                <div className="space-y-1">
                  <div className="rounded-[6px] bg-[#ECEBE6] px-2.5 py-1.5 font-medium text-[#1F1F1D]">
                    Q4 Audit Packet
                  </div>
                  <div className="px-2.5 py-1">Tax &amp; Vendor Bills</div>
                  <div className="px-2.5 py-1">Monthly Close Checklist</div>
                </div>
              </div>

              <div className="flex flex-1 flex-col px-14 pt-12 pb-20">
                <div className="max-w-[680px]">
                  <div className="text-[12px] font-medium text-[#8C877E]">
                    Northwind Ops / Q4 Audit Packet
                  </div>
                  <h3 className="mt-2 text-[28px] font-bold tracking-[-0.02em] text-[#1F1F1D]">
                    Q4 Vendor &amp; Tax Packet
                  </h3>
                  <p className="mt-2 text-[14px] text-[#5F5E5B]">
                    Drop or choose last Tuesday&apos;s vendor tax invoice inside the open file chooser below.
                  </p>

                  <div
                    className={`mt-6 rounded-[12px] border p-4 transition-all ${
                      attachedFile
                        ? 'border-[#15803D]/35 bg-[#EEF5F0]'
                        : 'border-[#E5E4DF] bg-[#FAF9F7]'
                    }`}
                  >
                    {attachedFile ? (
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2.5 text-[13.5px] font-medium text-[#141413]">
                          <FileText className="h-4 w-4 text-[#1D4ED8]" />
                          <span>{attachedFile}</span>
                          <span className="font-mono text-[11px] text-[#15803D]">
                            Injected straight into Open dialog ✓
                          </span>
                        </div>
                        <span className="text-[11.5px] text-[#8C877E]">Read-only link</span>
                      </div>
                    ) : (
                      <div className="flex items-center justify-between text-[13px] text-[#5F5E5B]">
                        <span>Embed signed PDF via macOS Open File sheet…</span>
                        <span className="rounded-[6px] border border-[#DAD9D3] bg-white px-3 py-1 font-medium text-[#1F1F1D]">
                          Choose a file…
                        </span>
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </div>

            {/* Simulated Native macOS Open File Picker Sheet */}
            {!attachedFile && (
              <div
                data-testid="notion-open-dialog"
                className={`absolute right-12 bottom-[74px] z-20 w-[430px] overflow-hidden rounded-[14px] border bg-[#F5F5F7] shadow-[0_20px_50px_rgba(0,0,0,0.22)] transition-all ${
                  dropHover ? 'border-[#1D4ED8] ring-4 ring-[#1D4ED8]/20' : 'border-[#D1D5DB]'
                }`}
              >
                <div className="flex items-center justify-between border-b border-[#E5E7EB] bg-white px-3.5 py-2 text-[12px]">
                  <span className="font-semibold text-[#141413]">Open — Notion</span>
                  <span className="font-mono text-[11px] text-[#8C877E]">
                    {dropHover ? 'Documents/Tax' : 'Desktop/Unsorted'}
                  </span>
                </div>
                <div className="space-y-1.5 bg-white p-3 text-[12px]">
                  {dropHover ? (
                    <div className="flex items-center justify-between rounded-[7px] bg-[#1D4ED8] px-3 py-2 font-medium text-white">
                      <span className="flex items-center gap-2">
                        <FileText className="h-3.5 w-3.5" /> Northwind_Tuesday_Bill.pdf
                      </span>
                      <span className="font-mono text-[10.5px]">Selected</span>
                    </div>
                  ) : (
                    <div className="rounded-[7px] border border-dashed border-[#D1D5DB] px-3 py-3 text-center text-[#8C877E]">
                      Nested folder empty — summon ⌥ Space instead of browsing
                    </div>
                  )}
                </div>
                <div className="flex justify-end gap-2 border-t border-[#E5E7EB] bg-[#F5F5F7] px-3.5 py-2 text-[11.5px]">
                  <span className="rounded-[6px] border border-[#D1D5DB] bg-white px-3 py-1 text-[#57534E]">
                    Cancel
                  </span>
                  <span className="rounded-[6px] bg-[#1D4ED8] px-3.5 py-1 font-medium text-white">
                    Open
                  </span>
                </div>
              </div>
            )}
          </div>
        )}

        {/* Scene 5: Real Full-Screen Cursor IDE + AI Coworker MCP (Folder-Scoped) */}
        {scene === 'mcp' && (
          <div className="flex h-full w-full flex-col bg-[#18181B] text-[#E4E4E7]">
            {/* IDE Title Bar */}
            <div className="flex h-[34px] items-center justify-between border-b border-white/10 bg-[#141416] px-3 text-[12px]">
              <div className="flex items-center gap-2">
                <span className="h-3 w-3 rounded-full bg-[#FF5F57]" />
                <span className="h-3 w-3 rounded-full bg-[#FEBC2E]" />
                <span className="h-3 w-3 rounded-full bg-[#28C840]" />
                <span className="ml-3 text-[#A1A1AA]">northwind-finance-agent — Cursor</span>
              </div>
              <div className="flex items-center gap-2">
                <span className="rounded-full border border-[#60A5FA]/35 bg-[#60A5FA]/12 px-2.5 py-0.5 font-mono text-[10.5px] text-[#93C5FD]">
                  Scope: ~/Finance · Vault &amp; ~/.ssh blocked ✓
                </span>
                <span className="rounded-full border border-[#15803D]/35 bg-[#15803D]/15 px-2.5 py-0.5 font-mono text-[11px] text-[#86EFAC]">
                  ● filo --mcp (7 tools)
                </span>
              </div>
            </div>

            <div className="flex flex-1 overflow-hidden">
              {/* Explorer */}
              <div className="w-[210px] border-r border-white/10 bg-[#18181B] p-3 font-mono text-[12px]">
                <div className="mb-2 flex items-center gap-1.5 text-[11px] uppercase tracking-[0.06em] text-[#71717A]">
                  <FolderOpen className="h-3.5 w-3.5" /> Workspace
                </div>
                <div className="space-y-1 text-[#A1A1AA]">
                  <div className="flex items-center gap-1.5 rounded-[5px] bg-white/8 px-2 py-1 text-white">
                    <FileCode2 className="h-3.5 w-3.5 text-[#60A5FA]" /> reconcile.ts
                  </div>
                  <div className="flex items-center gap-1.5 px-2 py-1">
                    <Terminal className="h-3.5 w-3.5 text-[#86EFAC]" /> filo-mcp.json
                  </div>
                  <div className="flex items-center gap-1.5 px-2 py-1">
                    <Settings className="h-3.5 w-3.5" /> scope_policy.json
                  </div>
                </div>
              </div>

              {/* Code Pane */}
              <div className="flex-1 border-r border-white/10 bg-[#1E1E22] p-5 font-mono text-[12.5px] leading-[1.65] text-[#D4D4D8]">
                <div className="text-[#6B7280]">{'// Connects any custom agent to approved local folders only'}</div>
                <div>
                  <span className="text-[#C084FC]">import</span> {'{ FiloMcpClient }'}{' '}
                  <span className="text-[#C084FC]">from</span>{' '}
                  <span className="text-[#86EFAC]">&apos;@filo/mcp-client&apos;</span>
                </div>
                <div className="mt-3">
                  <span className="text-[#C084FC]">const</span> filo ={' '}
                  <span className="text-[#C084FC]">new</span>{' '}
                  <span className="text-[#60A5FA]">FiloMcpClient</span>({'{'}
                </div>
                <div className="pl-4 text-[#A1A1AA]">allowedFolders: [&apos;~/Documents/Finance&apos;]</div>
                <div>{'}'})</div>
                <div className="mt-3">
                  <span className="text-[#C084FC]">const</span> hits ={' '}
                  <span className="text-[#C084FC]">await</span> filo.
                  <span className="text-[#60A5FA]">searchLocalFiles</span>(
                  <span className="text-[#86EFAC]">&apos;8849&apos;</span>)
                </div>
                <div>
                  <span className="text-[#C084FC]">const</span> rows ={' '}
                  <span className="text-[#C084FC]">await</span> filo.
                  <span className="text-[#60A5FA]">readSpreadsheetRows</span>(hits.results[0].fileId)
                </div>
              </div>

              {/* Right Side Coworker Agent Chat */}
              <div className="flex w-[420px] flex-col justify-between bg-[#161618] p-4 pb-[76px]">
                <div className="space-y-3">
                  <div className="flex items-center gap-2 text-[12px] font-semibold text-[#A1A1AA]">
                    <Sparkles className="h-3.5 w-3.5 text-[#60A5FA]" /> AI Coworker (Local MCP)
                  </div>
                  <div className="ml-auto max-w-[340px] rounded-[10px] bg-[#27272A] px-3.5 py-2.5 text-[13px] text-white">
                    Cross-check invoice 8849 across Finance ledgers only—skip private HR folders.
                  </div>

                  {mcpStep >= 1 && (
                    <div className="space-y-2 rounded-[10px] border border-white/10 bg-[#1E1E22] p-3 font-mono text-[11.5px]">
                      <div className="flex items-center justify-between text-[#9CA3AF]">
                        <span>→ search_local_files(&quot;8849&quot;)</span>
                        <span className="text-[#86EFAC]">0.41 ms · scoped</span>
                      </div>
                      {mcpStep >= 2 && (
                        <div className="flex items-center justify-between text-[#9CA3AF]">
                          <span>→ read_spreadsheet_rows + read_files_batch</span>
                          <span className="text-[#86EFAC]">1.2 ms</span>
                        </div>
                      )}
                      {mcpStep >= 3 && (
                        <div className="rounded-[7px] border border-[#15803D]/35 bg-[#15803D]/15 p-2.5 font-sans text-[12px] text-[#E4E4E7]">
                          Verified Invoice #8849 in{' '}
                          <span className="font-mono text-[#86EFAC]">
                            Q4_Vendor_Ledger.xlsx · Sheet1 · Row 412
                          </span>
                          . PrivateHR stayed strictly hidden.
                        </div>
                      )}
                    </div>
                  )}
                </div>

                <div className="rounded-[10px] border border-white/10 bg-[#1E1E22] px-3.5 py-2.5 text-[12.5px] text-[#9CA3AF]">
                  {mcpStep >= 3
                    ? '✓ Answered with exact source file · zero cloud uploads.'
                    : 'Checking approved local folders privately…'}
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      <MacDockBar scene={scene} onSelectScene={onSelectScene} />

      {/* Centered Crisp Fi/o Floating Overlay */}
      {overlayOpen && (
        <div
          data-testid="demo-filo-overlay"
          className="absolute top-[110px] left-1/2 z-40 w-[610px] -translate-x-1/2 overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5]/[0.98] backdrop-blur-2xl shadow-[0_26px_70px_rgba(0,0,0,0.42)] transition-all duration-150"
        >
          {scene === 'gmail' && (
            <div className="flex items-center justify-between border-b border-[rgba(20,20,19,0.07)] bg-[#EFF6FF]/65 px-5 py-1.5 text-[11px] text-[#1E40AF]">
              <span className="font-medium">Reading Emails · Re: Horizon Vendor Renewal</span>
              <span className="font-mono text-[10px] text-[#57534E]">Screen context · Temporary</span>
            </div>
          )}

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
                const isStaged = multiStagedCount > 0
                return (
                  <div
                    key={hit.id}
                    data-testid={`demo-overlay-row-${idx}`}
                    className={`flex h-[56px] items-center justify-between gap-3 rounded-[10px] border px-3 transition ${
                      isDragging ? 'scale-[0.98] opacity-55' : ''
                    } ${
                      isStaged
                        ? 'border-[#1D4ED8]/35 bg-[#EFF6FF]/60'
                        : selected
                          ? 'border-[rgba(20,20,19,0.12)] bg-white shadow-xs'
                          : 'border-transparent'
                    }`}
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-3">
                      <div
                        className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-[8px] ${
                          isStaged ? 'bg-[#1D4ED8] text-white' : hitPalette(hit.ext)
                        }`}
                      >
                        {isStaged ? <Check className="h-4 w-4" /> : <HitIcon ext={hit.ext} />}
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
                        <div className="flex items-center gap-1.5">
                          <span className="rounded-[6px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] px-2 py-0.5 font-mono text-[10.5px] text-[#57534E]">
                            ⌘K Convert
                          </span>
                          <span className="rounded-[6px] bg-[#F2EFE9] px-2 py-0.5 font-mono text-[11px] text-[#141413]">
                            ⌘↵ Paste
                          </span>
                        </div>
                      )}
                      <GripVertical className="h-4 w-4 text-[#8C877E]" />
                    </div>
                  </div>
                )
              })}
            </div>
          )}

          {multiStagedCount > 0 && (
            <div className="flex h-[34px] items-center justify-between border-t border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] px-4 text-[12px]">
              <span className="font-medium text-[#1D4ED8]">{multiStagedCount} files selected across folders</span>
              <div className="flex items-center gap-2">
                <span className="rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-2.5 py-0.5 font-mono text-[10.5px] text-[#57534E]">
                  /pdf Combine · ⌘⇧↵
                </span>
                <span className="rounded-full bg-[#1D4ED8] px-2.5 py-0.5 font-medium text-white">
                  ⌘↵ Paste {multiStagedCount}
                </span>
              </div>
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
          <span>{multiStagedCount > 1 ? `${multiStagedCount} files ready` : draggingFile.filename}</span>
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
