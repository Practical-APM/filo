import { useCallback, useEffect, useRef, useState } from 'react'
import { DemoRecorderStage, type DemoSceneId } from './DemoRecorderStage'
import { MacBookFrame } from './MacBookFrame'

export interface WorkflowCaseSpec {
  id: DemoSceneId
  contextLabel: string
  headline: string
  followUp: string
  shortcutNote: string
}

const WORKFLOW_CASES: WorkflowCaseSpec[] = [
  {
    id: 'gmail',
    contextLabel: 'Emails',
    headline: 'Attach any file without leaving your draft.',
    followUp:
      'Stop digging through Downloads while someone waits on your reply. Find your contract and press ⌘↵ to paste it straight into your open draft.',
    shortcutNote: 'Option + Space · Press ⌘↵ to paste straight in',
  },
  {
    id: 'excel',
    contextLabel: 'Team Chats',
    headline: 'Pull one invoice out of a thousand-row sheet.',
    followUp:
      'Ask out loud—"last excel file I edited"—or name the invoice number. Fi/o clears background room chatter and drops the sheet straight into Slack.',
    shortcutNote: 'Option + Shift + Space · Built-in noise cleanup',
  },
  {
    id: 'ocr',
    contextLabel: 'Receipts & Forms',
    headline: 'Pick across folders and fill upload forms in one move.',
    followUp:
      'Receipts like IMG_4821.png and scanned PDFs match by printed text. Stage files across folders and attach them straight into web upload forms.',
    shortcutNote: 'Multi-folder batch · Works on IMG_ photos & scanned PDFs',
  },
  {
    id: 'dialog',
    contextLabel: 'File Popups',
    headline: 'Skip nested folders inside any Open popup.',
    followUp:
      'When an app opens that clunky system file chooser, ask Fi/o naturally—"invoice from last Tuesday"—and inject the right PDF straight in.',
    shortcutNote: 'Natural date memory · Auto-fills Open & Upload popups',
  },
  {
    id: 'mcp',
    contextLabel: 'AI Tools',
    headline: 'Hand your AI the right file from memory.',
    followUp:
      'Connect Claude, Cursor, or custom agents to read exact local spreadsheets and notes—locked strictly to the folders you approve.',
    shortcutNote: '7 read-only tools · Folder-scoped · Zero cloud uploads',
  },
]

