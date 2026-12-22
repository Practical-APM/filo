import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Check, FileSpreadsheet, FileText, FolderOpen, GripVertical, Image as ImageIcon, Mic, RotateCcw } from 'lucide-react'
import { invokeIpc, listenIpc, startNativeDrag } from './ipcClient'
import { platformCopy } from './types/ipc'
import type {
  HandoffOutcome,
  IndexStatus,
  OverlayWokePayload,
  SearchResult,
} from './types/ipc'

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
  if (item.matchType === 'semantic') return 'Meaning'
  if (item.snippet.includes('(OCR)')) return 'OCR'
  if (item.matchType === 'cell') return 'Sheet'
  return null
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
    isFileDialog: boolean
    accessibilityGranted: boolean
    directHandoffEnabled: boolean
  }>({
    targetApp: null,
    isFileDialog: false,
    accessibilityGranted: false,
    directHandoffEnabled: false,
  })
  const [handoffNotice, setHandoffNotice] = useState<string | null>(null)
  const pCopy = platformCopy()

  const containerRef = useRef<HTMLElement>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const latestQueryRef = useRef('')
  const lastHeightRef = useRef(68)
  const tabDownAtRef = useRef<number | null>(null)
  const voiceStateRef = useRef<'idle' | 'starting' | 'listening' | 'processing'>('idle')
  const resultsRef = useRef<SearchResult[]>([])
  const selectedIndexRef = useRef(0)
  const dragStartRef = useRef<{ x: number; y: number; file: SearchResult } | null>(null)
  const dragDispatchedRef = useRef(false)

  useEffect(() => {
    voiceStateRef.current = voiceState
  }, [voiceState])

  useEffect(() => {
    resultsRef.current = results
  }, [results])

  useEffect(() => {
    selectedIndexRef.current = selectedIndex
  }, [selectedIndex])

  useEffect(() => {
    void invokeIpc<string>('get_drag_icon_path').then(setDragIconPath)
    void invokeIpc<IndexStatus>('get_index_status').then(setIndexStatus)
  }, [])

  const syncOverlaySize = useCallback(() => {
    const el = containerRef.current
    if (!el) return
    const measured = Math.max(68, Math.min(500, Math.ceil(el.getBoundingClientRect().height)))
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
    stagedFiles.length,
    isSearching,
    query,
    voiceState,
    voiceNotice,
    indexStatus?.isIndexing,
    folderAccessBlocked,
    targetContext.isFileDialog,
    handoffNotice,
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

  const runSearch = useCallback(async (q: string) => {
    latestQueryRef.current = q
    setIsSearching(true)
    try {
      const hits = await invokeIpc<SearchResult[]>('search_files', {
        query: q,
        mode: 'hybrid',
        limit: 12,
      })
      if (latestQueryRef.current !== q) return
      setAllMatchedHits(hits)
      setResults(hits.slice(0, 3))
      setSelectedIndex(0)
    } catch {
      setAllMatchedHits([])
      setResults([])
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
      setTargetContext({
        targetApp: event.payload?.targetApp ?? null,
        isFileDialog: Boolean(event.payload?.isFileDialog),
        accessibilityGranted: Boolean(event.payload?.accessibilityGranted),
        directHandoffEnabled: Boolean(event.payload?.directHandoffEnabled),
      })
      inputRef.current?.focus()
      if (event.payload?.mode === 'voice') {
        void startVoice(undefined, true)
      } else {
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
        setResults(event.payload.results.slice(0, 3))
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
      if (event.payload.transcript.trim()) {
        setQuery(event.payload.transcript.trim())
      }
    })

    const unlistenVoiceErr = listenIpc<{ message: string }>('voice:error', (event) => {
      setVoiceState('idle')
      setVoiceLevel(0.2)
      setVoiceNotice(event.payload.message || 'Voice capture did not hear speech')
    })

    const unlistenHidden = listenIpc('overlay:hidden', () => {
      setVoiceState('idle')
      setVoiceLevel(0.2)
      setStagedFiles([])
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
      void unlistenHidden.then((fn) => fn())
      void unlistenFolderAccess.then((fn) => fn())
    }
  }, [runSearch, startVoice])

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
    ) => {
      if (files.length === 0) return
      setCopiedId(files[0].fileId)
      const mode =
        explicitMode ?? (targetContext.isFileDialog ? 'dialog_inject' : 'auto_paste')
      try {
        const res = await invokeIpc<HandoffOutcome>('handoff_files', {
          fileIds: files.map((f) => f.fileId),
          mode,
        })
        if (res?.needsAccessibility) {
          setHandoffNotice('Copied — enable Accessibility in Command Center for auto-paste')
        }
        setStagedFiles([])
      } catch {
        await invokeIpc('dismiss_overlay')
      } finally {
        setCopiedId(null)
      }
    },
    [targetContext.isFileDialog],
  )

  const handleCopyStagedAndDismiss = useCallback(async () => {
    if (stagedFiles.length === 0) return
    setCopiedId(stagedFiles[0].fileId)
    try {
      await invokeIpc('copy_files_to_clipboard', {
        fileIds: stagedFiles.map((f) => f.fileId),
      })
      setStagedFiles([])
    } catch {
      await invokeIpc('dismiss_overlay')
    } finally {
      setCopiedId(null)
    }
  }, [stagedFiles])

  const launchNativeDragSync = useCallback(
    (file: SearchResult) => {
      const isFileStaged = stagedFiles.some((f) => f.fileId === file.fileId)
      const items = isFileStaged && stagedFiles.length > 0 ? stagedFiles.map((f) => f.uri) : [file.uri]
      setDraggingId(file.fileId)
      void invokeIpc('set_dragging', { dragging: true, dismiss: false })
      void startNativeDrag(
        {
          item: items,
          icon: dragIconPath,
        },
        () => {
          setFadingOut(true)
          setStagedFiles([])
          window.setTimeout(() => {
            void invokeIpc('set_dragging', { dragging: false, dismiss: true })
          }, 100)
        },
      ).catch(() => {
        setDraggingId(null)
        void invokeIpc('set_dragging', { dragging: false, dismiss: false })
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

    const onWindowKeyDown = (e: KeyboardEvent) => {
      if (e.target === inputRef.current) return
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
        }
        void invokeIpc('dismiss_overlay')
      } else if (
        e.key.toLowerCase() === 'c' &&
        (e.metaKey || e.ctrlKey) &&
        e.shiftKey &&
        resultsRef.current[selectedIndexRef.current]
      ) {
        e.preventDefault()
        void handleCopySnippet(resultsRef.current[selectedIndexRef.current])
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
      if (e.target === inputRef.current) return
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
  }, [handleCopySnippet, handleRevealFile, launchNativeDragSync, startVoice, stopVoice])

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
      }
      void invokeIpc('dismiss_overlay')
      return
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      if (results.length === 0 && query.trim().length === 0) {
        void runSearch('')
      } else if (results.length > 0) {
        setSelectedIndex((prev) => (prev + 1) % results.length)
      }
      return
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault()
      if (results.length > 0) {
        setSelectedIndex((prev) => (prev - 1 + results.length) % results.length)
      }
      return
    }
    if (e.key === 'a' && (e.metaKey || e.ctrlKey) && e.shiftKey && results.length > 0) {
      e.preventDefault()
      selectAllMatched()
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
    const activeBatch =
      stagedFiles.length > 0
        ? stagedFiles
        : results[selectedIndex]
          ? [results[selectedIndex]]
          : []
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && activeBatch.length > 0) {
      e.preventDefault()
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
      void handleDirectHandoff(activeBatch, 'dialog_inject')
      return
    }
    if (e.key === 'Enter' && results[selectedIndex]) {
      e.preventDefault()
      void handleCopyAndDismiss(results[selectedIndex])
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
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={handleKeyDown}
          onKeyUp={handleKeyUp}
          placeholder="Search files, cells, or tap Tab to speak"
          autoFocus
          className="h-full w-full bg-transparent text-[17px] font-normal tracking-[-0.01em] text-[#141413] placeholder:text-[#8C877E] focus:outline-none"
        />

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

      {showEmptyRow && (
        <div
          data-testid="overlay-no-results"
          className="flex h-[54px] items-center justify-between border-t border-[rgba(20,20,19,0.07)] px-5 text-[13px] text-[#57534E]"
        >
          <span>No results found for &ldquo;{query.trim()}&rdquo;</span>
          <div className="flex items-center gap-3">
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
          </div>
        </div>
      )}

      {/* Results List (capped cleanly at 3 rows with seamless multi-file check selection) */}
      {results.length > 0 && (
        <div
          data-testid="overlay-results-list"
          className="max-h-[250px] space-y-1 overflow-y-auto border-t border-[rgba(20,20,19,0.07)] p-2"
        >
          {results.slice(0, 3).map((item, idx) => {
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
                    {isStaged ? <Check className="h-4 w-4" /> : <FileIcon extension={item.extension} />}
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
                  {(isSelected || isCopied) && (
                    <>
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
                            e.metaKey ||
                            e.ctrlKey ||
                            (targetContext.isFileDialog &&
                              targetContext.directHandoffEnabled &&
                              targetContext.accessibilityGranted)
                          ) {
                            void handleDirectHandoff([item])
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
        </div>
      )}

      {/* Multi-File Selection Basket (appears cleanly when files are staged or bulk matches exist) */}
      {(stagedFiles.length > 0 || allMatchedHits.length > 1) && (
        <div
          data-testid="overlay-selection-bar"
          className="flex h-[36px] items-center justify-between gap-3 border-t border-[rgba(20,20,19,0.07)] bg-[#FAF8F5] px-4 text-[12px]"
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
              <div className="flex shrink-0 items-center gap-2">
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
                  onClick={() => setStagedFiles([])}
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
            <span data-testid="overlay-handoff-notice" className="truncate text-[#1D4ED8]">
              {handoffNotice}
            </span>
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
