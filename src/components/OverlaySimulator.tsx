import { useEffect, useMemo, useRef, useState } from 'react'
import {
  Check,
  FileSpreadsheet,
  FileText,
  GripVertical,
  Mic,
  Paperclip,
  RotateCcw,
} from 'lucide-react'
import { MOCK_FILES, MockFileEntry, VOICE_PRESETS } from '../data/mockFiles'
import { Wordmark } from './Wordmark'

function FileTypeBadge({ extension }: { extension: MockFileEntry['extension'] }) {
  const palette: Record<MockFileEntry['extension'], string> = {
    xlsx: 'bg-[#EEF5F0] text-[#15803D] border-[#15803D]/15',
    pdf: 'bg-[#EFF6FF] text-[#1D4ED8] border-[#1D4ED8]/20',
    docx: 'bg-[#E8F0FE] text-[#1E40AF] border-[#1E40AF]/15',
    md: 'bg-[#F2EFE9] text-[#57534E] border-[rgba(20,20,19,0.1)]',
  }

  const Icon = extension === 'xlsx' ? FileSpreadsheet : FileText

  return (
    <div
      className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-[10px] border ${palette[extension]}`}
    >
      <Icon className="h-4 w-4 stroke-[1.75]" />
    </div>
  )
}

export function OverlaySimulator() {
  const [query, setQuery] = useState('8849')
  const [selectedIndex, setSelectedIndex] = useState(0)
  const [isListening, setIsListening] = useState(false)
  const [voicePresetIndex, setVoicePresetIndex] = useState(0)
  const [copiedFile, setCopiedFile] = useState<string | null>(null)
  const [droppedTarget, setDroppedTarget] = useState<{
    app: string
    filename: string
  } | null>(null)
  const [draggingId, setDraggingId] = useState<string | null>(null)
  const [dragOverApp, setDragOverApp] = useState<string | null>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const voiceTimersRef = useRef<number[]>([])

  const results = useMemo(() => {
    const normalized = query.trim().toLowerCase()
    if (!normalized) {
      return MOCK_FILES.slice(0, 4)
    }

    const tokens = normalized.split(/\s+/).filter(Boolean)
    return MOCK_FILES.filter((item) => {
      const haystack = [
        item.filename,
        item.path,
        item.snippet,
        item.cellPill
          ? `${item.cellPill.sheet} ${item.cellPill.col} ${item.cellPill.value}`
          : '',
        ...item.keywords,
      ]
        .join(' ')
        .toLowerCase()
      return tokens.every((token) => haystack.includes(token))
    })
  }, [query])

  const safeIndex = results.length === 0 ? -1 : Math.min(selectedIndex, results.length - 1)

  const clearVoiceTimers = () => {
    voiceTimersRef.current.forEach((timerId) => window.clearTimeout(timerId))
    voiceTimersRef.current = []
  }

  useEffect(() => {
    return () => clearVoiceTimers()
  }, [])

  const triggerSimulatedVoice = () => {
    if (isListening) {
      clearVoiceTimers()
      setIsListening(false)
      return
    }

    clearVoiceTimers()
    setIsListening(true)
    setDroppedTarget(null)
    setCopiedFile(null)

    const phrase = VOICE_PRESETS[voicePresetIndex % VOICE_PRESETS.length]
    setVoicePresetIndex((prev) => prev + 1)
    setQuery('')

    const words = phrase.split(' ')
    words.forEach((_, idx) => {
      const timerId = window.setTimeout(() => {
        setQuery(words.slice(0, idx + 1).join(' '))
        setSelectedIndex(0)
        if (idx === words.length - 1) {
          const stopId = window.setTimeout(() => {
            setIsListening(false)
          }, 320)
          voiceTimersRef.current.push(stopId)
        }
      }, 170 * (idx + 1))
      voiceTimersRef.current.push(timerId)
    })
  }

  const handleCopyResult = (file: MockFileEntry) => {
    setCopiedFile(file.filename)
    window.setTimeout(() => {
      setCopiedFile((current) => (current === file.filename ? null : current))
    }, 1800)
  }

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Tab') {
      e.preventDefault()
      triggerSimulatedVoice()
      return
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      if (results.length > 0) {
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
    if (e.key === 'Enter' && safeIndex >= 0) {
      e.preventDefault()
      handleCopyResult(results[safeIndex])
      return
    }
    if (e.key === 'Escape') {
      e.preventDefault()
      clearVoiceTimers()
      setIsListening(false)
      setQuery('')
      setSelectedIndex(0)
    }
  }

  const handleDropToTarget = (appName: string, e: React.DragEvent) => {
    e.preventDefault()
    setDragOverApp(null)
    const fileId = e.dataTransfer.getData('text/plain') || draggingId
    const matched = MOCK_FILES.find((f) => f.id === fileId) ?? results[0]
    if (!matched) return

    setDraggingId(null)
    setDroppedTarget({ app: appName, filename: matched.filename })
  }

  const dropTargets = [
    { name: 'Gmail', hint: 'Compose · Attach file' },
    { name: 'Slack', hint: '#finance · Drop to upload' },
    { name: 'Claude', hint: 'New chat · Drop context' },
  ]

  return (
    <div className="mx-auto w-full max-w-[680px]">
      {/* Quick try presets */}
      <div className="mb-3 flex flex-wrap items-center justify-center gap-2 text-[12px] text-[#8C877E]">
        <span>Try:</span>
        {[
          { label: '8849', value: '8849' },
          { label: 'vendor contract', value: 'vendor agreement' },
        ].map((preset) => (
          <button
            key={preset.value}
            type="button"
            onClick={() => {
              clearVoiceTimers()
              setIsListening(false)
              setQuery(preset.value)
              setSelectedIndex(0)
              setDroppedTarget(null)
              inputRef.current?.focus()
            }}
            className="rounded-full border border-[rgba(20,20,19,0.08)] bg-white/80 px-3 py-1 text-[12px] text-[#57534E] transition hover:border-[rgba(20,20,19,0.22)] hover:text-[#141413]"
          >
            {preset.label}
          </button>
        ))}
        <button
          type="button"
          onClick={triggerSimulatedVoice}
          className="inline-flex items-center gap-1.5 rounded-full border border-[#1D4ED8]/30 bg-[#1D4ED8]/10 px-3 py-1 text-[12px] font-medium text-[#1D4ED8] transition hover:bg-[#1D4ED8]/15"
        >
          <Mic className="h-3 w-3" />
          Try voice
        </button>
      </div>

      {/* Interactive 640px Fi/o Overlay */}
      <div
        className="mx-auto w-full max-w-[640px] overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.09)] bg-[#FAF8F5]/97 backdrop-blur-xl transition-all duration-200"
        style={{ boxShadow: '0 22px 60px rgba(20, 20, 19, 0.14)' }}
      >
        {/* Top Search Well (68px) */}
        <div className="flex h-[68px] items-center gap-3.5 border-b border-[rgba(20,20,19,0.07)] bg-white/80 px-5">
          <div className="shrink-0 select-none">
            <Wordmark size="md" />
          </div>

          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              setSelectedIndex(0)
              setDroppedTarget(null)
            }}
            onKeyDown={handleKeyDown}
            placeholder="Search files, spreadsheets, or tap Tab to speak"
            aria-label="Interactive Fi/o search preview"
            className="h-full w-full bg-transparent text-[17px] font-normal tracking-[-0.01em] text-[#141413] placeholder:text-[#8C877E] focus:outline-none"
          />

          <button
            type="button"
            onClick={triggerSimulatedVoice}
            title="Toggle simulated voice search (Tab)"
            className={`flex h-8 shrink-0 items-center gap-1.5 rounded-full border px-3 transition ${
              isListening
                ? 'border-[#1D4ED8]/45 bg-[#1D4ED8]/12 text-[#1D4ED8]'
                : 'border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/85 text-[#57534E] hover:border-[rgba(20,20,19,0.2)] hover:text-[#141413]'
            }`}
          >
            {isListening ? (
              <span className="flex h-4 items-center gap-[3px]" aria-label="Listening">
                {[0, 1, 2, 3, 4].map((bar) => (
                  <span
                    key={bar}
                    className="filo-wave-bar h-3.5 w-[2.5px] rounded-full bg-[#1D4ED8]"
                    style={{ animationDelay: `${bar * 0.11}s` }}
                  />
                ))}
              </span>
            ) : (
              <>
                <Mic className="h-3.5 w-3.5" />
                <kbd className="font-mono text-[11px] text-[#8C877E]">Tab</kbd>
              </>
            )}
          </button>
        </div>

        {/* Result Cards */}
        <div className="max-h-[300px] space-y-1 overflow-y-auto p-2">
          {results.length === 0 ? (
            <div className="flex h-[78px] flex-col items-center justify-center text-center">
              <p className="text-[13.5px] text-[#57534E]">
                No matching files for <span className="font-medium text-[#141413]">{query}</span>
              </p>
              <button
                type="button"
                onClick={() => setQuery('8849')}
                className="mt-1 inline-flex items-center gap-1 text-[12px] text-[#1D4ED8] hover:underline"
              >
                <RotateCcw className="h-3 w-3" />
                Reset demo
              </button>
            </div>
          ) : (
            results.map((item, idx) => {
              const isSelected = idx === safeIndex
              const isDragging = draggingId === item.id
              return (
                <div
                  key={item.id}
                  draggable
                  onDragStart={(e) => {
                    e.dataTransfer.setData('text/plain', item.id)
                    e.dataTransfer.effectAllowed = 'copy'
                    setDraggingId(item.id)
                    setSelectedIndex(idx)
                  }}
                  onDragEnd={() => {
                    setDraggingId(null)
                    setDragOverApp(null)
                  }}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => handleCopyResult(item)}
                  className={`group flex h-[56px] cursor-grab items-center justify-between gap-3 rounded-[10px] border px-3 transition-all duration-150 active:cursor-grabbing ${
                    isDragging ? 'scale-[0.98] opacity-70' : ''
                  } ${
                    isSelected
                      ? 'border-[rgba(20,20,19,0.12)] bg-white shadow-[0_2px_8px_rgba(20,20,19,0.04)]'
                      : 'border-transparent bg-transparent hover:bg-white/65'
                  }`}
                >
                  <div className="flex min-w-0 flex-1 items-center gap-3">
                    <FileTypeBadge extension={item.extension} />
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-left text-[14px] font-medium text-[#141413]">
                        {item.filename}
                      </div>

                      {item.cellPill ? (
                        <div className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[12px]">
                          <span className="min-w-0 truncate text-[#8C877E]">
                            {item.cellPill.sheet} · Row {item.cellPill.row} · {item.cellPill.col}
                          </span>
                          <span className="shrink-0 rounded-[5px] bg-[#E8F0FE]/85 px-1.5 py-[1px] font-mono text-[11px] font-medium text-[#1E40AF]">
                            {item.cellPill.value}
                          </span>
                        </div>
                      ) : (
                        <div className="mt-0.5 truncate text-left text-[12px] text-[#8C877E]">
                          {item.snippet}
                        </div>
                      )}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-2">
                    {isSelected && (
                      <span className="hidden rounded-[6px] bg-[#F2EFE9] px-2 py-0.5 font-mono text-[11px] text-[#57534E] sm:inline-block">
                        {copiedFile === item.filename ? 'Copied' : '↩ Copy'}
                      </span>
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
            })
          )}
        </div>

        {isListening && (
          <div className="flex h-[30px] items-center gap-2 border-t border-[rgba(20,20,19,0.07)] bg-[#F2EFE9]/55 px-5 text-[11.5px] text-[#141413]">
            <span className="inline-block h-1.5 w-1.5 animate-pulse rounded-full bg-[#1D4ED8]" />
            <span>Listening — stops automatically when you pause</span>
          </div>
        )}
      </div>

      {/* Simulated Drop Targets */}
      <div className="mx-auto mt-3 grid max-w-[640px] grid-cols-3 gap-2.5">
        {dropTargets.map((target) => {
          const isOver = dragOverApp === target.name
          const justDropped = droppedTarget?.app === target.name

          return (
            <div
              key={target.name}
              onDragOver={(e) => {
                e.preventDefault()
                setDragOverApp(target.name)
              }}
              onDragLeave={() => setDragOverApp(null)}
              onDrop={(e) => handleDropToTarget(target.name, e)}
              className={`flex min-h-[58px] items-center justify-between rounded-[12px] border border-dashed px-3 py-2 text-left transition ${
                isOver
                  ? 'border-[#1D4ED8] bg-[#1D4ED8]/10'
                  : justDropped
                    ? 'border-[#15803D]/40 bg-[#15803D]/5'
                    : 'border-[rgba(20,20,19,0.16)] bg-white/60'
              }`}
            >
              <div className="min-w-0">
                <div className="text-[12.5px] font-medium text-[#141413]">{target.name}</div>
                <div className="truncate text-[11px] text-[#8C877E]">
                  {justDropped ? `Attached ${droppedTarget.filename}` : target.hint}
                </div>
              </div>
              {justDropped ? (
                <Check className="h-4 w-4 shrink-0 text-[#15803D]" />
              ) : (
                <Paperclip className="h-3.5 w-3.5 shrink-0 text-[#8C877E]" />
              )}
            </div>
          )
        })}
      </div>
    </div>
  )
}
