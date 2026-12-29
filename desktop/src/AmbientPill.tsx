import { useEffect, useRef, useState } from 'react'
import { Copy, FileText, GripVertical, Sparkles, X } from 'lucide-react'
import { invokeIpc, listenIpc, startNativeDrag } from './ipcClient'
import type { PillLandedPayload, TransformOutput } from './types/ipc'

export function AmbientPill() {
  const [item, setItem] = useState<PillLandedPayload | null>(null)
  const [hovered, setHovered] = useState(false)
  const [copied, setCopied] = useState(false)
  const [transformBusy, setTransformBusy] = useState(false)
  const [transformedLabel, setTransformedLabel] = useState<string | null>(null)
  const [dragIconPath, setDragIconPath] = useState('')
  const timerRef = useRef<number | null>(null)

  useEffect(() => {
    void invokeIpc<string>('get_drag_icon_path').then(setDragIconPath).catch(() => {})
    const unlisten = listenIpc<PillLandedPayload>('pill:landed', (ev) => {
      if (ev.payload?.fileId) {
        setItem(ev.payload)
        setCopied(false)
        setTransformedLabel(null)
      }
    })
    return () => {
      void unlisten.then((fn) => fn())
    }
  }, [])

  useEffect(() => {
    if (timerRef.current) {
      window.clearTimeout(timerRef.current)
      timerRef.current = null
    }
    if (!item || hovered) return
    timerRef.current = window.setTimeout(() => {
      void invokeIpc('dismiss_ambient_pill').catch(() => {})
    }, 3200)
    return () => {
      if (timerRef.current) {
        window.clearTimeout(timerRef.current)
        timerRef.current = null
      }
    }
  }, [item, hovered])

  const handleCopy = async () => {
    if (!item) return
    try {
      await invokeIpc('copy_file_to_clipboard', { fileId: item.fileId })
      setCopied(true)
      window.setTimeout(() => {
        void invokeIpc('dismiss_ambient_pill').catch(() => {})
      }, 450)
    } catch {
      void invokeIpc('dismiss_ambient_pill').catch(() => {})
    }
  }

  const itemExt = (item?.extension ?? '').toLowerCase()
  const isPdf = itemExt === 'pdf'
  const isPdfOrDoc = item
    ? ['pdf', 'doc', 'docx', 'txt', 'md'].includes(itemExt)
    : false

  const handleQuickAction = async () => {
    if (!item || transformBusy) return
    setTransformBusy(true)
    try {
      const preset = isPdfOrDoc ? '1' : '2'
      const out = await invokeIpc<TransformOutput>('run_quick_hotkey_transform', {
        fileId: item.fileId,
        preset,
      })
      await invokeIpc('copy_file_to_clipboard', {
        fileId: `staged:${out.stagedPath}`,
      })
      setTransformedLabel(isPdf ? 'Shrunk' : 'PDF Ready')
      window.setTimeout(() => {
        void invokeIpc('dismiss_ambient_pill').catch(() => {})
      }, 650)
    } catch {
      setTransformedLabel(null)
    } finally {
      setTransformBusy(false)
    }
  }

  const handleDragStart = async () => {
    if (!item) return
    try {
      const payload = await invokeIpc<{ uri: string; iconPath: string }>('start_drag_out', {
        fileId: item.fileId,
      })
      await startNativeDrag(
        {
          item: [payload.uri],
          icon: payload.iconPath || dragIconPath,
        },
        (ev) => {
          const dropped = !ev || ev.result === 'Dropped'
          void invokeIpc('finish_drag_out', { dismiss: dropped }).catch(() => {})
          if (dropped) {
            void invokeIpc('dismiss_ambient_pill').catch(() => {})
          }
        },
      )
    } catch {
      void invokeIpc('finish_drag_out', { dismiss: false }).catch(() => {})
    }
  }

  return (
    <div
      className="flex h-screen w-screen items-center justify-center bg-transparent p-1 select-none"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
    >
      <div
        role="region"
        aria-label="Just landed file"
        title="Drag to attach · Right-click to reveal folder"
        onContextMenu={(e) => {
          if (!item) return
          e.preventDefault()
          void invokeIpc('reveal_file_in_finder', { fileId: item.fileId }).catch(() => {})
        }}
        onMouseDown={(e) => {
          if (e.button === 0 && !(e.target as HTMLElement).closest('button')) {
            void handleDragStart()
          }
        }}
        className="flex h-[38px] w-full cursor-grab items-center justify-between gap-2 rounded-full border border-[#D9D5CE] bg-[#FCFBF8]/95 px-3 text-[#171717] shadow-[0_8px_24px_rgba(20,20,19,0.14)] backdrop-blur-md active:cursor-grabbing"
      >
        <div className="flex min-w-0 flex-1 items-center gap-2">
          <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500" />
          <GripVertical className="h-3.5 w-3.5 shrink-0 text-[#9CA3AF]" strokeWidth={1.75} />
          {item?.thumbnailDataUrl ? (
            <img
              src={item.thumbnailDataUrl}
              alt=""
              draggable={false}
              className="h-6 w-6 shrink-0 rounded-[6px] border border-black/10 object-cover"
            />
          ) : (
            <FileText className="h-3.5 w-3.5 shrink-0 text-[#2563EB]" strokeWidth={1.75} />
          )}
          <span className="truncate text-[12px] font-medium tracking-[-0.01em] text-[#171717]">
            {item?.filename ?? 'Recent drop'}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            disabled={transformBusy}
            title={isPdf ? 'Make a smaller copy' : 'Stage clean PDF copy'}
            onClick={() => void handleQuickAction()}
            className="inline-flex h-5 items-center gap-0.5 rounded-full border border-[#D9D5CE] bg-white px-2 text-[10px] font-medium text-[#1D4ED8] transition hover:bg-[#EFF6FF] disabled:opacity-50"
          >
            <Sparkles className="h-2.5 w-2.5" strokeWidth={1.8} />
            {transformedLabel ?? (isPdf ? 'Shrink' : 'PDF')}
          </button>
          <button
            type="button"
            title="Copy file to clipboard"
            onClick={() => void handleCopy()}
            className="inline-flex h-5 items-center gap-1 rounded-full bg-[#141413] px-2 text-[10.5px] font-medium text-white transition hover:bg-[#27272A]"
          >
            <Copy className="h-2.5 w-2.5" strokeWidth={1.8} />
            {copied ? 'Copied' : 'Grab'}
          </button>
          <button
            type="button"
            title="Dismiss"
            onClick={() => void invokeIpc('dismiss_ambient_pill').catch(() => {})}
            className="inline-flex h-5 w-5 items-center justify-center rounded-full text-[#78716C] transition hover:bg-black/5 hover:text-[#171717]"
          >
            <X className="h-3 w-3" strokeWidth={1.75} />
          </button>
        </div>
      </div>
    </div>
  )
}
