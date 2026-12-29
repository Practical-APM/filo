import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import {
  Check,
  Copy,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  GripVertical,
  Image as ImageIcon,
  Mic,
  RotateCcw,
  ShieldCheck,
  Sparkles,
  Tag,
  Wand2,
  X,
  Zap,
} from 'lucide-react'
import { invokeIpc, listenIpc, startNativeDrag } from './ipcClient'
import { platformCopy } from './types/ipc'
import type {
  AppSettings,
  BatchTransformOutput,
  FileAliasRecord,
  FilePreviewInfo,
  HandoffOutcome,
  IndexStatus,
  OverlayWokePayload,
  ParsedCommandIntent,
  SearchResult,
  TransformActionSpec,
  TransformOutput,
  VoiceOverlayCommand,
} from './types/ipc'

const IDE_APP_HINTS = [
  'cursor',
  'visual studio code',
  'vscode',
  'xcode',
  'zed',
  'windsurf',
  'terminal',
  'iterm',
  'warp',
  'ghostty',
  'alacritty',
]

function isIdeTargetApp(app?: string | null): boolean {
  if (!app) return false
  const low = app.trim().toLowerCase()
  return (
    low === 'code' ||
    IDE_APP_HINTS.some((hint) => low.includes(hint))
  )
}

interface RefinedPayload {
  query: string
  results: SearchResult[]
}

const WAVE_WEIGHTS = [0.55, 0.9, 1.0, 0.85, 0.5]

