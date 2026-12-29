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
    contextLabel: 'One-Key Voice',
    headline: 'Hold one key, speak normally, and drop the file straight in.',
    followUp:
      'Hold Right Option (or Right Alt on Windows) to ask for a contract while replying to mail—zero background mic listening unless you opt into “Hey Fi/o”.',
    shortcutNote: 'Hold Right ⌥ / Right Alt · Press ⌘↵ to paste straight in',
  },
  {
    id: 'excel',
    contextLabel: 'Spreadsheets',
    headline: 'Copy one spreadsheet row without opening Excel.',
    followUp:
      'Ask softly or speak loudly for an invoice number—even in a noisy room—and copy just that matching line straight into chat.',
    shortcutNote: 'Press ⌘⇧C to copy just that line',
  },
  {
    id: 'ocr',
    contextLabel: 'Screenshots, Cutouts & PDFs',
    headline: 'Remove image backgrounds, combine receipts, and search inside scans.',
    followUp:
      'Grab fresh screenshots from your corner, extract clean subject cutouts offline, merge receipt photos into one smaller PDF, or search text inside scans.',
    shortcutNote: 'Your original files never change',
  },
  {
    id: 'dialog',
    contextLabel: 'Smart Voice',
    headline: 'Change your mind mid-sentence and skip folder hunting.',
    followUp:
      'Say “Q3 deck, wait no, Tuesday’s invoice”—Fi/o gets the right file, keeps passwords hidden, and fills upload popups for you.',
    shortcutNote: 'No more digging through nested folders',
  },
  {
    id: 'mcp',
    contextLabel: 'AI Assistants',
    headline: 'Let AI assistants read only the folders you pick.',
    followUp:
      'Let Claude or Cursor look inside one approved folder—never your whole computer—without uploading a single file.',
    shortcutNote: 'Everything stays private on your computer',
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
