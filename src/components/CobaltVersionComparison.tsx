import { useEffect, useMemo, useRef, useState } from 'react'
import {
  STAGE_CONCEPTS,
  type CobaltStageController,
  type LeaderScreenProjection,
  type StageMetricDatum,
} from './cobaltStageTypes'

export type ComparisonVersionId =
  | 'v0.5.0'
  | 'v0.4.4'
  | 'v0.4.3'
  | 'v0.4.1'
  | 'v0.4'
  | 'v0.3.6'
  | 'v0.3'
  | 'v0.2'

export interface ComparisonMetricRow {
  id: string
  metric: string
  unitHint: 'Higher is better' | 'Lower is better'
  higherIsBetter: boolean
  axisMin?: number
  numeric: Record<ComparisonVersionId, number>
  values: Record<ComparisonVersionId, string>
  deltaLabel: (
    from: ComparisonVersionId,
    to: ComparisonVersionId,
  ) => { text: string; tone: 'better' | 'regressed' | 'steady' }
}

interface CobaltVersionComparisonProps {
  metrics: ComparisonMetricRow[]
  compareFrom: ComparisonVersionId
  compareTo: ComparisonVersionId
  onChangeFrom: (v: ComparisonVersionId) => void
  onChangeTo: (v: ComparisonVersionId) => void
}

const RELEASE_OPTIONS: ComparisonVersionId[] = [
  'v0.5.0',
  'v0.4.4',
  'v0.4.3',
  'v0.4.1',
  'v0.4',
  'v0.3.6',
  'v0.3',
  'v0.2',
]

const CHRONO_OPTIONS: ComparisonVersionId[] = [...RELEASE_OPTIONS].reverse()

// Physical scale bounds calibrated to real macOS telemetry across v0.2 – v0.5.0
const METRIC_BOUNDS: Record<string, { minScale: number; maxScale: number }> = {
  'voice-acc': { minScale: 95, maxScale: 100 },
  'voice-speed': { minScale: 100, maxScale: 240 },
  'pdf-ocr': { minScale: 240, maxScale: 360 },
  'meaning-speed': { minScale: 18, maxScale: 28 },
  'peak-ram': { minScale: 160, maxScale: 245 },
  'dmg-size': { minScale: 18, maxScale: 25 },
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v))