function FileIcon({ extension }: { extension: string }) {
  const ext = extension.toLowerCase()
  const isSheet = ['xlsx', 'xls', 'csv'].includes(ext)
  const isPdf = ext === 'pdf'
  const isImage = ['png', 'jpg', 'jpeg', 'webp', 'heic', 'heif', 'tiff', 'tif', 'bmp', 'gif'].includes(ext)
  const palette = isSheet
    ? 'bg-[#EEF5F0] text-[#15803D]'
    : isPdf
      ? 'bg-[#EFF6FF] text-[#1D4ED8]'
      : isImage
        ? 'bg-[#FEF6E8] text-[#B45309]'
        : 'bg-[#F2EFE9] text-[#57534E]'

  const Icon = isSheet ? FileSpreadsheet : isImage ? ImageIcon : FileText
  return (
    <div className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] ${palette}`}>
      <Icon className="h-4 w-4 stroke-[1.75]" />
    </div>
  )
}

const HIGHLIGHT_STOP_WORDS = new Set([
  'find',
  'search',
  'show',
  'open',
  'that',
  'this',
  'from',
  'with',
  'the',
  'file',
  'files',
  'last',
  'today',
  'yesterday',
])

function extractHighlightTerms(query: string): string[] {
  const raw = query
    .trim()
    .split(/[^a-zA-Z0-9._-]+/)
    .map((t) => t.trim())
    .filter((t) => t.length >= 2 && !HIGHLIGHT_STOP_WORDS.has(t.toLowerCase()))
  return Array.from(new Set(raw)).slice(0, 6)
}

function HighlightedText({ text, terms }: { text: string; terms: string[] }) {
  if (!terms.length || !text) return <>{text}</>
  const escaped = terms.map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')
  const re = new RegExp(`(${escaped})`, 'gi')
  const parts = text.split(re)
  return (
    <>
      {parts.map((part, i) => {
        const isHit = terms.some((t) => t.toLowerCase() === part.toLowerCase())
        return isHit ? (
          <mark
            key={i}
            className="rounded-[3px] bg-[#E8F0FE] px-[2px] font-medium text-[#1E40AF]"
          >
            {part}
          </mark>
        ) : (
          <span key={i}>{part}</span>
        )
      })}
    </>
  )
}

function formatRelativeTime(unixSec: number): string {
  if (!unixSec) return ''
  const nowSec = Math.floor(Date.now() / 1000)
  const diff = Math.max(0, nowSec - unixSec)
  if (diff < 3600) return `${Math.max(1, Math.floor(diff / 60))}m ago`
  if (diff < 86400) return 'Today'
  if (diff < 172800) return 'Yesterday'
  const d = new Date(unixSec * 1000)
  return d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}

function matchKindTag(item: SearchResult): string | null {
  if (item.matchedAlias) return `Alias · ${item.matchedAlias}`
  if (item.matchType === 'semantic') return 'Meaning'
  if (item.snippet.includes('(OCR)')) return 'OCR'
  if (item.matchType === 'cell') return 'Sheet'
  return null
}

const DOC_TEXT_EXTS = new Set([
  'docx',
  'doc',
  'md',
  'markdown',
  'txt',
  'log',
  'json',
  'ts',
  'tsx',
  'js',
  'jsx',
  'rs',
  'py',
  'html',
  'htm',
])
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff', 'tif'])
const SHEET_EXTS = new Set(['xlsx', 'xls', 'csv'])

function isHintCompatibleWithExt(kind: string, extRaw: string): boolean {
  const ext = extRaw.trim().toLowerCase()
  switch (kind) {
    case 'convertPdfToDocx':
      return ext === 'pdf' || DOC_TEXT_EXTS.has(ext)
    case 'convertTextToDocx':
      return DOC_TEXT_EXTS.has(ext)
    case 'convertPdfToTxt':
      return ext === 'pdf' || DOC_TEXT_EXTS.has(ext)
    case 'convertPdfToPng':
      return ext === 'pdf' || (IMAGE_EXTS.has(ext) && ext !== 'png')
    case 'renderAllPdfPagesPng':
    case 'splitPdf':
      return ext === 'pdf'
    case 'compressPdf':
      return ext === 'pdf' || IMAGE_EXTS.has(ext)
    case 'convertDocToPdf':
      return DOC_TEXT_EXTS.has(ext) || IMAGE_EXTS.has(ext) || SHEET_EXTS.has(ext)
    case 'convertImageToPdf':
    case 'imagesToPdf':
    case 'resizeImage':
    case 'convertImage':
    case 'stripBackground':
      return IMAGE_EXTS.has(ext)
    case 'convertSpreadsheetToPdf':
    case 'sliceSpreadsheet':
      return SHEET_EXTS.has(ext)
    case 'zipBundle':
    case 'stageRenamedCopy':
      return true
    case 'mergePdfs':
      return ext === 'pdf'
    default:
      return true
  }
}

function findCompatibleResult(
  hint: Record<string, unknown> | null | undefined,
  hits: SearchResult[],
  preferredIdx: number,
): SearchResult | null {
  if (!hint || hits.length === 0) return null
  const kind = String(hint.kind ?? '')
  const preferred = hits[preferredIdx] ?? hits[0]
  if (preferred && isHintCompatibleWithExt(kind, preferred.extension)) {
    return preferred
  }
  return hits.find((h) => isHintCompatibleWithExt(kind, h.extension)) ?? null
}

function formatHumanBytes(bytes?: number | null): string {
  if (!bytes || bytes <= 0) return '—'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

function getQuickActionLabels(file: SearchResult | undefined, isMac: boolean): string {
  const mod = isMac ? '⌥' : 'Alt+'
  const ext = (file?.extension ?? '').toLowerCase()
  if (ext === 'pdf') {
    return `${mod}1 Compress · ${mod}2 Pages 1-2 · ${mod}3 To Word`
  }
  if (IMAGE_EXTS.has(ext)) {
    return `${mod}1 Resize 1280px · ${mod}2 To PDF · ${mod}3 To WebP`
  }
  if (SHEET_EXTS.has(ext)) {
    return `${mod}1 Clean PDF · ${mod}2 Table PDF · ${mod}3 Trim CSV`
  }
  return `${mod}1 Clean PDF · ${mod}2 Portable PDF · ${mod}3 To Word`
}

function CellMatchSnippet({ snippet }: { snippet: string }) {
  const parts = snippet.split(' · ')
  if (parts.length >= 3) {
    const location = parts.slice(0, -1).join(' · ')
    const tail = parts[parts.length - 1]
    const colonIdx = tail.indexOf(': ')
    const colLabel = colonIdx >= 0 ? tail.slice(0, colonIdx) : ''
    const cellVal = colonIdx >= 0 ? tail.slice(colonIdx + 2) : tail

    return (
      <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[12px]">
        <span className="min-w-0 truncate text-[#8C877E]">
          {location}
          {colLabel ? ` · ${colLabel}` : ''}
        </span>
        <span className="shrink-0 max-w-[50%] truncate rounded-[5px] bg-[#E8F0FE]/85 px-1.5 py-[1px] font-mono text-[11px] font-medium text-[#1E40AF]">
          {cellVal}
        </span>
      </div>
    )
  }

  return (
    <div className="mt-0.5 truncate font-mono text-[11.5px] text-[#57534E]">{snippet}</div>
  )
}

export function App() {
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<SearchResult[]>([])
  const [allMatchedHits, setAllMatchedHits] = useState<SearchResult[]>([])
  const [showMoreHits, setShowMoreHits] = useState(false)
  const [stagedFiles, setStagedFiles] = useState<SearchResult[]>([])
  const [isSearching, setIsSearching] = useState(false)
  const [selectedIndex, setSelectedIndex] = useState(0)
  const [voiceState, setVoiceState] = useState<'idle' | 'starting' | 'listening' | 'processing'>('idle')
  const [voiceLevel, setVoiceLevel] = useState(0.2)
  const [voiceNotice, setVoiceNotice] = useState<string | null>(null)
  const [copiedId, setCopiedId] = useState<string | null>(null)
  const [draggingId, setDraggingId] = useState<string | null>(null)
  const [fadingOut, setFadingOut] = useState(false)
  const [dragIconPath, setDragIconPath] = useState('')
  const [indexStatus, setIndexStatus] = useState<IndexStatus | null>(null)
  const [folderAccessBlocked, setFolderAccessBlocked] = useState(false)
  const [targetContext, setTargetContext] = useState<{
    targetApp: string | null
    contextLabel: string | null
    isFileDialog: boolean
    accessibilityGranted: boolean
    directHandoffEnabled: boolean
    screenContextLabel: string | null
    screenContextEntities: string[]
    screenContextSuppressed: string | null
  }>({
    targetApp: null,
    contextLabel: null,
    isFileDialog: false,
    accessibilityGranted: false,
    directHandoffEnabled: false,
    screenContextLabel: null,
    screenContextEntities: [],
    screenContextSuppressed: null,
  })
  const [handoffNotice, setHandoffNotice] = useState<string | null>(null)
  const [confirmBeforeInsert, setConfirmBeforeInsert] = useState(false)
  const [ideAtPathEnabled, setIdeAtPathEnabled] = useState(true)
  const [justLanded, setJustLanded] = useState<SearchResult[]>([])
  const [pinnedSnippets, setPinnedSnippets] = useState<FileAliasRecord[]>([])
  const [inspectedFileId, setInspectedFileId] = useState<string | null>(null)
  const [previewInfo, setPreviewInfo] = useState<FilePreviewInfo | null>(null)
  const [transformingId, setTransformingId] = useState<string | null>(null)
  const [transformResult, setTransformResult] = useState<TransformOutput | null>(null)
  const [aliasDraft, setAliasDraft] = useState('')
  const [aliasNotice, setAliasNotice] = useState<string | null>(null)
  const [commandIntent, setCommandIntent] = useState<ParsedCommandIntent | null>(null)
  const [guardrailHiddenCount, setGuardrailHiddenCount] = useState(0)
  const [splitRangeDraft, setSplitRangeDraft] = useState('1-2')
  const [renameDraft, setRenameDraft] = useState('')
  const [batchRenamePrefix, setBatchRenamePrefix] = useState('')
  const [batchBusy, setBatchBusy] = useState(false)
  const [paletteFilter, setPaletteFilter] = useState('')
  const [paletteIndex, setPaletteIndex] = useState(0)
  const [copyingFullText, setCopyingFullText] = useState(false)
  const pCopy = platformCopy()

  const containerRef = useRef<HTMLElement>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const paletteInputRef = useRef<HTMLInputElement>(null)
  const latestQueryRef = useRef('')
  const lastHeightRef = useRef(68)
  const tabDownAtRef = useRef<number | null>(null)
  const voiceStateRef = useRef<'idle' | 'starting' | 'listening' | 'processing'>('idle')
  const resultsRef = useRef<SearchResult[]>([])
  const selectedIndexRef = useRef(0)
  const inspectedFileIdRef = useRef<string | null>(null)
  const dragStartRef = useRef<{ x: number; y: number; file: SearchResult } | null>(null)
  const dragDispatchedRef = useRef(false)
  const lastQueryWasVoiceRef = useRef(false)
  const altDigitSuppressRef = useRef(false)
  const stagedFilesRef = useRef<SearchResult[]>([])
  const verbalActionRef = useRef<(transcript: string) => Promise<void>>(async () => {})
  const handsFreeEnabledRef = useRef(false)
  const conversationalTurnArmedRef = useRef(false)
  const userTypedRef = useRef(false)

  const shelfItems = useMemo<SearchResult[]>(() => {
    const merged: SearchResult[] = []
    const seen = new Set<string>()
    for (const item of justLanded) {
      if (!seen.has(item.fileId)) {
        seen.add(item.fileId)
        merged.push(item)
      }
      if (merged.length >= 2) break
    }
    for (const alias of pinnedSnippets) {
      if (!seen.has(alias.fileId)) {
        seen.add(alias.fileId)
        merged.push({
          fileId: alias.fileId,
          filename: alias.filename,
          extension: alias.extension,
          uri: alias.uri,
          sourceType: 'local',
          matchType: 'filename',
          snippet: `Pinned snippet · ${alias.uri}`,
          modifiedAt: alias.createdAt,
          score: 1,
          matchedAlias: alias.alias,
        })
      }
      if (merged.length >= 3) break
    }
    return merged
  }, [justLanded, pinnedSnippets])

  const isShelfMode =
    query.trim().length === 0 &&
    results.length === 0 &&
    shelfItems.length > 0 &&
    voiceState === 'idle' &&
    !inspectedFileId

  const activeList = useMemo(
    () => (results.length > 0 ? results : isShelfMode ? shelfItems : []),
    [results, isShelfMode, shelfItems],
  )
  const findHitById = useCallback(
    (fileId: string) =>
      activeList.find((r) => r.fileId === fileId) ??
      shelfItems.find((r) => r.fileId === fileId) ??
      results.find((r) => r.fileId === fileId),
    [activeList, results, shelfItems],
  )
  const ideAtPathActive =
    ideAtPathEnabled && isIdeTargetApp(targetContext.targetApp) && !targetContext.isFileDialog

  useEffect(() => {
    voiceStateRef.current = voiceState
  }, [voiceState])

  useEffect(() => {
    resultsRef.current = activeList
  }, [activeList])

  useEffect(() => {
    selectedIndexRef.current = selectedIndex
  }, [selectedIndex])

  useEffect(() => {
    inspectedFileIdRef.current = inspectedFileId
  }, [inspectedFileId])

  useEffect(() => {
    stagedFilesRef.current = stagedFiles
  }, [stagedFiles])

  const refreshShelfData = useCallback(() => {
    void invokeIpc<SearchResult[]>('get_just_landed_files', { limit: 3 })
      .then((rows) => {
        if (Array.isArray(rows)) setJustLanded(rows)
      })
      .catch(() => {})
    void invokeIpc<FileAliasRecord[]>('list_file_aliases')
      .then((rows) => {
        if (Array.isArray(rows)) setPinnedSnippets(rows)
      })
      .catch(() => {})
  }, [])

  useEffect(() => {
    void invokeIpc<string>('get_drag_icon_path').then(setDragIconPath)
    void invokeIpc<IndexStatus>('get_index_status').then(setIndexStatus)
    void invokeIpc<AppSettings>('get_settings')
      .then((s) => {
        setConfirmBeforeInsert(Boolean(s?.confirmBeforeInsert))
        setIdeAtPathEnabled(s?.ideAtPathEnabled !== false)
      })
      .catch(() => {})
    refreshShelfData()
  }, [refreshShelfData])

  const syncOverlaySize = useCallback(() => {
    const el = containerRef.current
    if (!el) return
    const measured = Math.max(68, Math.min(660, Math.ceil(el.getBoundingClientRect().height)))
    if (measured !== lastHeightRef.current) {
      lastHeightRef.current = measured
      void invokeIpc('resize_overlay', { height: measured }).catch(() => {})
    }
  }, [])

  // Measure on commit frame + ResizeObserver so window height never lags or clips rows.
  useLayoutEffect(() => {
    syncOverlaySize()
  }, [
    syncOverlaySize,
    results.length,
    shelfItems.length,
    stagedFiles.length,
    isSearching,
    query,
    voiceState,
    voiceNotice,
    indexStatus?.isIndexing,
    folderAccessBlocked,
    targetContext.isFileDialog,
    handoffNotice,
    inspectedFileId,
    previewInfo?.fileId,
    transformResult?.stagedPath,
    commandIntent?.actionLabel,
    guardrailHiddenCount,
    paletteFilter,
    batchBusy,
  ])

  useEffect(() => {
    const el = containerRef.current
    if (!el) return
    const observer = new ResizeObserver(syncOverlaySize)
    observer.observe(el)
    return () => observer.disconnect()
  }, [syncOverlaySize])

  const showStatusStrip =
    voiceState !== 'idle' ||
    Boolean(voiceNotice) ||
    Boolean(handoffNotice) ||
    targetContext.isFileDialog ||
    Boolean(indexStatus?.isIndexing) ||
    folderAccessBlocked

  const runSearch = useCallback(async (q: string): Promise<SearchResult[]> => {
    latestQueryRef.current = q
    setIsSearching(true)
    try {
      const [hits, parsedCmd] = await Promise.all([
        invokeIpc<SearchResult[]>('search_files', {
          query: q,
          mode: 'hybrid',
          limit: 12,
          fromVoice: lastQueryWasVoiceRef.current,
        }),
        invokeIpc<ParsedCommandIntent>('parse_search_command', { query: q }).catch(() => null),
      ])
      if (latestQueryRef.current !== q) return []
      setAllMatchedHits(hits)
      setShowMoreHits(false)
      setResults(hits.slice(0, 3))
      setSelectedIndex(0)
      if (inspectedFileIdRef.current && hits[0]?.fileId !== inspectedFileIdRef.current) {
        setInspectedFileId(null)
        setPreviewInfo(null)
        setTransformResult(null)
        setPaletteFilter('')
        setPaletteIndex(0)
      }
      setCommandIntent(parsedCmd?.actionHint ? parsedCmd : null)
      if (hits.length === 0 && q.trim().length > 0) {
        const hidden = await invokeIpc<number>('check_guardrail_hidden_count', { query: q }).catch(
          () => 0,
        )
        if (latestQueryRef.current === q) {
          setGuardrailHiddenCount(Number(hidden) || 0)
        }
      } else {
        setGuardrailHiddenCount(0)
      }
      return hits
    } catch {
      setAllMatchedHits([])
      setResults([])
      setCommandIntent(null)
      setGuardrailHiddenCount(0)
      return []
    } finally {
      if (latestQueryRef.current === q) {
        setIsSearching(false)
      }
    }
  }, [])

  useEffect(() => {
    if (query.trim().length === 0) {
      latestQueryRef.current = query
      setAllMatchedHits([])
      setResults([])
      setCommandIntent(null)
      setGuardrailHiddenCount(0)
      setInspectedFileId(null)
      setPreviewInfo(null)
      setTransformResult(null)
      setPaletteFilter('')
      setPaletteIndex(0)
      setAliasNotice(null)
      setIsSearching(false)
      setSelectedIndex(0)
      return
    }
    const timer = window.setTimeout(() => {
      void runSearch(query)
    }, 35)
    return () => window.clearTimeout(timer)
  }, [query, runSearch])

  const startVoice = useCallback(async (autoStop?: boolean, forceReset = false) => {
    if (!forceReset && voiceStateRef.current !== 'idle') return
    setVoiceNotice(null)
    setVoiceState('starting')
    setVoiceLevel(0.18)
    try {
      await invokeIpc('start_voice_capture', autoStop === undefined ? {} : { autoStop })
      setVoiceState((prev) => (prev === 'starting' ? 'listening' : prev))
    } catch (err) {
      setVoiceState('idle')
      setVoiceNotice(String(err))
    }
  }, [])

  const stopVoice = useCallback(async () => {
    if (voiceStateRef.current !== 'listening') return
    setVoiceState('processing')
    try {
      await invokeIpc('stop_voice_capture')
    } catch (err) {
      setVoiceState('idle')
      setVoiceNotice(String(err))
    }
  }, [])

  const triggerVoiceToggle = useCallback(async () => {
    inputRef.current?.focus()
    if (voiceStateRef.current === 'listening') {
      await stopVoice()
    } else if (voiceStateRef.current === 'idle') {
      await startVoice()
    }
  }, [startVoice, stopVoice])

  useEffect(() => {
    const unlistenWoke = listenIpc<OverlayWokePayload | undefined>('overlay:woke', (event) => {
      setFadingOut(false)
      setDraggingId(null)
      setCopiedId(null)
      setVoiceNotice(null)
      setHandoffNotice(null)
      setStagedFiles([])
      setInspectedFileId(null)
      setPreviewInfo(null)
      setTransformResult(null)
      setPaletteFilter('')
      setPaletteIndex(0)
      setBatchRenamePrefix('')
      setAliasNotice(null)
      setRenameDraft('')
      setSplitRangeDraft('1-2')
      setTargetContext({
        targetApp: event.payload?.targetApp ?? null,
        contextLabel: event.payload?.contextLabel ?? null,
        isFileDialog: Boolean(event.payload?.isFileDialog),
        accessibilityGranted: Boolean(event.payload?.accessibilityGranted),
        directHandoffEnabled: Boolean(event.payload?.directHandoffEnabled),
        screenContextLabel: event.payload?.screenContextLabel ?? null,
        screenContextEntities: event.payload?.screenContextEntities ?? [],
        screenContextSuppressed: event.payload?.screenContextSuppressed ?? null,
      })
      const wakeMode = event.payload?.mode
      const isHandsFreeTurn = wakeMode === 'hands_free_listen' || wakeMode === 'hands_free'
      conversationalTurnArmedRef.current = isHandsFreeTurn
      void invokeIpc<AppSettings>('get_settings')
        .then((s) => {
          setConfirmBeforeInsert(Boolean(s?.confirmBeforeInsert))
          setIdeAtPathEnabled(s?.ideAtPathEnabled !== false)
          handsFreeEnabledRef.current = Boolean(s?.handsFreeEnabled)
          if (s?.handsFreeEnabled && isHandsFreeTurn) {
            conversationalTurnArmedRef.current = true
          }
        })
        .catch(() => {})
      userTypedRef.current = false
      refreshShelfData()
      inputRef.current?.focus()
      if (wakeMode === 'voice' || wakeMode === 'hands_free_listen') {
        void startVoice(undefined, true)
      } else if (wakeMode === 'hands_free') {
        lastQueryWasVoiceRef.current = true
        setVoiceState('processing')
      } else {
        conversationalTurnArmedRef.current = false
        setVoiceState('idle')
        inputRef.current?.select()
        if (latestQueryRef.current.trim().length > 0) {
          void runSearch(latestQueryRef.current)
        } else {
          setResults([])
          setSelectedIndex(0)
        }
      }
    })

    const unlistenStatus = listenIpc<IndexStatus>('index:status', (event) => {
      setIndexStatus(event.payload)
    })

    const unlistenRefined = listenIpc<RefinedPayload>('search:refined', (event) => {
      if (event.payload.query === latestQueryRef.current) {
        setAllMatchedHits(event.payload.results)
        setResults((prev) =>
          prev.length > 3 ? event.payload.results.slice(0, 6) : event.payload.results.slice(0, 3),
        )
      }
    })

    const unlistenLevel = listenIpc<number>('voice:level', (event) => {
      setVoiceLevel(Math.max(0.16, Math.min(1, event.payload)))
    })

    const unlistenPartial = listenIpc<{ transcript: string }>('voice:partial', (event) => {
      if (event.payload.transcript.trim()) {
        setQuery(event.payload.transcript)
      }
    })

    const unlistenProcessing = listenIpc('voice:processing', () => {
      setVoiceState('processing')
    })

    const unlistenFinal = listenIpc<{ transcript: string }>('voice:final', (event) => {
      setVoiceState('idle')
      setVoiceLevel(0.2)
      setVoiceNotice(null)
      const raw = event.payload.transcript.trim()
      if (raw) {
        void verbalActionRef.current(raw)
      }
    })

    const unlistenVoiceErr = listenIpc<{ message: string }>('voice:error', (event) => {
      setVoiceState('idle')
      setVoiceLevel(0.2)
      setVoiceNotice(event.payload.message || 'Voice capture did not hear speech')
    })

    const unlistenCancelled = listenIpc('voice:cancelled', () => {
      setVoiceState('idle')
      setVoiceLevel(0.2)
    })

    const unlistenHidden = listenIpc('overlay:hidden', () => {
      setVoiceState('idle')
      setVoiceLevel(0.2)
      setStagedFiles([])
      setInspectedFileId(null)
      setPreviewInfo(null)
      setTransformResult(null)
      setPaletteFilter('')
      setPaletteIndex(0)
      setBatchRenamePrefix('')
      setHandoffNotice(null)
    })

    const unlistenFolderAccess = listenIpc<{ blocked: boolean }>('overlay:folder-access', (event) => {
      setFolderAccessBlocked(Boolean(event.payload?.blocked))
    })

    return () => {
      void unlistenWoke.then((fn) => fn())
      void unlistenStatus.then((fn) => fn())
      void unlistenRefined.then((fn) => fn())
      void unlistenLevel.then((fn) => fn())
      void unlistenPartial.then((fn) => fn())
      void unlistenProcessing.then((fn) => fn())
      void unlistenFinal.then((fn) => fn())
      void unlistenVoiceErr.then((fn) => fn())
      void unlistenCancelled.then((fn) => fn())
      void unlistenHidden.then((fn) => fn())
      void unlistenFolderAccess.then((fn) => fn())
    }
  }, [refreshShelfData, runSearch, startVoice])

  const toggleStageFile = useCallback((file: SearchResult) => {
    setStagedFiles((prev) => {
      const exists = prev.some((f) => f.fileId === file.fileId)
      return exists ? prev.filter((f) => f.fileId !== file.fileId) : [...prev, file]
    })
  }, [])

  const selectAllMatched = useCallback(() => {
    const pool = allMatchedHits.length > 0 ? allMatchedHits : results
    if (pool.length === 0) return
    setStagedFiles((prev) => {
      const next = [...prev]
      for (const hit of pool) {
        if (!next.some((f) => f.fileId === hit.fileId)) {
          next.push(hit)
        }
      }
      return next
    })
  }, [allMatchedHits, results])

  const handleCopyAndDismiss = useCallback(
    async (file: SearchResult) => {
      const batch = stagedFiles.length > 0 ? stagedFiles : [file]
      setCopiedId(file.fileId)
      try {
        if (batch.length > 1) {
          await invokeIpc('copy_files_to_clipboard', {
            fileIds: batch.map((f) => f.fileId),
          })
        } else {
          await invokeIpc('copy_file_to_clipboard', { fileId: batch[0].fileId })
        }
        setStagedFiles([])
      } catch {
        await invokeIpc('dismiss_overlay')
      } finally {
        setCopiedId(null)
      }
    },
    [stagedFiles],
  )

  const handleCopySnippet = useCallback(async (file: SearchResult) => {
    const raw = (file.snippet || file.filename).trim()
    if (!raw) return
    setCopiedId(file.fileId)
    try {
      await invokeIpc('copy_text_to_clipboard', { text: raw })
      setHandoffNotice('Matched snippet copied')
    } catch {
      await navigator.clipboard?.writeText(raw).catch(() => {})
    } finally {
      setCopiedId(null)
    }
  }, [])

  const openPreviewDrawer = useCallback(
    async (file: SearchResult, focusPalette = false) => {
      if (inspectedFileId === file.fileId && !focusPalette) {
        setInspectedFileId(null)
        setPreviewInfo(null)
        setTransformResult(null)
        setAliasNotice(null)
        setPaletteFilter('')
        setPaletteIndex(0)
        return
      }
      setInspectedFileId(file.fileId)
      setTransformResult(null)
      setAliasNotice(null)
      setSplitRangeDraft('1-2')
      setAliasDraft('')
      setRenameDraft(file.filename)
      setPaletteFilter('')
      setPaletteIndex(0)
      if (focusPalette) {
        window.setTimeout(() => paletteInputRef.current?.focus(), 20)
      }
      if (inspectedFileId === file.fileId && previewInfo?.fileId === file.fileId) {
        return
      }
      try {
        const info = await invokeIpc<FilePreviewInfo>('get_file_preview_info', {
          fileId: file.fileId,
          activeQuery: query.trim() || null,
        })
        setPreviewInfo(info)
        if (focusPalette) {
          window.setTimeout(() => paletteInputRef.current?.focus(), 20)
        }
      } catch {
        setPreviewInfo({
          fileId: file.fileId,
          filename: file.filename,
          extension: file.extension,
          uri: file.uri,
          sizeBytes: 0,
          modifiedAt: file.modifiedAt,
          aliases: file.matchedAlias ? [file.matchedAlias] : [],
          supportedActions: [],
          contextLabel: targetContext.contextLabel,
        })
      }
    },
    [inspectedFileId, previewInfo?.fileId, query, targetContext.contextLabel],
  )

  const filteredActions = useMemo(() => {
    const actions = previewInfo?.supportedActions ?? []
    const needle = paletteFilter.trim().toLowerCase()
    if (!needle) return actions
    return actions.filter(
      (a) =>
        a.label.toLowerCase().includes(needle) ||
        a.hint.toLowerCase().includes(needle) ||
        a.targetExtension.toLowerCase().includes(needle),
    )
  }, [paletteFilter, previewInfo?.supportedActions])

  useEffect(() => {
    setPaletteIndex(0)
  }, [paletteFilter, previewInfo?.fileId])

  const copyOrHandoffStagedIds = useCallback(
    async (fileIds: string[]) => {
      if (fileIds.length === 0) return
      const shouldDirectHandoff =
        targetContext.isFileDialog ||
        (targetContext.directHandoffEnabled && targetContext.accessibilityGranted)
      if (shouldDirectHandoff) {
        const res = await invokeIpc<HandoffOutcome>('handoff_files', {
          fileIds,
          mode: targetContext.isFileDialog ? 'dialog_inject' : 'auto_paste',
        })
        if (res?.needsAccessibility) {
          setHandoffNotice('Copied — enable Accessibility in Command Center for auto-paste')
        }
      } else {
        await invokeIpc('copy_files_to_clipboard', { fileIds })
      }
      setStagedFiles([])
    },
    [
      targetContext.accessibilityGranted,
      targetContext.directHandoffEnabled,
      targetContext.isFileDialog,
    ],
  )

  const handleCopyFullText = useCallback(async (file: SearchResult) => {
    setCopyingFullText(true)
    setHandoffNotice(null)
    try {
      const chars = await invokeIpc<number>('copy_extracted_file_text', {
        fileId: file.fileId,
      })
      setHandoffNotice(`Copied full extracted text (${chars.toLocaleString()} chars)`)
    } catch {
      const raw = (file.snippet || file.filename).trim()
      if (raw) {
        await navigator.clipboard?.writeText(raw).catch(() => {})
      }
      await invokeIpc('dismiss_overlay').catch(() => {})
    } finally {
      setCopyingFullText(false)
    }
  }, [])

  const handleRunTransform = useCallback(
    async (file: SearchResult, spec: TransformActionSpec, copyImmediately = false) => {
      setTransformingId(spec.id)
      setHandoffNotice(null)
      try {
        const out = await invokeIpc<TransformOutput>('transform_and_stage_file', {
          fileId: file.fileId,
          action: spec.action,
        })
        setTransformResult(out)
        const stagedItem: SearchResult = {
          fileId: `staged:${out.stagedPath}`,
          filename: out.filename,
          extension: out.extension,
          uri: out.stagedPath,
          sourceType: 'local',
          matchType: 'filename',
          snippet: out.summary,
          modifiedAt: Math.floor(Date.now() / 1000),
          score: 1.5,
          matchedAlias: null,
        }
        setStagedFiles([stagedItem])
        if (copyImmediately) {
          await copyOrHandoffStagedIds([stagedItem.fileId])
        } else {
          setHandoffNotice(`${out.actionLabel} staged — ready to copy or drop`)
        }
      } catch (err) {
        setHandoffNotice(`Transform skipped: ${String(err)}`)
      } finally {
        setTransformingId(null)
      }
    },
    [copyOrHandoffStagedIds],
  )

  const handleRunBatchAction = useCallback(
    async (
      files: SearchResult[],
      action:
        | { kind: 'zipBundle'; archiveName?: string }
        | { kind: 'mergePdfs'; outputName?: string }
        | { kind: 'imagesToPdf'; outputName?: string }
        | { kind: 'stageRenamedBatch'; prefix: string },
      copyImmediately = false,
    ) => {
      if (files.length === 0) return
      setBatchBusy(true)
      setHandoffNotice(null)
      try {
        const out = await invokeIpc<BatchTransformOutput>('batch_transform_and_stage', {
          fileIds: files.map((f) => f.fileId),
          action,
        })
        const stagedItems: SearchResult[] = out.allStagedPaths.map((sp, i) => ({
          fileId: `staged:${sp}`,
          filename:
            out.allStagedPaths.length === 1
              ? out.filename
              : sp.split(/[\\/]/).pop() ?? `${out.filename}_${i + 1}`,
          extension: out.extension === 'batch' ? 'file' : out.extension,
          uri: sp,
          sourceType: 'local',
          matchType: 'filename',
          snippet: out.summary,
          modifiedAt: Math.floor(Date.now() / 1000),
          score: 1.5,
          matchedAlias: null,
        }))
        setStagedFiles(stagedItems)
        if (copyImmediately) {
          await copyOrHandoffStagedIds(stagedItems.map((s) => s.fileId))
        } else {
          setHandoffNotice(`${out.actionLabel}: ${out.summary}`)
        }
      } catch (err) {
        setHandoffNotice(`Batch skipped: ${String(err)}`)
      } finally {
        setBatchBusy(false)
      }
    },
    [copyOrHandoffStagedIds],
  )

  const handleExecuteDetectedCommand = useCallback(
    async (copyImmediately = false) => {
      if (!commandIntent?.actionHint || results.length === 0) return
      const hint = commandIntent.actionHint as Record<string, unknown>
      const kind = String(hint.kind ?? '')
      const targetFile =
        findCompatibleResult(hint, results, selectedIndex) ?? results[selectedIndex] ?? results[0]

      if (kind === 'zipBundle') {
        const batch = stagedFiles.length > 0 ? stagedFiles : results
        await handleRunBatchAction(batch, { kind: 'zipBundle' }, copyImmediately)
        return
      }
      if (kind === 'mergePdfs') {
        const pdfs = (stagedFiles.length > 0 ? stagedFiles : allMatchedHits).filter(
          (f) => f.extension.toLowerCase() === 'pdf',
        )
        await handleRunBatchAction(pdfs, { kind: 'mergePdfs' }, copyImmediately)
        return
      }
      if (kind === 'imagesToPdf') {
        const imgs = (stagedFiles.length > 0 ? stagedFiles : allMatchedHits).filter((f) =>
          IMAGE_EXTS.has(f.extension.toLowerCase()),
        )
        if (imgs.length >= 2) {
          await handleRunBatchAction(imgs, { kind: 'imagesToPdf' }, copyImmediately)
          return
        }
      }

      setTransformingId('cmd_intent')
      setHandoffNotice(null)
      try {
        const out = await invokeIpc<TransformOutput>('execute_action_hint_on_file', {
          fileId: targetFile.fileId,
          hint,
          activeQuery: commandIntent.cleanSearchQuery,
        })
        setTransformResult(out)
        const stagedItem: SearchResult = {
          fileId: `staged:${out.stagedPath}`,
          filename: out.filename,
          extension: out.extension,
          uri: out.stagedPath,
          sourceType: 'local',
          matchType: 'filename',
          snippet: out.summary,
          modifiedAt: Math.floor(Date.now() / 1000),
          score: 1.5,
          matchedAlias: null,
        }
        setStagedFiles([stagedItem])
        if (copyImmediately) {
          await copyOrHandoffStagedIds([stagedItem.fileId])
        } else {
          setHandoffNotice(`${out.actionLabel} staged — ready to copy or drop`)
        }
      } catch (err) {
        setHandoffNotice(`Action skipped: ${String(err)}`)
      } finally {
        setTransformingId(null)
      }
    },
    [
      allMatchedHits,
      commandIntent,
      copyOrHandoffStagedIds,
      handleRunBatchAction,
      results,
      selectedIndex,
      stagedFiles,
    ],
  )

  const handleSaveAlias = useCallback(
    async (file: SearchResult) => {
      const clean = aliasDraft.trim()
      if (clean.length < 2) return
      try {
        await invokeIpc('set_file_alias', { fileId: file.fileId, alias: clean })
        setAliasDraft('')
        setAliasNotice(`Pinned "${clean}" — say or type it anytime to pull this file first`)
        setPreviewInfo((prev) =>
          prev
            ? {
                ...prev,
                aliases: Array.from(new Set([clean, ...prev.aliases])),
              }
            : prev,
        )
      } catch (err) {
        setAliasNotice(String(err))
      }
    },
    [aliasDraft],
  )

  const handleIdeAtPathCopy = useCallback(async (file: SearchResult) => {
    setCopiedId(file.fileId)
    try {
      const formatted = await invokeIpc<string>('copy_ide_at_path', {
        fileId: file.fileId,
      })
      setHandoffNotice(`Copied ${formatted}`)
    } catch {
      await invokeIpc('dismiss_overlay').catch(() => {})
    } finally {
      setCopiedId(null)
    }
  }, [])

  const handleQuickHotkeyTransform = useCallback(
    async (file: SearchResult, preset: '1' | '2' | '3') => {
      setTransformingId(`quick_${preset}`)
      setHandoffNotice(null)
      try {
        const out = await invokeIpc<TransformOutput>('run_quick_hotkey_transform', {
          fileId: file.fileId,
          preset,
        })
        setTransformResult(out)
        const stagedItem: SearchResult = {
          fileId: `staged:${out.stagedPath}`,
          filename: out.filename,
          extension: out.extension,
          uri: out.stagedPath,
          sourceType: 'local',
          matchType: 'filename',
          snippet: out.summary,
          modifiedAt: Math.floor(Date.now() / 1000),
          score: 1.5,
          matchedAlias: null,
        }
        setStagedFiles([stagedItem])
        await copyOrHandoffStagedIds([stagedItem.fileId])
        setHandoffNotice(`${out.actionLabel} ready`)
      } catch (err) {
        setHandoffNotice(`Quick action skipped: ${String(err)}`)
      } finally {
        setTransformingId(null)
      }
    },
    [copyOrHandoffStagedIds],
  )

  const handleRevealFile = useCallback(async (file: SearchResult) => {
    try {
      await invokeIpc('reveal_file_in_finder', { fileId: file.fileId })
    } catch {
      await invokeIpc('dismiss_overlay')
    }
  }, [])

  const handleDirectHandoff = useCallback(
    async (
      files: SearchResult[],
      explicitMode?: 'auto_paste' | 'dialog_inject' | 'copy',
      verifyTarget = false,
    ) => {
      if (files.length === 0) return
      setCopiedId(files[0].fileId)
      const mode =
        explicitMode ?? (targetContext.isFileDialog ? 'dialog_inject' : 'auto_paste')
      try {
        const res = await invokeIpc<HandoffOutcome>('handoff_files', {
          fileIds: files.map((f) => f.fileId),
          mode,
          verifyTarget,
        })
        if (res?.action?.startsWith('target_changed:')) {
          const switchedApp = res.action.slice('target_changed:'.length)
          setHandoffNotice(
            `Window switched to ${switchedApp} — copied safely; press ${pCopy.pasteShortcut} to paste`,
          )
        } else if (res?.needsAccessibility) {
          setHandoffNotice('Copied — allow Accessibility to auto-paste into apps')
          window.setTimeout(() => {
            void invokeIpc('dismiss_overlay').catch(() => {})
          }, 2600)
        }
        setStagedFiles([])
      } catch (err) {
        setHandoffNotice(`Could not hand off file cleanly — ${String(err)}`)
      } finally {
        setCopiedId(null)
      }
    },
    [pCopy.pasteShortcut, targetContext.isFileDialog],
  )

  useEffect(() => {
    verbalActionRef.current = async (rawTranscript: string) => {
      let cleanText = rawTranscript.trim()
      if (!cleanText) return
      try {
        const stripped = await invokeIpc<{ matchedWake: boolean; remaining: string }>(
          'strip_wake_prefix_ipc',
          { transcript: cleanText },
        )
        if (stripped?.matchedWake && stripped.remaining.trim()) {
          cleanText = stripped.remaining.trim()
        } else if (stripped?.matchedWake && !stripped.remaining.trim()) {
          setVoiceNotice('Listening… ask what you need')
          conversationalTurnArmedRef.current = true
          void startVoice(true, true)
          return
        }
      } catch {
        // Keep raw transcript cleanly if command unavailable in browser mock
      }

      const currentHits = resultsRef.current
      const cmd = await invokeIpc<VoiceOverlayCommand | null>(
        'parse_overlay_voice_command_ipc',
        { utterance: cleanText, hasResults: currentHits.length > 0 },
      ).catch(() => null)

      if (cmd) {
        const activeHit = currentHits[selectedIndexRef.current] ?? currentHits[0]
        if (cmd.type === 'cancel') {
          await invokeIpc('dismiss_overlay').catch(() => {})
          return
        }
        if (cmd.type === 'confirmPaste' && activeHit) {
          const batch = stagedFilesRef.current.length > 0 ? stagedFilesRef.current : [activeHit]
          await handleDirectHandoff(batch, undefined, true)
          return
        }
        if (cmd.type === 'selectOrdinalAndPaste' && currentHits.length > 0) {
          const idx = Math.min(cmd.value, currentHits.length - 1)
          setSelectedIndex(idx)
          await handleDirectHandoff([currentHits[idx]], undefined, true)
          return
        }
        if (cmd.type === 'selectOrdinal' && currentHits.length > 0) {
          const idx = Math.min(cmd.value, currentHits.length - 1)
          setSelectedIndex(idx)
          if (handsFreeEnabledRef.current) {
            setHandoffNotice(`Selected #${idx + 1} (${currentHits[idx].filename}) — say "paste it" or press ↵`)
            void startVoice(true, true)
          } else {
            setHandoffNotice(`Selected #${idx + 1} (${currentHits[idx].filename}) — press ↵ to use`)
          }
          return
        }
        if (cmd.type === 'copyFile' && activeHit) {
          await handleCopyAndDismiss(activeHit)
          return
        }
        if (cmd.type === 'copyText' && activeHit) {
          await handleCopySnippet(activeHit)
          return
        }
        if (cmd.type === 'revealInFolder' && activeHit) {
          await handleRevealFile(activeHit)
          return
        }
        if (cmd.type === 'openPreview' && activeHit) {
          await openPreviewDrawer(activeHit)
          return
        }
        if (cmd.type === 'transformAndCopy' && activeHit) {
          const hintMap: Record<string, Record<string, unknown>> = {
            pdf_to_docx: { kind: 'convertPdfToDocx' },
            doc_to_pdf: { kind: 'convertDocToPdf' },
            pdf_compress: { kind: 'compressPdf' },
            img_to_webp: { kind: 'convertImage', format: 'webp', quality: 82 },
          }
          const hint = hintMap[cmd.value]
          if (hint) {
            setTransformingId('voice_cmd')
            try {
              const out = await invokeIpc<TransformOutput>('execute_action_hint_on_file', {
                fileId: activeHit.fileId,
                hint,
                activeQuery: latestQueryRef.current,
              })
              const stagedItem: SearchResult = {
                fileId: `staged:${out.stagedPath}`,
                filename: out.filename,
                extension: out.extension,
                uri: out.stagedPath,
                sourceType: 'local',
                matchType: 'filename',
                snippet: out.summary,
                modifiedAt: Math.floor(Date.now() / 1000),
                score: 1.5,
                matchedAlias: null,
              }
              setStagedFiles([stagedItem])
              if (handsFreeEnabledRef.current) {
                setHandoffNotice(`${out.actionLabel} ready — say "paste it" or press ${pCopy.pasteShortcut}`)
                void startVoice(true, true)
              } else {
                setHandoffNotice(`${out.actionLabel} ready — press ${pCopy.pasteShortcut} to paste`)
              }
            } catch (err) {
              setHandoffNotice(`Transform skipped: ${String(err)}`)
            } finally {
              setTransformingId(null)
            }
            return
          }
        }
      }

      lastQueryWasVoiceRef.current = true
      const shouldReArmFollowUp = conversationalTurnArmedRef.current
      conversationalTurnArmedRef.current = false
      userTypedRef.current = false
      setQuery(cleanText)
      const fetchedHits = await runSearch(cleanText)
      if (
        shouldReArmFollowUp &&
        !userTypedRef.current &&
        fetchedHits.length > 0 &&
        voiceStateRef.current === 'idle'
      ) {
        void startVoice(true, true)
      }
    }
  }, [
    handleCopyAndDismiss,
    handleCopySnippet,
    handleDirectHandoff,
    handleRevealFile,
    openPreviewDrawer,
    pCopy.pasteShortcut,
    runSearch,
    startVoice,
  ])

  const handleCopyStagedAndDismiss = useCallback(async () => {
    if (stagedFiles.length === 0) return
    setCopiedId(stagedFiles[0].fileId)
    try {
      await copyOrHandoffStagedIds(stagedFiles.map((f) => f.fileId))
    } catch {
      await invokeIpc('dismiss_overlay')
    } finally {
      setCopiedId(null)
    }
  }, [copyOrHandoffStagedIds, stagedFiles])

  const launchNativeDragSync = useCallback(
    (file: SearchResult) => {
      const isFileStaged = stagedFiles.some((f) => f.fileId === file.fileId)
      const activeStaged = isFileStaged && stagedFiles.length > 0 ? stagedFiles : [file]
      const items = activeStaged.map((f) => f.uri)
      setDraggingId(file.fileId)
      void invokeIpc('start_drag_out', {
        fileId: file.fileId,
        stagedFileIds: activeStaged.map((f) => f.fileId),
      }).catch(() => {})
      void startNativeDrag(
        {
          item: items,
          icon: dragIconPath,
        },
        (ev) => {
          const dropped = !ev || ev.result === 'Dropped'
          if (dropped) {
            setFadingOut(true)
            setStagedFiles([])
            window.setTimeout(() => {
              void invokeIpc('finish_drag_out', { dismiss: true }).catch(() => {})
            }, 100)
          } else {
            setDraggingId(null)
            setFadingOut(false)
            void invokeIpc('finish_drag_out', { dismiss: false }).catch(() => {})
          }
        },
      ).catch(() => {
        setDraggingId(null)
        setFadingOut(false)
        void invokeIpc('finish_drag_out', { dismiss: false }).catch(() => {})
      })
    },
    [dragIconPath, stagedFiles],
  )

  useEffect(() => {
    const onMouseMove = (e: MouseEvent) => {
      const pending = dragStartRef.current
      if (!pending || dragDispatchedRef.current) return
      const dx = e.clientX - pending.x
      const dy = e.clientY - pending.y
      if (dx * dx + dy * dy >= 16) {
        dragDispatchedRef.current = true
        launchNativeDragSync(pending.file)
      }
    }

    const onMouseUp = () => {
      dragStartRef.current = null
      dragDispatchedRef.current = false
    }

    const isEditableTarget = (target: EventTarget | null) =>
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      target instanceof HTMLSelectElement ||
      Boolean((target as HTMLElement | null)?.isContentEditable)

    const onWindowKeyDown = (e: KeyboardEvent) => {
      if (e.target === inputRef.current) return
      if (isEditableTarget(e.target) && e.key !== 'Escape') return
      if (e.key === 'Tab' && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault()
        if (e.repeat) return
        inputRef.current?.focus()
        tabDownAtRef.current = performance.now()
        if (voiceStateRef.current === 'idle') {
          void startVoice()
        } else if (voiceStateRef.current === 'listening') {
          tabDownAtRef.current = null
          void stopVoice()
        }
      } else if (e.key === 'Escape') {
        e.preventDefault()
        if (voiceStateRef.current === 'listening' || voiceStateRef.current === 'starting') {
          setVoiceState('idle')
          void invokeIpc('cancel_voice_capture').catch(() => {})
          return
        }
        if (inspectedFileId) {
          setInspectedFileId(null)
          setPreviewInfo(null)
          setTransformResult(null)
          setPaletteFilter('')
          inputRef.current?.focus()
          return
        }
        void invokeIpc('dismiss_overlay')
      } else if (
        (e.key.toLowerCase() === 'k' || e.key.toLowerCase() === 'p') &&
        (e.metaKey || e.ctrlKey) &&
        resultsRef.current[selectedIndexRef.current]
      ) {
        e.preventDefault()
        void openPreviewDrawer(resultsRef.current[selectedIndexRef.current], true)
      } else if (
        e.key === 'Enter' &&
        (e.metaKey || e.ctrlKey) &&
        e.shiftKey &&
        commandIntent?.actionHint &&
        resultsRef.current.length > 0
      ) {
        e.preventDefault()
        void handleExecuteDetectedCommand(true)
      } else if (
        e.key.toLowerCase() === 'c' &&
        (e.metaKey || e.ctrlKey) &&
        e.shiftKey &&
        resultsRef.current[selectedIndexRef.current]
      ) {
        e.preventDefault()
        void handleCopySnippet(resultsRef.current[selectedIndexRef.current])
      } else if (
        e.altKey &&
        !e.metaKey &&
        !e.ctrlKey &&
        (e.code === 'Digit1' ||
          e.code === 'Digit2' ||
          e.code === 'Digit3' ||
          e.key === '1' ||
          e.key === '2' ||
          e.key === '3')
      ) {
        e.preventDefault()
        altDigitSuppressRef.current = true
        window.requestAnimationFrame(() => {
          altDigitSuppressRef.current = false
        })
        if (resultsRef.current[selectedIndexRef.current]) {
          const preset =
            e.code === 'Digit1' || e.key === '1'
              ? '1'
              : e.code === 'Digit2' || e.key === '2'
                ? '2'
                : '3'
          void handleQuickHotkeyTransform(resultsRef.current[selectedIndexRef.current], preset)
        }
      } else if (
        e.key.toLowerCase() === 'o' &&
        (e.metaKey || e.ctrlKey) &&
        resultsRef.current[selectedIndexRef.current]
      ) {
        e.preventDefault()
        void handleRevealFile(resultsRef.current[selectedIndexRef.current])
      }
    }

    const onWindowKeyUp = (e: KeyboardEvent) => {
      if (e.target === inputRef.current || isEditableTarget(e.target)) return
      if (e.key === 'Tab' && tabDownAtRef.current !== null) {
        const heldMs = performance.now() - tabDownAtRef.current
        tabDownAtRef.current = null
        if (heldMs >= 420 && voiceStateRef.current === 'listening') {
          void stopVoice()
        }
      }
    }

    window.addEventListener('mousemove', onMouseMove)
    window.addEventListener('mouseup', onMouseUp)
    window.addEventListener('keydown', onWindowKeyDown)
    window.addEventListener('keyup', onWindowKeyUp)
    return () => {
      window.removeEventListener('mousemove', onMouseMove)
      window.removeEventListener('mouseup', onMouseUp)
      window.removeEventListener('keydown', onWindowKeyDown)
      window.removeEventListener('keyup', onWindowKeyUp)
    }
  }, [
    commandIntent?.actionHint,
    handleCopySnippet,
    handleExecuteDetectedCommand,
    handleQuickHotkeyTransform,
    handleRevealFile,
    inspectedFileId,
    launchNativeDragSync,
    openPreviewDrawer,
    startVoice,
    stopVoice,
  ])

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Tab') {
      e.preventDefault()
      if (e.repeat) return
      tabDownAtRef.current = performance.now()
      if (voiceStateRef.current === 'idle') {
        void startVoice()
      } else if (voiceStateRef.current === 'listening') {
        tabDownAtRef.current = null
        void stopVoice()
      }
      return
    }
    if (e.key === 'Escape') {
      e.preventDefault()
      if (voiceStateRef.current === 'listening' || voiceStateRef.current === 'starting') {
        setVoiceState('idle')
        void invokeIpc('cancel_voice_capture').catch(() => {})
        return
      }
      if (inspectedFileId) {
        setInspectedFileId(null)
        setPreviewInfo(null)
        setTransformResult(null)
        setPaletteFilter('')
        return
      }
      void invokeIpc('dismiss_overlay')
      return
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      if (activeList.length === 0 && query.trim().length === 0) {
        void runSearch('')
      } else if (activeList.length > 0) {
        const nextIdx = (selectedIndex + 1) % activeList.length
        setSelectedIndex(nextIdx)
        if (inspectedFileId && activeList[nextIdx] && activeList[nextIdx].fileId !== inspectedFileId) {
          void openPreviewDrawer(activeList[nextIdx])
        }
      }
      return
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault()
      if (activeList.length > 0) {
        const nextIdx = (selectedIndex - 1 + activeList.length) % activeList.length
        setSelectedIndex(nextIdx)
        if (inspectedFileId && activeList[nextIdx] && activeList[nextIdx].fileId !== inspectedFileId) {
          void openPreviewDrawer(activeList[nextIdx])
        }
      }
      return
    }
    if (
      e.altKey &&
      !e.metaKey &&
      !e.ctrlKey &&
      (e.code === 'Digit1' ||
        e.code === 'Digit2' ||
        e.code === 'Digit3' ||
        e.key === '1' ||
        e.key === '2' ||
        e.key === '3')
    ) {
      e.preventDefault()
      altDigitSuppressRef.current = true
      window.requestAnimationFrame(() => {
        altDigitSuppressRef.current = false
      })
      if (activeList[selectedIndex]) {
        const preset =
          e.code === 'Digit1' || e.key === '1'
            ? '1'
            : e.code === 'Digit2' || e.key === '2'
              ? '2'
              : '3'
        void handleQuickHotkeyTransform(activeList[selectedIndex], preset)
      }
      return
    }
    if (e.key === 'a' && (e.metaKey || e.ctrlKey) && e.shiftKey && results.length > 0) {
      e.preventDefault()
      selectAllMatched()
      return
    }
    if (e.key.toLowerCase() === 'k' && (e.metaKey || e.ctrlKey) && activeList[selectedIndex]) {
      e.preventDefault()
      void openPreviewDrawer(activeList[selectedIndex], true)
      return
    }
    if (
      e.key === 'Enter' &&
      (e.metaKey || e.ctrlKey) &&
      e.shiftKey &&
      commandIntent?.actionHint &&
      results.length > 0
    ) {
      e.preventDefault()
      void handleExecuteDetectedCommand(true)
      return
    }
    if (
      e.key.toLowerCase() === 'c' &&
      (e.metaKey || e.ctrlKey) &&
      e.shiftKey &&
      results[selectedIndex]
    ) {
      e.preventDefault()
      void handleCopySnippet(results[selectedIndex])
      return
    }
    if (e.key.toLowerCase() === 'o' && (e.metaKey || e.ctrlKey) && results[selectedIndex]) {
      e.preventDefault()
      void handleRevealFile(results[selectedIndex])
      return
    }
    if ((e.key === '.' || e.key.toLowerCase() === 'p') && (e.metaKey || e.ctrlKey) && activeList[selectedIndex]) {
      e.preventDefault()
      void openPreviewDrawer(activeList[selectedIndex])
      return
    }
    const activeBatch =
      stagedFiles.length > 0
        ? stagedFiles
        : activeList[selectedIndex]
          ? [activeList[selectedIndex]]
          : []
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && activeBatch.length > 0) {
      e.preventDefault()
      if (confirmBeforeInsert && inspectedFileId !== activeBatch[0].fileId && stagedFiles.length === 0) {
        void openPreviewDrawer(activeBatch[0])
        return
      }
      void handleDirectHandoff(activeBatch)
      return
    }
    if (
      e.key === 'Enter' &&
      targetContext.isFileDialog &&
      targetContext.directHandoffEnabled &&
      targetContext.accessibilityGranted &&
      activeBatch.length > 0
    ) {
      e.preventDefault()
      if (confirmBeforeInsert && inspectedFileId !== activeBatch[0].fileId && stagedFiles.length === 0) {
        void openPreviewDrawer(activeBatch[0])
        return
      }
      void handleDirectHandoff(activeBatch, 'dialog_inject')
      return
    }
    if (e.key === 'Enter' && activeList[selectedIndex]) {
      e.preventDefault()
      if (confirmBeforeInsert && inspectedFileId !== activeList[selectedIndex].fileId && stagedFiles.length === 0) {
        void openPreviewDrawer(activeList[selectedIndex])
        return
      }
      if (ideAtPathActive && stagedFiles.length === 0) {
        void handleIdeAtPathCopy(activeList[selectedIndex])
        return
      }
      void handleCopyAndDismiss(activeList[selectedIndex])
    } else if (e.key === 'Enter' && stagedFiles.length > 0) {
      e.preventDefault()
      void handleCopyStagedAndDismiss()
    }
  }

  const handleKeyUp = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Tab' && tabDownAtRef.current !== null) {
      const heldMs = performance.now() - tabDownAtRef.current
      tabDownAtRef.current = null
      if (heldMs >= 420 && voiceStateRef.current === 'listening') {
        void stopVoice()
      }
    }
  }

  const showEmptyRow = !isSearching && results.length === 0 && query.trim().length > 0

  return (
    <main
      ref={containerRef}
      data-testid="filo-overlay"
      className={`w-[640px] overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5]/[0.97] backdrop-blur-2xl transition-opacity duration-150 ${
        fadingOut ? 'opacity-0' : 'opacity-100'
      }`}
      style={{ boxShadow: '0 22px 60px rgba(20, 20, 19, 0.16)' }}
    >
      {/* Top 68px Input Well */}
      <div className="flex h-[68px] items-center gap-3.5 px-5">
        <img
          src="/filo-logo.png"
          alt="Fi/o"
          draggable={false}
          className="h-6 w-6 shrink-0 select-none object-contain"
        />

        <input
          ref={inputRef}
          data-testid="overlay-search-input"
          type="text"
          value={query}
          onBeforeInput={(e) => {
            const data = (e as unknown as InputEvent).data
            if (altDigitSuppressRef.current || data === '¡' || data === '™' || data === '£') {
              e.preventDefault()
            }
          }}
          onChange={(e) => {
            userTypedRef.current = true
            conversationalTurnArmedRef.current = false
            lastQueryWasVoiceRef.current = false
            setQuery(e.target.value)
            if (voiceNotice) setVoiceNotice(null)
          }}
          onKeyDown={handleKeyDown}
          onKeyUp={handleKeyUp}
          placeholder="Search files, aliases, or tap Tab to speak"
          autoFocus
          className="h-full w-full bg-transparent text-[17px] font-normal tracking-[-0.01em] text-[#141413] placeholder:text-[#8C877E] focus:outline-none"
        />

        {targetContext.targetApp && targetContext.contextLabel && (
          <span
            data-testid="overlay-context-pill"
            title={targetContext.contextLabel}
            className="hidden shrink-0 items-center gap-1 rounded-full bg-[#EFF6FF] px-2.5 py-0.5 text-[11px] font-medium text-[#1D4ED8] sm:inline-flex"
          >
            <Sparkles className="h-3 w-3" />
            {ideAtPathActive
              ? `${targetContext.targetApp} · ↵ @path`
              : targetContext.targetApp}
          </span>
        )}

        <button
          type="button"
          tabIndex={-1}
          data-testid="overlay-mic-button"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => void triggerVoiceToggle()}
          aria-label="Voice search (Hold or tap Tab)"
          className={`flex h-8 shrink-0 items-center gap-1.5 rounded-full border px-3 transition-all duration-150 ${
            voiceState === 'listening'
              ? 'border-[#1D4ED8]/45 bg-[#1D4ED8]/12 text-[#1D4ED8]'
              : voiceState === 'processing' || voiceState === 'starting'
                ? 'border-[#1D4ED8]/25 bg-[#F2EFE9] text-[#57534E]'
                : 'border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/80 text-[#57534E] hover:border-[rgba(20,20,19,0.2)] hover:text-[#141413]'
          }`}
        >
          {voiceState === 'starting' ? (
            <span className="text-[11.5px] font-medium text-[#8C877E]">Mic…</span>
          ) : voiceState === 'listening' ? (
            <span className="flex h-4 items-center gap-[3px]" aria-label="Listening">
              {WAVE_WEIGHTS.map((w, idx) => (
                <span
                  key={idx}
                  className="w-[2.5px] rounded-full bg-[#1D4ED8] transition-transform duration-75"
                  style={{
                    height: '14px',
                    transform: `scaleY(${Math.max(0.25, Math.min(1, voiceLevel * w * 1.15))})`,
                  }}
                />
              ))}
            </span>
          ) : voiceState === 'processing' ? (
            <span className="text-[11.5px] font-medium text-[#1D4ED8]">Polishing…</span>
          ) : (
            <>
              <Mic className="h-3.5 w-3.5" />
              <kbd className="font-mono text-[11px] text-[#8C877E]">Tab</kbd>
            </>
          )}
        </button>
      </div>

      {/* Zero-Cramp Screen Context Strip (collapses to 0px when inactive or dismissed) */}
      {(targetContext.screenContextLabel || targetContext.screenContextSuppressed) && (
        <div
          data-testid="overlay-screen-context-strip"
          className="flex h-7 items-center justify-between gap-2 border-t border-[rgba(20,20,19,0.06)] bg-[#F2EFE9]/55 px-5 text-[11px]"
        >
          {targetContext.screenContextSuppressed ? (
            <span className="inline-flex items-center gap-1.5 text-[#8C877E]">
              <ShieldCheck className="h-3 w-3 shrink-0 text-[#15803D]" />
              <span>{targetContext.screenContextSuppressed}</span>
            </span>
          ) : (
            <>
              <span
                className="inline-flex min-w-0 items-center gap-1.5 truncate text-[#57534E]"
                title={
                  targetContext.screenContextEntities.length > 0
                    ? `Active screen hints: ${targetContext.screenContextEntities.join(', ')}`
                    : undefined
                }
              >
                <Sparkles className="h-3 w-3 shrink-0 text-[#1D4ED8]" />
                <span className="truncate">
                  {targetContext.screenContextEntities.length > 0 ? 'Reading' : 'Open window:'}{' '}
                  <strong className="font-medium text-[#141413]">{targetContext.screenContextLabel}</strong>
                </span>
              </span>
              <span className="flex shrink-0 items-center gap-2">
                {targetContext.targetApp && (
                  <button
                    type="button"
                    data-testid="overlay-pause-screen-app"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => {
                      const appName = targetContext.targetApp ?? ''
                      setTargetContext((prev) => ({
                        ...prev,
                        screenContextLabel: null,
                        screenContextEntities: [],
                      }))
                      if (appName) {
                        void invokeIpc('block_screen_context_app', { appName }).catch(() => {})
                      }
                      if (query.trim()) void runSearch(query)
                    }}
                    className="text-[10.5px] text-[#8C877E] hover:text-[#141413] hover:underline"
                  >
                    Pause in {targetContext.targetApp}
                  </button>
                )}
                <button
                  type="button"
                  data-testid="overlay-dismiss-screen-context"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    setTargetContext((prev) => ({
                      ...prev,
                      screenContextLabel: null,
                      screenContextEntities: [],
                    }))
                    void invokeIpc('clear_active_screen_context').catch(() => {})
                    if (query.trim()) void runSearch(query)
                  }}
                  aria-label="Clear screen context for this search"
                  className="rounded p-0.5 text-[#8C877E] hover:bg-black/5 hover:text-[#141413]"
                >
                  <X className="h-3 w-3" />
                </button>
              </span>
            </>
          )}
        </div>
      )}

      {showEmptyRow && (
        <div
          data-testid="overlay-no-results"
          className="flex min-h-[54px] items-center justify-between gap-3 border-t border-[rgba(20,20,19,0.07)] px-5 py-2 text-[13px] text-[#57534E]"
        >
          <div className="min-w-0">
            <div>No results found for &ldquo;{query.trim()}&rdquo;</div>
            {guardrailHiddenCount > 0 && (
              <div
                data-testid="overlay-guardrail-notice"
                className="mt-0.5 flex items-center gap-1 text-[11.5px] text-[#15803D]"
              >
                <ShieldCheck className="h-3 w-3 shrink-0" />
                <span>
                  Protected by Vault Guardrail ({guardrailHiddenCount} credential/private match hidden)
                </span>
              </div>
            )}
          </div>
          <div className="flex shrink-0 items-center gap-3">
            {guardrailHiddenCount > 0 ? (
              <button
                type="button"
                onClick={() => void invokeIpc('open_preferences_window', { tab: 'safety' })}
                className="text-[12px] font-medium text-[#1D4ED8] hover:underline"
              >
                Safety settings
              </button>
            ) : (
              <>
                <button
                  type="button"
                  onClick={() => void invokeIpc('open_preferences_window', { tab: 'feedback' })}
                  className="text-[12px] text-[#8C877E] hover:text-[#141413] hover:underline"
                >
                  Report miss
                </button>
                <button
                  type="button"
                  onClick={() => void invokeIpc('open_preferences_window', { tab: 'folders' })}
                  className="text-[12px] text-[#1D4ED8] hover:underline"
                >
                  Check folders
                </button>
              </>
            )}
          </div>
        </div>
      )}

      {/* Natural-Language / Voice Detected Action Banner */}
      {commandIntent?.actionHint && results.length > 0 && (() => {
        const hintObj = commandIntent.actionHint as Record<string, unknown>
        const compatibleHit = findCompatibleResult(hintObj, results, selectedIndex)
        const needsDifferentType = !compatibleHit
        return (
          <div
            data-testid="overlay-detected-action-banner"
            className="flex items-center justify-between gap-3 border-t border-[#1D4ED8]/15 bg-[#EFF6FF]/75 px-4 py-2 text-[12px]"
          >
            <div className="flex min-w-0 items-center gap-2">
              <Wand2 className="h-3.5 w-3.5 shrink-0 text-[#1D4ED8]" />
              <span className="truncate font-medium text-[#141413]">
                {commandIntent.actionLabel}
              </span>
              {compatibleHit ? (
                <span className="hidden truncate text-[#57534E] sm:inline">
                  · on {compatibleHit.filename}
                </span>
              ) : (
                <span className="truncate text-[#B45309]">
                  · No compatible file in top matches
                </span>
              )}
            </div>
            <div className="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                data-testid="overlay-run-detected-action"
                disabled={needsDifferentType || transformingId === 'cmd_intent' || batchBusy}
                onClick={() => void handleExecuteDetectedCommand(false)}
                className="shrink-0 rounded-full border border-[#1D4ED8]/30 bg-white px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8] hover:bg-[#EFF6FF] disabled:opacity-45"
              >
                {transformingId === 'cmd_intent' ? 'Staging…' : 'Run & Stage'}
              </button>
              <button
                type="button"
                data-testid="overlay-run-and-copy-detected"
                disabled={needsDifferentType || transformingId === 'cmd_intent' || batchBusy}
                onClick={() => void handleExecuteDetectedCommand(true)}
                title={`Run transform, copy output cleanly, and dismiss (${pCopy.os === 'macos' ? '⌘⇧↵' : 'Ctrl+Shift+↵'})`}
                className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#1D4ED8] px-3 py-1 text-[11px] font-medium text-white shadow-xs hover:bg-[#1E40AF] disabled:opacity-45"
              >
                <Zap className="h-3 w-3" />
                <span>Run &amp; Copy</span>
                <span className="font-mono text-[10px] opacity-80">
                  {pCopy.os === 'macos' ? '⌘⇧↵' : 'Ctrl+Shift+↵'}
                </span>
              </button>
            </div>
          </div>
        )
      })()}

      {/* Results List or Just-Landed + Pinned Snippets Shelf */}
      {(results.length > 0 || isShelfMode) && (
        <div
          data-testid={isShelfMode ? 'overlay-just-landed-shelf' : 'overlay-results-list'}
          className="max-h-[270px] space-y-1 overflow-y-auto border-t border-[rgba(20,20,19,0.07)] p-2"
        >
          {isShelfMode && (
            <div className="flex items-center justify-between px-2 pb-0.5 text-[10.5px] font-medium text-[#8C877E]">
              <span>Just landed &amp; pinned snippets</span>
              <span className="font-mono" data-testid="overlay-quick-actions-label">
                {getQuickActionLabels(activeList[selectedIndex] ?? activeList[0], pCopy.os === 'macos')}
              </span>
            </div>
          )}
          {activeList.slice(0, isShelfMode ? 3 : showMoreHits ? 6 : 3).map((item, idx) => {
            const isSelected = idx === selectedIndex
            const isStaged = stagedFiles.some((f) => f.fileId === item.fileId)
            const isDragging = draggingId === item.fileId
            const isCopied = copiedId === item.fileId
            const isCellMatch = item.matchType === 'cell'
            const highlightTerms = extractHighlightTerms(query)
            const kindTag = matchKindTag(item)
            const whenLabel = formatRelativeTime(item.modifiedAt)

            return (
              <div
                key={item.fileId}
                data-testid={`overlay-result-row-${idx}`}
                onMouseDown={(e) => {
                  if (e.button !== 0) return
                  if (e.metaKey || e.ctrlKey) {
                    e.preventDefault()
                    toggleStageFile(item)
                    return
                  }
                  setSelectedIndex(idx)
                  dragStartRef.current = { x: e.clientX, y: e.clientY, file: item }
                  dragDispatchedRef.current = false
                }}
                onMouseEnter={() => setSelectedIndex(idx)}
                onDoubleClick={() => void handleCopyAndDismiss(item)}
                className={`group flex min-h-[56px] cursor-grab items-center justify-between gap-3 rounded-[10px] border px-3 py-2 transition-colors duration-100 active:cursor-grabbing ${
                  isDragging ? 'opacity-65' : ''
                } ${
                  isStaged
                    ? 'border-[#1D4ED8]/35 bg-[#EFF6FF]/65 shadow-[0_2px_8px_rgba(29,78,216,0.06)]'
                    : isSelected
                      ? 'border-[rgba(20,20,19,0.12)] bg-white shadow-[0_2px_8px_rgba(20,20,19,0.04)]'
                      : 'border-transparent hover:bg-white/65'
                }`}
              >
                <div className="flex min-w-0 flex-1 items-center gap-3">
                  <button
                    type="button"
                    tabIndex={-1}
                    data-testid={`overlay-select-toggle-${idx}`}
                    aria-label={isStaged ? `Unselect ${item.filename}` : `Select ${item.filename}`}
                    aria-pressed={isStaged}
                    onMouseDown={(e) => e.stopPropagation()}
                    onClick={(e) => {
                      e.stopPropagation()
                      toggleStageFile(item)
                      inputRef.current?.focus()
                    }}
                    className={`relative flex h-8 w-8 shrink-0 items-center justify-center rounded-[8px] transition ${
                      isStaged
                        ? 'bg-[#1D4ED8] text-white'
                        : 'hover:ring-2 hover:ring-[#1D4ED8]/35'
                    }`}
                    title="Click to select multiple files across searches"
                  >
                    {isStaged ? (
                      <Check className="h-4 w-4" />
                    ) : item.thumbnailDataUrl ? (
                      <img
                        src={item.thumbnailDataUrl}
                        alt=""
                        draggable={false}
                        className="h-7 w-7 rounded-[6px] border border-[rgba(20,20,19,0.08)] object-cover"
                      />
                    ) : (
                      <FileIcon extension={item.extension} />
                    )}
                  </button>
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span className="truncate text-[14px] font-medium text-[#141413]">
                        <HighlightedText text={item.filename} terms={highlightTerms} />
                      </span>
                      {kindTag && (
                        <span className="shrink-0 rounded-[5px] bg-[#EFF6FF] px-1.5 py-[0.5px] font-mono text-[10px] font-medium text-[#1D4ED8]">
                          {kindTag}
                        </span>
                      )}
                      {whenLabel && (
                        <span className="shrink-0 text-[11px] text-[#8C877E]">
                          · {whenLabel}
                        </span>
                      )}
                    </div>
                    {isCellMatch ? (
                      <CellMatchSnippet snippet={item.snippet} />
                    ) : (
                      <div
                        className={`mt-0.5 text-[12px] leading-[1.35] text-[#57534E] ${
                          isSelected ? 'line-clamp-2' : 'truncate text-[#8C877E]'
                        }`}
                      >
                        <HighlightedText text={item.snippet} terms={highlightTerms} />
                      </div>
                    )}
                  </div>
                </div>

                <div className="flex shrink-0 items-center gap-1.5">
                  {(isSelected || isCopied || inspectedFileId === item.fileId) && (
                    <>
                      <button
                        type="button"
                        data-testid={`overlay-actions-btn-${idx}`}
                        onMouseDown={(e) => {
                          e.preventDefault()
                          e.stopPropagation()
                        }}
                        onClick={() => void openPreviewDrawer(item)}
                        title={`Preview, transform locally, or pin voice alias (${pCopy.os === 'macos' ? '⌘P' : 'Ctrl+P'})`}
                        className={`inline-flex h-6 items-center gap-1 rounded-[6px] px-2 text-[11px] font-medium transition-colors ${
                          inspectedFileId === item.fileId
                            ? 'bg-[#1D4ED8] text-white'
                            : 'text-[#57534E] hover:bg-[#F2EFE9] hover:text-[#141413]'
                        }`}
                      >
                        <Wand2 className="h-3 w-3" />
                        <span>Actions</span>
                      </button>
                      <button
                        type="button"
                        data-testid="overlay-reveal-selected"
                        onMouseDown={(e) => {
                          e.preventDefault()
                          e.stopPropagation()
                        }}
                        onClick={() => void handleRevealFile(item)}
                        title={`Show in folder (${pCopy.revealShortcut})`}
                        className="inline-flex h-6 w-6 items-center justify-center rounded-[6px] text-[#8C877E] transition-colors hover:bg-[#F2EFE9] hover:text-[#141413]"
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        data-testid="overlay-copy-selected"
                        onMouseDown={(e) => {
                          e.preventDefault()
                          e.stopPropagation()
                        }}
                        onClick={(e) => {
                          if (
                            confirmBeforeInsert &&
                            inspectedFileId !== item.fileId &&
                            stagedFiles.length === 0
                          ) {
                            void openPreviewDrawer(item)
                            return
                          }
                          if (
                            e.metaKey ||
                            e.ctrlKey ||
                            (targetContext.isFileDialog &&
                              targetContext.directHandoffEnabled &&
                              targetContext.accessibilityGranted)
                          ) {
                            void handleDirectHandoff([item])
                          } else if (ideAtPathActive) {
                            void handleIdeAtPathCopy(item)
                          } else {
                            void handleCopyAndDismiss(item)
                          }
                        }}
                        className={`inline-flex items-center gap-1 rounded-[6px] px-2 py-0.5 font-mono text-[11px] transition-colors ${
                          isCopied
                            ? 'bg-[#EEF5F0] text-[#15803D]'
                            : 'bg-[#F2EFE9] text-[#57534E] hover:text-[#141413]'
                        }`}
                      >
                        {isCopied ? (
                          <>
                            <Check className="h-3 w-3" /> Copied
                          </>
                        ) : targetContext.isFileDialog &&
                          targetContext.directHandoffEnabled &&
                          targetContext.accessibilityGranted ? (
                          '↵ Inject'
                        ) : ideAtPathActive ? (
                          '↵ @path'
                        ) : (
                          '↩ Copy'
                        )}
                      </button>
                    </>
                  )}
                  <GripVertical
                    className={`h-4 w-4 transition-opacity ${
                      isSelected
                        ? 'text-[#57534E] opacity-75'
                        : 'text-[#8C877E] opacity-25 group-hover:opacity-75'
                    }`}
                  />
                </div>
              </div>
            )
          })}
          {!isShelfMode && results.length > 0 && !inspectedFileId && (
            <div className="flex items-center justify-between gap-2 px-2 pt-0.5 text-[10.5px] text-[#8C877E]">
              <span className="font-mono truncate" data-testid="overlay-quick-actions-label">
                {lastQueryWasVoiceRef.current
                  ? 'Say "paste it" or ↵ · "second one" · "to Word" · "cancel"'
                  : getQuickActionLabels(activeList[selectedIndex] ?? activeList[0], pCopy.os === 'macos')}
              </span>
              <div className="flex shrink-0 items-center gap-2">
                {allMatchedHits.length > 3 && (
                  <button
                    type="button"
                    data-testid="overlay-toggle-more-hits"
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={() => {
                      const next = !showMoreHits
                      setShowMoreHits(next)
                      setResults(allMatchedHits.slice(0, next ? 6 : 3))
                    }}
                    className="font-medium text-[#1D4ED8] hover:underline"
                  >
                    {showMoreHits
                      ? 'Show top 3'
                      : `+${Math.min(allMatchedHits.length, 6) - 3} more`}
                  </button>
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {/* Human-Buffer Confirm Preview + Local Transform Drawer (strictly read-only on source) */}
      {inspectedFileId && previewInfo && (
        <div
          data-testid="overlay-preview-drawer"
          className="max-h-[265px] overflow-y-auto border-t border-[rgba(20,20,19,0.08)] bg-[#F7F4EE] px-4 py-3 text-[12px]"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <span className="truncate font-medium text-[#141413]">{previewInfo.filename}</span>
                <span className="rounded-full bg-white px-2 py-0.5 font-mono text-[10.5px] text-[#57534E] border border-[rgba(20,20,19,0.08)]">
                  {formatHumanBytes(previewInfo.sizeBytes)}
                </span>
                {previewInfo.pageCount ? (
                  <span className="rounded-full bg-white px-2 py-0.5 font-mono text-[10.5px] text-[#57534E] border border-[rgba(20,20,19,0.08)]">
                    {previewInfo.pageCount} pg
                  </span>
                ) : null}
                {previewInfo.dimensions ? (
                  <span className="rounded-full bg-white px-2 py-0.5 font-mono text-[10.5px] text-[#57534E] border border-[rgba(20,20,19,0.08)]">
                    {previewInfo.dimensions[0]}×{previewInfo.dimensions[1]}
                  </span>
                ) : null}
                {previewInfo.sheetNames && previewInfo.sheetNames.length > 0 ? (
                  <span className="rounded-full bg-white px-2 py-0.5 font-mono text-[10.5px] text-[#57534E] border border-[rgba(20,20,19,0.08)]">
                    {previewInfo.sheetNames.length} sheet{previewInfo.sheetNames.length > 1 ? 's' : ''}
                  </span>
                ) : null}
                <span className="text-[11px] text-[#8C877E]">
                  {formatRelativeTime(previewInfo.modifiedAt)}
                </span>
              </div>
              {previewInfo.previewExcerpt && (
                <div
                  data-testid="overlay-preview-excerpt"
                  className="mt-1 line-clamp-2 rounded-[7px] bg-white/85 px-2.5 py-1 text-[11px] leading-[1.4] text-[#57534E] border border-[rgba(20,20,19,0.06)]"
                >
                  {previewInfo.previewExcerpt}
                </div>
              )}
              <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-[#57534E]">
                <ShieldCheck className="h-3 w-3 text-[#15803D]" />
                <span>Original stays read-only</span>
                {targetContext.targetApp && (
                  <span className="text-[#1D4ED8]">· Ready for {targetContext.targetApp}</span>
                )}
              </div>
            </div>

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                data-testid="overlay-copy-full-text"
                disabled={copyingFullText}
                onClick={() => {
                  const hit = findHitById(previewInfo.fileId)
                  if (hit) void handleCopyFullText(hit)
                }}
                title="Copy full extracted text or sheet rows without staging a file"
                className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-2.5 py-1 text-[11px] font-medium text-[#141413] hover:border-[#1D4ED8] hover:text-[#1D4ED8] disabled:opacity-50"
              >
                <Copy className="h-3 w-3" />
                <span>{copyingFullText ? 'Copying…' : 'Copy Text'}</span>
              </button>
              {transformResult ? (
                <button
                  type="button"
                  data-testid="overlay-confirm-staged-btn"
                  onClick={() => void handleCopyStagedAndDismiss()}
                  className="inline-flex items-center gap-1 rounded-full bg-[#1D4ED8] px-3 py-1 text-[11.5px] font-medium text-white shadow-xs hover:bg-[#1E40AF]"
                >
                  {targetContext.isFileDialog
                    ? 'Confirm & Inject Staged'
                    : targetContext.directHandoffEnabled && targetContext.accessibilityGranted
                      ? 'Confirm & Paste Staged'
                      : 'Confirm & Copy Staged'}
                </button>
              ) : (
                <button
                  type="button"
                  data-testid="overlay-confirm-insert-btn"
                  onClick={() => {
                    const hit = findHitById(previewInfo.fileId)
                    if (!hit) return
                    if (
                      targetContext.directHandoffEnabled &&
                      targetContext.accessibilityGranted
                    ) {
                      void handleDirectHandoff([hit])
                    } else {
                      void handleCopyAndDismiss(hit)
                    }
                  }}
                  className="inline-flex items-center gap-1 rounded-full bg-[#141413] px-3 py-1 text-[11.5px] font-medium text-[#FAF8F5] hover:bg-[#141413]/90"
                >
                  Confirm &amp; Insert ({pCopy.pasteShortcut})
                </button>
              )}
            </div>
          </div>

          {previewInfo.supportedActions.length > 0 && (
            <div className="mt-2.5 space-y-1.5">
              <div className="flex items-center justify-between gap-2">
                <input
                  ref={paletteInputRef}
                  data-testid="overlay-action-filter"
                  type="text"
                  value={paletteFilter}
                  onChange={(e) => setPaletteFilter(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'ArrowDown' && filteredActions.length > 0) {
                      e.preventDefault()
                      e.stopPropagation()
                      setPaletteIndex((prev) => (prev + 1) % filteredActions.length)
                    } else if (e.key === 'ArrowUp' && filteredActions.length > 0) {
                      e.preventDefault()
                      e.stopPropagation()
                      setPaletteIndex(
                        (prev) => (prev - 1 + filteredActions.length) % filteredActions.length,
                      )
                    } else if (e.key === 'Enter' && filteredActions[paletteIndex]) {
                      e.preventDefault()
                      e.stopPropagation()
                      const hit = findHitById(previewInfo.fileId)
                      if (hit) {
                        void handleRunTransform(
                          hit,
                          filteredActions[paletteIndex],
                          e.metaKey || e.ctrlKey || e.shiftKey,
                        )
                      }
                    } else if (e.key === 'Escape') {
                      e.preventDefault()
                      e.stopPropagation()
                      setPaletteFilter('')
                      inputRef.current?.focus()
                    }
                  }}
                  placeholder={`${pCopy.os === 'macos' ? '⌘K' : 'Ctrl+K'} Filter actions (↑/↓ choose · ↵ stage · ${pCopy.pasteShortcut} run & copy)…`}
                  className="min-w-[200px] flex-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-3 py-1 text-[11px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
                />
                {filteredActions[paletteIndex] && (
                  <button
                    type="button"
                    data-testid="overlay-palette-run-copy"
                    onClick={() => {
                      const hit = findHitById(previewInfo.fileId)
                      if (hit) {
                        void handleRunTransform(hit, filteredActions[paletteIndex], true)
                      }
                    }}
                    className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#1D4ED8] px-2.5 py-1 text-[11px] font-medium text-white hover:bg-[#1E40AF]"
                  >
                    <Zap className="h-3 w-3" />
                    <span>Run &amp; Copy</span>
                  </button>
                )}
              </div>
              <div className="flex max-h-[84px] flex-wrap items-center gap-1.5 overflow-y-auto py-0.5">
                {filteredActions.map((spec, idx) => {
                  const hit = findHitById(previewInfo.fileId)
                  const busy = transformingId === spec.id
                  const isHighlighted = idx === paletteIndex
                  return (
                    <button
                      key={spec.id}
                      type="button"
                      data-testid={`overlay-transform-${spec.id}`}
                      disabled={busy || !hit}
                      title={`${spec.hint} — ${pCopy.os === 'macos' ? '⌘' : 'Ctrl'}-click to Run & Copy`}
                      onClick={(e) =>
                        hit &&
                        void handleRunTransform(
                          hit,
                          spec,
                          e.metaKey || e.ctrlKey || e.shiftKey,
                        )
                      }
                      className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium disabled:opacity-50 ${
                        isHighlighted
                          ? 'border-[#1D4ED8] bg-[#EFF6FF] text-[#1D4ED8]'
                          : 'border-[rgba(20,20,19,0.12)] bg-white text-[#141413] hover:border-[#1D4ED8]/40 hover:text-[#1D4ED8]'
                      }`}
                    >
                      {busy ? 'Converting…' : spec.label}
                    </button>
                  )
                })}
                {filteredActions.length === 0 && (
                  <span className="text-[11px] text-[#8C877E]">No matching local action</span>
                )}
                {previewInfo.extension.toLowerCase() === 'pdf' && (
                  <div className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-2 py-0.5">
                    <input
                      data-testid="overlay-split-range-input"
                      type="text"
                      value={splitRangeDraft}
                      onChange={(e) => setSplitRangeDraft(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          e.preventDefault()
                          e.stopPropagation()
                          const hit = findHitById(previewInfo.fileId)
                          if (!hit) return
                          void handleRunTransform(hit, {
                            id: 'pdf_split_custom',
                            label: `Split ${splitRangeDraft}`,
                            hint: 'Extract custom PDF page range',
                            targetExtension: 'pdf',
                            action: { kind: 'pdfSplit', pageRange: splitRangeDraft },
                          })
                        } else if (e.key === 'Escape') {
                          e.preventDefault()
                          e.stopPropagation()
                          inputRef.current?.focus()
                        }
                      }}
                      placeholder="1-2"
                      className="w-11 bg-transparent font-mono text-[11px] text-[#141413] focus:outline-none"
                    />
                    <button
                      type="button"
                      data-testid="overlay-split-range-btn"
                      onClick={() => {
                        const hit = findHitById(previewInfo.fileId)
                        if (!hit) return
                        void handleRunTransform(hit, {
                          id: 'pdf_split_custom',
                          label: `Split ${splitRangeDraft}`,
                          hint: 'Extract custom PDF page range',
                          targetExtension: 'pdf',
                          action: { kind: 'pdfSplit', pageRange: splitRangeDraft },
                        })
                      }}
                      className="text-[11px] font-medium text-[#1D4ED8] hover:underline"
                    >
                      Split
                    </button>
                  </div>
                )}
                <div className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-2 py-0.5">
                  <input
                    data-testid="overlay-rename-copy-input"
                    type="text"
                    value={renameDraft}
                    onChange={(e) => setRenameDraft(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault()
                        e.stopPropagation()
                        const hit = findHitById(previewInfo.fileId)
                        if (!hit || !renameDraft.trim()) return
                        void handleRunTransform(hit, {
                          id: 'stage_rename',
                          label: 'Stage Copy As',
                          hint: 'Create cleanly renamed read-only staged copy',
                          targetExtension: previewInfo.extension,
                          action: { kind: 'stageRenamedCopy', newFilename: renameDraft.trim() },
                        })
                      } else if (e.key === 'Escape') {
                        e.preventDefault()
                        e.stopPropagation()
                        inputRef.current?.focus()
                      }
                    }}
                    placeholder="Clean copy name…"
                    className="w-28 bg-transparent text-[11px] text-[#141413] placeholder:text-[#8C877E] focus:outline-none"
                  />
                  <button
                    type="button"
                    data-testid="overlay-rename-copy-btn"
                    onClick={() => {
                      const hit = findHitById(previewInfo.fileId)
                      if (!hit || !renameDraft.trim()) return
                      void handleRunTransform(hit, {
                        id: 'stage_rename',
                        label: 'Stage Copy As',
                        hint: 'Create cleanly renamed read-only staged copy',
                        targetExtension: previewInfo.extension,
                        action: { kind: 'stageRenamedCopy', newFilename: renameDraft.trim() },
                      })
                    }}
                    className="text-[11px] font-medium text-[#1D4ED8] hover:underline"
                  >
                    Copy As
                  </button>
                </div>
              </div>
            </div>
          )}

          {transformResult && (
            <div
              data-testid="overlay-transform-output"
              className="mt-2 flex items-center justify-between gap-2 rounded-[8px] border border-[#15803D]/25 bg-[#EEF5F0] px-2.5 py-1.5 text-[11.5px] text-[#15803D]"
            >
              <span className="truncate font-medium">
                {transformResult.filename} ({formatHumanBytes(transformResult.sizeBytes)}) ·{' '}
                {transformResult.summary}
              </span>
              <span className="shrink-0 font-mono text-[10.5px]">Staged &amp; ready</span>
            </div>
          )}

          <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
            <Tag className="h-3 w-3 text-[#8C877E]" />
            {previewInfo.aliases.map((a) => (
              <span
                key={a}
                className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]"
              >
                {a}
              </span>
            ))}
            <input
              data-testid="overlay-alias-input"
              type="text"
              value={aliasDraft}
              onChange={(e) => setAliasDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault()
                  e.stopPropagation()
                  const hit = findHitById(previewInfo.fileId)
                  if (hit) void handleSaveAlias(hit)
                } else if (e.key === 'Escape') {
                  e.preventDefault()
                  e.stopPropagation()
                  inputRef.current?.focus()
                }
              }}
              placeholder='Pin voice alias (e.g. "my PAN card")'
              className="min-w-[180px] flex-1 rounded-full border border-[rgba(20,20,19,0.1)] bg-white px-2.5 py-0.5 text-[11px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
            />
            <button
              type="button"
              data-testid="overlay-alias-save"
              onClick={() => {
                const hit = findHitById(previewInfo.fileId)
                if (hit) void handleSaveAlias(hit)
              }}
              className="rounded-full bg-white border border-[rgba(20,20,19,0.12)] px-2.5 py-0.5 text-[11px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
            >
              Pin
            </button>
          </div>
          {aliasNotice && (
            <div data-testid="overlay-alias-notice" className="mt-1 text-[11px] text-[#1D4ED8]">
              {aliasNotice}
            </div>
          )}
        </div>
      )}

      {/* Multi-File Selection Basket (appears cleanly when files are staged or bulk matches exist) */}
      {(stagedFiles.length > 0 || allMatchedHits.length > 1) && (
        <div
          data-testid="overlay-selection-bar"
          className="flex min-h-[36px] flex-wrap items-center justify-between gap-2 border-t border-[rgba(20,20,19,0.07)] bg-[#FAF8F5] px-4 py-1.5 text-[12px]"
        >
          {stagedFiles.length > 0 ? (
            <>
              <div className="flex min-w-0 items-center gap-2">
                <span className="inline-flex h-5 shrink-0 whitespace-nowrap items-center rounded-full bg-[#1D4ED8] px-2.5 text-[11px] font-medium text-white">
                  {stagedFiles.length} selected
                </span>
                <span className="truncate text-[#57534E]">
                  {stagedFiles.map((f) => f.filename).join(', ')}
                </span>
              </div>
              <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                {stagedFiles.filter((f) => f.extension.toLowerCase() === 'pdf').length >= 2 && (
                  <button
                    type="button"
                    data-testid="overlay-batch-merge-pdf"
                    disabled={batchBusy}
                    onClick={() =>
                      void handleRunBatchAction(
                        stagedFiles.filter((f) => f.extension.toLowerCase() === 'pdf'),
                        { kind: 'mergePdfs' },
                      )
                    }
                    className="shrink-0 whitespace-nowrap rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-2.5 py-0.5 font-medium text-[#141413] hover:border-[#1D4ED8] hover:text-[#1D4ED8]"
                  >
                    Merge PDFs
                  </button>
                )}
                {stagedFiles.filter((f) =>
                  ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff', 'tif'].includes(
                    f.extension.toLowerCase(),
                  ),
                ).length >= 2 && (
                  <button
                    type="button"
                    data-testid="overlay-batch-images-pdf"
                    disabled={batchBusy}
                    onClick={() =>
                      void handleRunBatchAction(
                        stagedFiles.filter((f) =>
                          ['png', 'jpg', 'jpeg', 'webp', 'bmp', 'tiff', 'tif'].includes(
                            f.extension.toLowerCase(),
                          ),
                        ),
                        { kind: 'imagesToPdf' },
                      )
                    }
                    className="shrink-0 whitespace-nowrap rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-2.5 py-0.5 font-medium text-[#141413] hover:border-[#1D4ED8] hover:text-[#1D4ED8]"
                  >
                    Images → PDF
                  </button>
                )}
                {stagedFiles.length >= 2 && (
                  <div className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-2 py-0.5">
                    <input
                      data-testid="overlay-batch-rename-input"
                      type="text"
                      value={batchRenamePrefix}
                      onChange={(e) => setBatchRenamePrefix(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          e.preventDefault()
                          e.stopPropagation()
                          if (!batchBusy && batchRenamePrefix.trim()) {
                            void handleRunBatchAction(stagedFiles, {
                              kind: 'stageRenamedBatch',
                              prefix: batchRenamePrefix.trim(),
                            })
                          }
                        } else if (e.key === 'Escape') {
                          e.preventDefault()
                          e.stopPropagation()
                          inputRef.current?.focus()
                        }
                      }}
                      placeholder="Prefix…"
                      className="w-16 bg-transparent text-[11px] text-[#141413] placeholder:text-[#8C877E] focus:outline-none"
                    />
                    <button
                      type="button"
                      data-testid="overlay-batch-rename-btn"
                      disabled={batchBusy || !batchRenamePrefix.trim()}
                      onClick={() =>
                        void handleRunBatchAction(stagedFiles, {
                          kind: 'stageRenamedBatch',
                          prefix: batchRenamePrefix.trim(),
                        })
                      }
                      className="text-[11px] font-medium text-[#1D4ED8] hover:underline disabled:opacity-40"
                    >
                      Rename
                    </button>
                  </div>
                )}
                <button
                  type="button"
                  data-testid="overlay-batch-zip"
                  disabled={batchBusy}
                  onClick={() => void handleRunBatchAction(stagedFiles, { kind: 'zipBundle' })}
                  className="shrink-0 whitespace-nowrap rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-2.5 py-0.5 font-medium text-[#141413] hover:border-[#1D4ED8] hover:text-[#1D4ED8]"
                >
                  Zip (.zip)
                </button>
                <span
                  data-testid="overlay-drag-staged"
                  onMouseDown={(e) => {
                    if (e.button !== 0 || stagedFiles.length === 0) return
                    dragStartRef.current = { x: e.clientX, y: e.clientY, file: stagedFiles[0] }
                    dragDispatchedRef.current = false
                  }}
                  className="shrink-0 whitespace-nowrap cursor-grab rounded-full border border-[#1D4ED8]/35 bg-[#EFF6FF] px-2.5 py-0.5 font-medium text-[#1D4ED8] active:cursor-grabbing"
                >
                  Drag {stagedFiles.length}
                </span>
                <button
                  type="button"
                  data-testid="overlay-handoff-staged"
                  onClick={() => void handleDirectHandoff(stagedFiles)}
                  className="shrink-0 whitespace-nowrap rounded-full bg-[#1D4ED8] px-2.5 py-0.5 font-medium text-white hover:bg-[#1E40AF]"
                  title={`Auto-paste or inject staged files into target window (${pCopy.pasteShortcut})`}
                >
                  {targetContext.isFileDialog
                    ? `↵ Insert ${stagedFiles.length}`
                    : `${pCopy.pasteShortcut} Paste ${stagedFiles.length}`}
                </button>
                <button
                  type="button"
                  data-testid="overlay-copy-staged"
                  onClick={() => void handleCopyStagedAndDismiss()}
                  className="shrink-0 whitespace-nowrap rounded-full bg-[#141413] px-2.5 py-0.5 font-medium text-[#FAF8F5] hover:bg-[#141413]/90"
                >
                  Copy {stagedFiles.length}
                </button>
                <button
                  type="button"
                  data-testid="overlay-clear-staged"
                  onClick={() => {
                    setStagedFiles([])
                    setTransformResult(null)
                    setHandoffNotice(null)
                  }}
                  className="text-[#8C877E] hover:text-[#141413]"
                >
                  Clear
                </button>
              </div>
            </>
          ) : (
            <>
              <span className="text-[#8C877E]">
                Click file icons to pick across searches · {allMatchedHits.length} matching
              </span>
              <button
                type="button"
                data-testid="overlay-select-all"
                onClick={selectAllMatched}
                className="shrink-0 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-2.5 py-0.5 font-medium text-[#141413] hover:border-[rgba(20,20,19,0.28)]"
              >
                Select all ({allMatchedHits.length})
              </button>
            </>
          )}
        </div>
      )}

      {/* Calm Contextual Status Strip */}
      {showStatusStrip && (
        <div
          data-testid="overlay-status-strip"
          className="flex h-[34px] items-center justify-between gap-3 border-t border-[rgba(20,20,19,0.07)] bg-[#F2EFE9]/55 px-5 text-[11.5px] text-[#57534E]"
        >
          {voiceNotice ? (
            <>
              <span className="min-w-0 truncate text-[#1D4ED8]">{voiceNotice}</span>
              <div className="flex shrink-0 items-center gap-1.5">
                {voiceNotice.toLowerCase().includes('microphone') && (
                  <button
                    type="button"
                    onClick={() => void invokeIpc('open_privacy_settings', { pane: 'microphone' })}
                    className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[11px] font-medium text-white shadow-xs hover:bg-[#1E40AF]"
                  >
                    Allow Mic
                  </button>
                )}
                <button
                  type="button"
                  data-testid="overlay-voice-retry"
                  onClick={() => void startVoice()}
                  className="inline-flex shrink-0 items-center gap-1 rounded-full bg-white px-2.5 py-0.5 text-[11px] font-medium text-[#141413] shadow-xs hover:bg-[#FAF8F5]"
                >
                  <RotateCcw className="h-3 w-3 text-[#1D4ED8]" /> Retry
                </button>
                <button
                  type="button"
                  data-testid="overlay-voice-report"
                  onClick={() => void invokeIpc('open_preferences_window', { tab: 'feedback' })}
                  className="shrink-0 text-[11px] text-[#57534E] hover:text-[#141413] hover:underline"
                >
                  Report
                </button>
              </div>
            </>
          ) : voiceState === 'starting' ? (
            <span className="text-[#8C877E]">Opening microphone…</span>
          ) : voiceState === 'listening' ? (
            <>
              <span className="flex items-center gap-2 text-[#141413]">
                <span className="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-[#1D4ED8]" />
                Listening — pause to finish, or click Stop
              </span>
              <button
                type="button"
                onClick={() => void stopVoice()}
                className="shrink-0 font-mono text-[11px] text-[#1D4ED8] hover:underline"
              >
                Stop
              </button>
            </>
          ) : voiceState === 'processing' ? (
            <span className="text-[#1D4ED8]">Polishing your query…</span>
          ) : folderAccessBlocked ? (
            <>
              <span className="min-w-0 truncate text-[#B45309]">
                Downloads &amp; Desktop paused by {pCopy.osLabel} permission
              </span>
              <button
                type="button"
                onClick={() => void invokeIpc('open_privacy_settings', { pane: 'full_disk_access' })}
                className="shrink-0 rounded-full bg-white px-2.5 py-0.5 text-[11px] font-medium text-[#1D4ED8] shadow-xs hover:bg-[#FAF8F5]"
              >
                Allow Access
              </button>
            </>
          ) : handoffNotice ? (
            <div className="flex min-w-0 flex-1 items-center justify-between gap-2">
              <span data-testid="overlay-handoff-notice" className="truncate text-[#1D4ED8]">
                {handoffNotice}
              </span>
              {handoffNotice.toLowerCase().includes('accessibility') && (
                <button
                  type="button"
                  data-testid="overlay-allow-accessibility"
                  onClick={() =>
                    void invokeIpc('request_accessibility_permission')
                      .then(() => invokeIpc('open_privacy_settings', { pane: 'accessibility' }))
                      .catch(() => {})
                  }
                  className="shrink-0 rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[11px] font-medium text-white shadow-xs hover:bg-[#1E40AF]"
                >
                  Allow Auto-Paste
                </button>
              )}
            </div>
          ) : targetContext.isFileDialog ? (
            <span data-testid="overlay-dialog-detected" className="flex items-center gap-1.5 text-[#1D4ED8]">
              <span className="inline-block h-1.5 w-1.5 rounded-full bg-[#1D4ED8]" />
              Upload dialog detected{targetContext.targetApp ? ` in ${targetContext.targetApp}` : ''} — press{' '}
              {pCopy.pasteShortcut} or ↵ to insert
            </span>
          ) : (
            <span className="flex items-center gap-1.5 text-[#8C877E]">
              <span className="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-[#15803D]" />
              Indexing local folders ({indexStatus?.indexedFiles ?? 0} files ready)…
            </span>
          )}
        </div>
      )}
    </main>
  )
}

export default App
