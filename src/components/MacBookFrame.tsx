import { useEffect, useRef, useState, type ReactNode } from 'react'

/**
 * Physical MacBook Pro hardware shell that proportionally scales an internal
 * 1120x680 macOS Retina canvas so every pixel of UI stays razor-sharp at any viewport.
 */
export function MacBookFrame({ children }: { children: ReactNode }) {
  const viewportRef = useRef<HTMLDivElement>(null)
  const [scale, setScale] = useState(0.68)

  useEffect(() => {
    const el = viewportRef.current
    if (!el) return
    const update = () => {
      const width = el.clientWidth
      if (width > 0) {
        setScale(width / 1120)
      }
    }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(el)
    return () => observer.disconnect()
  }, [])

  return (
    <div data-testid="macbook-physical-frame" className="mx-auto w-full select-none">
      {/* Upper Unibody Aluminum Lid */}
      <div className="relative mx-auto rounded-t-[20px] rounded-b-[6px] bg-gradient-to-b from-[#2A2927] via-[#1B1A19] to-[#121211] p-[9px] pb-[11px] ring-1 ring-[#3D3B38]/70 shadow-[0_26px_64px_rgba(20,20,19,0.24)] sm:rounded-t-[24px] sm:p-[12px] sm:pb-[14px]">
        {/* Specular anodized chamfer highlight */}
        <div className="pointer-events-none absolute inset-x-4 top-[1px] h-[1px] bg-gradient-to-r from-transparent via-white/25 to-transparent" />

        {/* Screen Glass + Top Camera Notch */}
        <div
          ref={viewportRef}
          className="relative aspect-[1120/680] w-full overflow-hidden rounded-[10px] bg-[#141413] ring-1 ring-black/80 sm:rounded-[12px]"
        >
          {/* Scaled Retina Stage */}
          <div
            style={{
              width: 1120,
              height: 680,
              transform: `scale(${scale})`,
              transformOrigin: 'top left',
            }}
          >
            {children}
          </div>

          {/* Physical Camera Notch centered at top bezel edge */}
          <div
            aria-hidden="true"
            className="pointer-events-none absolute top-0 left-1/2 z-50 flex h-[14px] w-[72px] -translate-x-1/2 items-center justify-center gap-1.5 rounded-b-[6px] bg-[#121211] sm:h-[17px] sm:w-[92px]"
          >
            <span className="h-[4px] w-[4px] rounded-full bg-[#242830] ring-1 ring-white/10" />
            <span className="h-[3px] w-[3px] rounded-full bg-[#15803D]/85" />
          </div>

          {/* Subtle Retina glass reflection */}
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 bg-gradient-to-tr from-transparent via-transparent to-white/[0.03]"
          />
        </div>
      </div>

      {/* Hinge Lip + Lower Aluminum Unibody Base */}
      <div className="relative mx-auto w-full sm:w-[104%] sm:-translate-x-[2%]">
        {/* Dark clutch hinge barrel */}
        <div className="mx-auto h-[4px] w-[90%] rounded-b-sm bg-[#0D0D0C]" />
        {/* Machined silver-anodized unibody deck profile */}
        <div className="relative h-[12px] rounded-t-[3px] rounded-b-[14px] bg-gradient-to-b from-[#DDD9D0] via-[#C6C1B7] to-[#9E998F] shadow-[0_14px_28px_rgba(20,20,19,0.16)] ring-1 ring-black/15 sm:h-[15px]">
          <div className="pointer-events-none absolute inset-x-3 top-0 h-[1px] bg-white/65" />
          {/* Ergonomic thumb scoop notch */}
          <div className="mx-auto h-[4px] w-[76px] rounded-b-[6px] bg-gradient-to-b from-[#A39E94] to-[#B8B3A8] shadow-inner sm:h-[5px] sm:w-[96px]" />
        </div>
        {/* Subtle rubber feet desk contact */}
        <div className="mx-auto flex w-[84%] justify-between px-4">
          <span className="h-[2px] w-7 rounded-b-full bg-[#141413]/45" />
          <span className="h-[2px] w-7 rounded-b-full bg-[#141413]/45" />
        </div>
      </div>
    </div>
  )
}