export function CobaltVersionComparison({
  metrics,
  compareFrom,
  compareTo,
  onChangeFrom,
  onChangeTo,
}: CobaltVersionComparisonProps) {
  const stageWrapRef = useRef<HTMLDivElement>(null)
  const canvasRef = useRef<HTMLCanvasElement>(null)
  const controllerRef = useRef<CobaltStageController | null>(null)
  const svgDotRef = useRef<SVGRectElement>(null)
  const svgLineRef = useRef<SVGPolylineElement>(null)
  const leaderBoxRef = useRef<HTMLDivElement>(null)

  const [conceptIdx, setConceptIdx] = useState(0)
  const [hoveredIdx, setHoveredIdx] = useState(-1)
  const [lockedIdx, setLockedIdx] = useState(-1)
  const [autoOrbit, setAutoOrbit] = useState(true)
  const [swapTurns, setSwapTurns] = useState(0)
  const [webglUnavailable, setWebglUnavailable] = useState(false)

  const stageRows = useMemo<StageMetricDatum[]>(() => {
    return metrics.map((m) => {
      const fromNum = m.numeric[compareFrom]
      const toNum = m.numeric[compareTo]
      const delta = m.deltaLabel(compareFrom, compareTo)
      const bounds = METRIC_BOUNDS[m.id] ?? { minScale: m.axisMin ?? 0, maxScale: Math.max(...Object.values(m.numeric)) }
      const span = Math.max(0.01, bounds.maxScale - bounds.minScale)
      const normFrom = clamp((fromNum - bounds.minScale) / span, 0.08, 1.0)
      const normTo = clamp((toNum - bounds.minScale) / span, 0.08, 1.0)
      const rawNormDelta = (toNum - fromNum) / span
      const signedImp = m.higherIsBetter ? rawNormDelta : -rawNormDelta
      const polarity: -1 | 0 | 1 =
        delta.tone === 'better' ? 1 : delta.tone === 'regressed' ? -1 : 0

      return {
        id: m.id,
        name: m.metric,
        unitHint: m.unitHint,
        fromValueText: m.values[compareFrom],
        toValueText: m.values[compareTo],
        deltaText: delta.text,
        isWin: polarity === 1,
        isEven: polarity === 0,
        polarity,
        normFrom,
        normTo,
        signedImp,
      }
    })
  }, [metrics, compareFrom, compareTo])

  const activeIdx = hoveredIdx >= 0 ? hoveredIdx : lockedIdx
  const activeDatum = activeIdx >= 0 ? stageRows[activeIdx] ?? null : null
  const stageRowsRef = useRef(stageRows)
  stageRowsRef.current = stageRows

  useEffect(() => {
    let cancelled = false

    const initStage = async () => {
      const wrap = stageWrapRef.current
      const canvas = canvasRef.current
      if (!wrap || !canvas) return

      const { mountCobaltStage } = await import('./cobaltStageEngine')
      if (cancelled) return

      const ctrl = mountCobaltStage(wrap, canvas, stageRowsRef.current, {
        onHoverMetric: (idx) => setHoveredIdx(idx),
        onToggleLockMetric: (idx) => setLockedIdx((prev) => (prev === idx ? -1 : idx)),
        onContextUnavailable: () => setWebglUnavailable(true),
        onLeaderFrame: (proj: LeaderScreenProjection) => {
          const dot = svgDotRef.current
          const line = svgLineRef.current
          const box = leaderBoxRef.current
          if (!dot || !line || !box) return

          if (!proj.visible) {
            dot.setAttribute('opacity', '0')
            line.setAttribute('opacity', '0')
            box.style.opacity = '0'
            return
          }

          dot.setAttribute('x', (proj.anchorX - 2).toFixed(1))
          dot.setAttribute('y', (proj.anchorY - 2).toFixed(1))
          dot.setAttribute('opacity', '1')
          line.setAttribute(
            'points',
            `${proj.anchorX.toFixed(1)},${proj.anchorY.toFixed(1)} ${proj.anchorX.toFixed(1)},${proj.elbowY.toFixed(1)} ${proj.endX.toFixed(1)},${proj.elbowY.toFixed(1)}`,
          )
          line.setAttribute('opacity', '1')

          box.style.opacity = '1'
          box.style.top = `${Math.round(proj.elbowY - 54)}px`
          if (proj.alignRight) {
            box.style.left = `${Math.round(proj.endX)}px`
            box.style.textAlign = 'right'
          } else {
            box.style.left = `${Math.round(proj.anchorX + 8)}px`
            box.style.textAlign = 'left'
          }
        },
      })

      if (cancelled) {
        ctrl?.dispose()
        return
      }
      controllerRef.current = ctrl
    }

    void initStage()

    return () => {
      cancelled = true
      controllerRef.current?.dispose()
      controllerRef.current = null
    }
  }, [])

  useEffect(() => {
    controllerRef.current?.setRows(stageRows, true)
  }, [stageRows])

  useEffect(() => {
    controllerRef.current?.setSelectedIdx(activeIdx)
  }, [activeIdx])

  useEffect(() => {
    controllerRef.current?.setAutoOrbit(autoOrbit)
  }, [autoOrbit])

  const handleSelectConcept = (idx: number) => {
    setConceptIdx(idx)
    setLockedIdx(-1)
    controllerRef.current?.setConcept(idx)
  }

  const handleSwap = () => {
    setSwapTurns((t) => t + 180)
    const prevFrom = compareFrom
    onChangeFrom(compareTo)
    onChangeTo(prevFrom)
  }

  const leaderStroke = activeDatum?.polarity === 1 ? '#1D4ED8' : '#64748B'

  return (
    <section
      data-testid="perf-compare-section"
      className="relative mt-12 border-y border-[rgba(15,23,42,0.14)] bg-[#F4F2EC] text-[#0F172A] shadow-none"
      style={{ borderRadius: 0 }}
    >
      {/* Minimal Architectural Header + Naked Hairline Controls */}
      <div className="flex flex-wrap items-baseline justify-between gap-4 border-b border-[rgba(15,23,42,0.12)] px-4 py-4 sm:px-7">
        <h2 className="font-editorial text-[26px] leading-[1.1] font-normal tracking-[-0.02em] text-[#0F172A] sm:text-[30px]">
          Compare any two <em className="italic text-[#1D4ED8]">releases.</em>
        </h2>

        <div className="flex flex-wrap items-baseline gap-3">
          <label className="inline-flex items-baseline gap-1.5">
            <span className="font-mono text-[10px] tracking-[0.12em] text-[#64748B] uppercase">
              From
            </span>
            <select
              data-testid="perf-compare-from"
              aria-label="Baseline release"
              value={compareFrom}
              onChange={(e) => onChangeFrom(e.target.value as ComparisonVersionId)}
              className="cursor-pointer appearance-none border-b border-[rgba(15,23,42,0.28)] bg-transparent pr-4 pb-0.5 font-mono text-[12.5px] font-normal text-[#0F172A] tabular-nums focus:border-[#0F172A] focus:outline-none"
              style={{
                borderRadius: 0,
                backgroundImage:
                  'url("data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' viewBox=\'0 0 12 12\' fill=\'none\' stroke=\'%230F172A\' stroke-width=\'1.5\'%3E%3Cpath d=\'M2 4.5L6 8.5L10 4.5\'/%3E%3C/svg%3E")',
                backgroundRepeat: 'no-repeat',
                backgroundPosition: 'right 0px center',
                backgroundSize: '9px 9px',
              }}
            >
              {CHRONO_OPTIONS.map((v) => (
                <option key={v} value={v} className="bg-[#F4F2EC] text-[#0F172A]">
                  {v}
                </option>
              ))}
            </select>
          </label>

          <button
            type="button"
            onClick={handleSwap}
            title="Swap baseline and target releases"
            aria-label="Swap releases"
            className="cursor-pointer px-1 font-mono text-[14px] text-[#64748B] transition-transform duration-300 hover:text-[#1D4ED8]"
            style={{ transform: `rotate(${swapTurns}deg)` }}
          >
            ⇄
          </button>

          <label className="inline-flex items-baseline gap-1.5">
            <span className="font-mono text-[10px] tracking-[0.12em] text-[#64748B] uppercase">
              To
            </span>
            <select
              data-testid="perf-compare-to"
              aria-label="Target release"
              value={compareTo}
              onChange={(e) => onChangeTo(e.target.value as ComparisonVersionId)}
              className="cursor-pointer appearance-none border-b border-[#1D4ED8]/55 bg-transparent pr-4 pb-0.5 font-mono text-[12.5px] font-medium text-[#1D4ED8] tabular-nums focus:border-[#1D4ED8] focus:outline-none"
              style={{
                borderRadius: 0,
                backgroundImage:
                  'url("data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' viewBox=\'0 0 12 12\' fill=\'none\' stroke=\'%231D4ED8\' stroke-width=\'1.5\'%3E%3Cpath d=\'M2 4.5L6 8.5L10 4.5\'/%3E%3C/svg%3E")',
                backgroundRepeat: 'no-repeat',
                backgroundPosition: 'right 0px center',
                backgroundSize: '9px 9px',
              }}
            >
              {RELEASE_OPTIONS.map((v) => (
                <option key={v} value={v} className="bg-[#F4F2EC] text-[#0F172A]">
                  {v === 'v0.5.0' ? 'v0.5.0 (Current)' : v}
                </option>
              ))}
            </select>
          </label>
        </div>
      </div>

      {/* Sculptural WebGL Bay + Transparent Bare Editorial Ledger */}
      <div className="relative md:h-[520px]">
        {/* Full-Area WebGL Stage */}
        <div
          ref={stageWrapRef}
          className="relative h-[320px] w-full overflow-hidden bg-[#F4F2EC] md:absolute md:inset-0 md:h-full"
        >
          <canvas
            ref={canvasRef}
            className="block h-full w-full cursor-grab touch-none active:cursor-grabbing"
          />

          {webglUnavailable && (
            <div className="absolute inset-0 flex items-center justify-center bg-[#F4F2EC] p-6 text-center">
              <p className="text-[13px] text-[#475569]">
                3D studio view is unavailable in this browser; all exact benchmark metrics remain interactive in the ledger.
              </p>
            </div>
          )}

          {/* 1px Orthogonal L-Shaped SVG Leader (Desktop stage) */}
          <svg
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 hidden h-full w-full overflow-visible md:block"
          >
            <rect ref={svgDotRef} width="4" height="4" x="-20" y="-20" fill={leaderStroke} opacity="0" />
            <polyline
              ref={svgLineRef}
              fill="none"
              stroke={leaderStroke}
              strokeWidth="1"
              points=""
              opacity="0"
            />
          </svg>

          <div
            ref={leaderBoxRef}
            aria-live="polite"
            className="filo-draft-halo pointer-events-none absolute z-10 hidden max-w-[224px] opacity-0 transition-opacity duration-150 md:block"
          >
            {activeDatum && (
              <>
                <div className="font-mono text-[9.5px] font-medium tracking-[0.12em] text-[#475569] uppercase">
                  {activeDatum.name}
                </div>
                <div className="mt-0.5 font-mono leading-[1.15] tabular-nums">
                  <span className="text-[16px] font-medium text-[#0F172A]">
                    {activeDatum.toValueText}
                  </span>
                  <span className="ml-1.5 text-[10.5px] text-[#64748B]">
                    ← {activeDatum.fromValueText}
                  </span>
                </div>
                <div
                  className={`mt-0.5 font-mono text-[11px] font-medium tabular-nums ${
                    activeDatum.polarity === 1 ? 'text-[#1D4ED8]' : 'text-[#64748B]'
                  }`}
                >
                  {activeDatum.deltaText}
                </div>
              </>
            )}
          </div>
        </div>

        {/* Minimal Left Editorial Ledger */}
        <aside
          aria-label="macOS Benchmarks"
          className="filo-draft-halo relative z-10 border-t border-[rgba(15,23,42,0.12)] px-4 py-4 md:absolute md:top-1/2 md:left-7 md:w-[262px] md:-translate-y-1/2 md:border-t-0 md:px-0 md:py-0"
        >
          <p className="mb-3 flex items-center gap-2 text-[11px] text-[#475569]">
            <span className="inline-block h-[2px] w-2 bg-[#1D4ED8]" />
            <span>Cobalt = gain</span>
            <span className="text-[#94A3B8]">·</span>
            <span className="inline-block h-[2px] w-2 bg-[#64748B]" />
            <span>Slate = tradeoff</span>
          </p>

          <div className="grid grid-cols-1 gap-x-5 border-t border-[rgba(15,23,42,0.12)] sm:grid-cols-2 md:block">
            {stageRows.map((row, i) => {
              const isSelected = i === activeIdx
              const isDimmed = activeIdx >= 0 && !isSelected
              const activeRuleClass =
                isSelected && row.polarity === 1
                  ? 'after:bg-[#1D4ED8]'
                  : isSelected
                    ? 'after:bg-[#64748B]'
                    : 'after:bg-transparent'

              return (
                <button
                  key={row.id}
                  type="button"
                  data-testid={`perf-compare-card-${row.id}`}
                  onMouseEnter={() => setHoveredIdx(i)}
                  onMouseLeave={() => setHoveredIdx(-1)}
                  onClick={() => setLockedIdx((prev) => (prev === i ? -1 : i))}
                  className={`relative block w-full cursor-pointer border-b border-[rgba(15,23,42,0.12)] py-2.5 text-left transition-all duration-150 after:absolute after:right-0 after:-bottom-[1px] after:left-0 after:h-[2px] after:content-[''] focus-visible:outline-none ${activeRuleClass} ${
                    isSelected ? 'md:translate-x-[3px]' : ''
                  } ${isDimmed ? 'opacity-40' : 'opacity-100'}`}
                  style={{ borderRadius: 0 }}
                >
                  <div className="flex items-baseline justify-between gap-2">
                    <span
                      className={`truncate text-[11.5px] ${
                        isSelected ? 'font-semibold text-[#0F172A]' : 'font-normal text-[#475569]'
                      }`}
                    >
                      {row.name}
                    </span>
                    <span
                      className={`shrink-0 font-mono text-[10.5px] font-medium tabular-nums ${
                        row.polarity === 1 ? 'text-[#1D4ED8]' : 'text-[#64748B]'
                      }`}
                    >
                      {row.deltaText}
                    </span>
                  </div>

                  <div className="mt-0.5 flex items-baseline gap-2 font-mono tabular-nums">
                    <span className="text-[14.5px] font-medium text-[#0F172A]">
                      {row.toValueText}
                    </span>
                    <span className="text-[10px] text-[#64748B]">vs {row.fromValueText}</span>
                  </div>
                </button>
              )
            })}
          </div>
        </aside>
      </div>

      {/* Bottom Hairline Sculpture Switcher & Simple Stage Controls */}
      <div className="flex flex-wrap items-center justify-between gap-x-4 border-t border-[rgba(15,23,42,0.12)] px-4 sm:px-7">
        <nav
          aria-label="3D benchmark sculptures"
          className="flex items-center gap-5 overflow-x-auto"
        >
          {STAGE_CONCEPTS.map((c, idx) => {
            const active = conceptIdx === idx
            return (
              <button
                key={c.code}
                type="button"
                onClick={() => handleSelectConcept(idx)}
                className={`relative cursor-pointer py-3.5 text-[12px] whitespace-nowrap transition-colors ${
                  active ? 'font-semibold text-[#0F172A]' : 'font-normal text-[#475569] hover:text-[#0F172A]'
                }`}
                style={{ borderRadius: 0 }}
              >
                {active && (
                  <span
                    aria-hidden="true"
                    className="absolute top-0 right-0 left-0 h-[2px] bg-[#1D4ED8]"
                  />
                )}
                <span
                  className={`mr-1.5 font-mono text-[10px] ${
                    active ? 'text-[#1D4ED8]' : 'text-[#64748B]'
                  }`}
                >
                  {c.code}
                </span>
                {c.tab}
              </button>
            )
          })}
        </nav>

        <div className="flex shrink-0 items-center gap-3 py-3 font-mono text-[11px] text-[#64748B]">
          <button
            type="button"
            onClick={() => controllerRef.current?.replaySignature()}
            className="cursor-pointer text-[#475569] transition-colors hover:text-[#0F172A]"
          >
            Replay
          </button>
          <span>·</span>
          <button
            type="button"
            onClick={() => setAutoOrbit((o) => !o)}
            className={`cursor-pointer transition-colors ${
              autoOrbit ? 'font-medium text-[#1D4ED8]' : 'text-[#475569] hover:text-[#0F172A]'
            }`}
          >
            Orbit
          </button>
          <span>·</span>
          <button
            type="button"
            onClick={() => {
              setLockedIdx(-1)
              controllerRef.current?.resetCamera()
            }}
            className="cursor-pointer text-[#475569] transition-colors hover:text-[#0F172A]"
          >
            Reset
          </button>
        </div>
      </div>
    </section>
  )
}