export function VideoShowcase() {
  const trackRef = useRef<HTMLDivElement>(null)
  const [scrollState, setScrollState] = useState({
    activeIdx: 0,
    opacity: 1,
    translateY: 0,
  })

  // Strictly bind chapter visibility & MacBook scene to vertical scroll progress.
  useEffect(() => {
    let raf = 0

    const updateFromScroll = () => {
      raf = 0
      const el = trackRef.current
      if (!el) return
      const rect = el.getBoundingClientRect()
      const scrollable = Math.max(1, el.offsetHeight - window.innerHeight)
      const progress = Math.max(0, Math.min(0.9999, -rect.top / scrollable))

      const rawIdx = Math.min(WORKFLOW_CASES.length - 1, Math.floor(progress * WORKFLOW_CASES.length))
      const sliceSpan = 1 / WORKFLOW_CASES.length
      const localP = (progress - rawIdx * sliceSpan) / sliceSpan

      // Smooth appear (0..0.14), long calm dwell for reading (0.14..0.86), clean disappear (0.86..1.0).
      let opacity = 1
      let translateY = 0
      if (rawIdx > 0 && localP < 0.14) {
        const t = localP / 0.14
        opacity = t
        translateY = (1 - t) * 20
      } else if (rawIdx < WORKFLOW_CASES.length - 1 && localP > 0.86) {
        const t = (1 - localP) / 0.14
        opacity = t
        translateY = -(1 - t) * 20
      }

      setScrollState((prev) =>
        prev.activeIdx === rawIdx &&
        Math.abs(prev.opacity - opacity) < 0.01 &&
        Math.abs(prev.translateY - translateY) < 0.3
          ? prev
          : { activeIdx: rawIdx, opacity, translateY },
      )
    }

    const onScroll = () => {
      if (!raf) raf = window.requestAnimationFrame(updateFromScroll)
    }

    updateFromScroll()
    window.addEventListener('scroll', onScroll, { passive: true })
    window.addEventListener('resize', onScroll)
    return () => {
      if (raf) window.cancelAnimationFrame(raf)
      window.removeEventListener('scroll', onScroll)
      window.removeEventListener('resize', onScroll)
    }
  }, [])

  const scrollToScene = useCallback((id: DemoSceneId) => {
    const idx = WORKFLOW_CASES.findIndex((c) => c.id === id)
    const el = trackRef.current
    if (idx < 0 || !el) return
    const trackTop = el.getBoundingClientRect().top + window.scrollY
    const scrollable = Math.max(1, el.offsetHeight - window.innerHeight)
    const targetProgress = (idx + 0.45) / WORKFLOW_CASES.length
    window.scrollTo({
      top: trackTop + scrollable * targetProgress,
      behavior: 'smooth',
    })
  }, [])

  const activeCase = WORKFLOW_CASES[scrollState.activeIdx] ?? WORKFLOW_CASES[0]

  return (
    <section
      ref={trackRef}
      data-testid="video-showcase"
      className="mx-auto w-full max-w-[1400px] text-left lg:relative lg:h-[430vh]"
    >
      {/* Desktop: Strict Scroll-Locked Sticky Stage (1 active story + large MacBook) */}
      <div className="hidden lg:sticky lg:top-8 lg:pt-6 lg:block">
        <div className="grid w-full grid-cols-12 items-center gap-10">
          {/* Left Narrative — Pure Unboxed Typography bound strictly to scroll */}
          <div className="col-span-4 pr-2">
            <div
              key={activeCase.id}
              data-testid={`story-chapter-${activeCase.id}`}
              style={{
                opacity: scrollState.opacity,
                transform: `translateY(${scrollState.translateY.toFixed(1)}px)`,
              }}
              className="transition-[opacity,transform] duration-75 will-change-transform"
            >
              <div className="font-narrative text-[14px] font-semibold tracking-[0.02em] text-[#1D4ED8]">
                {activeCase.contextLabel}
              </div>

              <h2 className="font-editorial mt-3 text-[40px] leading-[1.08] font-normal tracking-[-0.02em] text-[#141413]">
                {activeCase.headline}
              </h2>

              <p className="font-narrative mt-5 max-w-[36ch] text-[17.5px] leading-[1.65] text-[#57534E]">
                {activeCase.followUp}
              </p>

              <p className="font-narrative mt-6 text-[13.5px] font-medium text-[#8C877E]">
                {activeCase.shortcutNote}
              </p>
            </div>

            {/* Subtle minimal scroll-progress dots (zero boxes) */}
            <div className="mt-10 flex items-center gap-2.5">
              {WORKFLOW_CASES.map((item, idx) => {
                const isCurrent = idx === scrollState.activeIdx
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-label={`Jump to ${item.contextLabel}`}
                    data-testid={`video-tab-${item.id}`}
                    onClick={() => scrollToScene(item.id)}
                    className={`h-1.5 rounded-full transition-all duration-200 ${
                      isCurrent ? 'w-7 bg-[#1D4ED8]' : 'w-2 bg-[rgba(20,20,19,0.16)] hover:bg-[rgba(20,20,19,0.35)]'
                    }`}
                  />
                )
              })}
            </div>
          </div>

          {/* Right: Bigger Sticky Physical MacBook Pro */}
          <div className="col-span-8">
            <MacBookFrame>
              <DemoRecorderStage
                scene={activeCase.id}
                autoPlay
                onSelectScene={scrollToScene}
              />
            </MacBookFrame>
          </div>
        </div>
      </div>

      {/* Mobile / Tablet experience (clean interactive scene cards + vertical stack) */}
      <div className="space-y-12 sm:space-y-16 lg:hidden">
        {WORKFLOW_CASES.map((item) => (
          <div key={item.id} className="space-y-4">
            <div>
              <div className="font-narrative text-[12.5px] font-semibold tracking-[0.02em] text-[#1D4ED8] sm:text-[13.5px]">
                {item.contextLabel}
              </div>
              <h2 className="font-editorial mt-1.5 text-[27px] leading-[1.12] text-[#141413] sm:text-[32px]">
                {item.headline}
              </h2>
              <p className="font-narrative mt-2.5 text-[15px] leading-[1.6] text-[#57534E] sm:text-[16px]">
                {item.followUp}
              </p>
              <p className="font-narrative mt-2 text-[12.5px] font-medium text-[#8C877E]">
                {item.shortcutNote}
              </p>
            </div>
            <MacBookFrame>
              <DemoRecorderStage scene={item.id} autoPlay />
            </MacBookFrame>
          </div>
        ))}
      </div>
    </section>
  )
}
