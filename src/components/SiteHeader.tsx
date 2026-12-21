import { useEffect, useRef, useState } from 'react'
import { ArrowDownToLine, ChevronDown } from 'lucide-react'
import { Wordmark } from './Wordmark'

export type LandingRoute = 'home' | 'roadmap' | 'performance' | 'mcp' | 'help'

export const DMG_DOWNLOAD_PATH = '/downloads/Filo_0.2.0_aarch64.dmg'
export const WIN_KIT_DOWNLOAD_PATH = '/downloads/Filo_Windows_Setup_Kit_v0.3.0.zip'
export const LINUX_KIT_DOWNLOAD_PATH = '/downloads/Filo_Linux_Setup_Kit_v0.3.0.zip'

interface SiteHeaderProps {
  activeRoute: LandingRoute
  onNavigate: (route: LandingRoute, hash?: string) => void
}

const NAV_ITEMS: Array<{ id: LandingRoute; label: string; route: LandingRoute }> = [
  { id: 'home', label: 'Overview', route: 'home' },
  { id: 'roadmap', label: 'Roadmap', route: 'roadmap' },
  { id: 'performance', label: 'Performance', route: 'performance' },
  { id: 'mcp', label: 'Local MCP', route: 'mcp' },
  { id: 'help', label: 'Help', route: 'help' },
]

export function SiteHeader({ activeRoute, onNavigate }: SiteHeaderProps) {
  const [menuOpen, setMenuOpen] = useState(false)
  const dropdownRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const onPointerDown = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setMenuOpen(false)
      }
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMenuOpen(false)
    }
    document.addEventListener('mousedown', onPointerDown)
    document.addEventListener('keydown', onKeyDown)
    return () => {
      document.removeEventListener('mousedown', onPointerDown)
      document.removeEventListener('keydown', onKeyDown)
    }
  }, [])

  return (
    <header
      data-testid="site-header"
      className="mx-auto w-full max-w-[1360px] px-6 pt-6 pb-3 sm:px-10"
    >
      <div className="flex flex-wrap items-center justify-between gap-4">
        <button
          type="button"
          onClick={() => onNavigate('home')}
          aria-label="Fi/o Home"
          className="inline-flex items-center gap-2.5 text-left transition-opacity hover:opacity-80"
        >
          <Wordmark size="lg" />
        </button>

        <nav
          aria-label="Primary navigation"
          className="order-3 flex w-full items-center justify-center gap-6 border-t border-[rgba(20,20,19,0.06)] pt-3 sm:order-2 sm:w-auto sm:gap-8 sm:border-t-0 sm:pt-0"
        >
          {NAV_ITEMS.map((item) => {
            const isActive = activeRoute === item.id
            return (
              <button
                key={item.id}
                type="button"
                data-testid={`nav-${item.id}`}
                onClick={() => onNavigate(item.route)}
                className={`relative py-1.5 text-[14px] transition-colors ${
                  isActive
                    ? 'font-semibold text-[#141413]'
                    : 'font-medium text-[#57534E] hover:text-[#141413]'
                }`}
              >
                {item.label}
                {isActive && (
                  <span
                    aria-hidden="true"
                    className="absolute right-0 bottom-0 left-0 h-[1.5px] rounded-full bg-[#1D4ED8]"
                  />
                )}
              </button>
            )
          })}
        </nav>

        <div ref={dropdownRef} className="relative order-2 sm:order-3">
          <button
            type="button"
            data-testid="header-download-dropdown"
            aria-expanded={menuOpen}
            aria-haspopup="menu"
            onClick={() => setMenuOpen((prev) => !prev)}
            className="inline-flex items-center gap-2 rounded-full bg-[#1D4ED8] px-4 py-2 text-[13.5px] font-medium text-white shadow-[0_8px_20px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF]"
          >
            <span>Download</span>
            <ChevronDown
              className={`h-3.5 w-3.5 transition-transform duration-150 ${
                menuOpen ? 'rotate-180' : ''
              }`}
            />
          </button>

          {menuOpen && (
            <div
              role="menu"
              data-testid="platform-download-menu"
              className="absolute right-0 z-50 mt-2 w-[300px] rounded-[16px] border border-[rgba(20,20,19,0.09)] bg-white p-1.5 text-left shadow-[0_22px_50px_rgba(20,20,19,0.12)]"
            >
              <a
                role="menuitem"
                href={DMG_DOWNLOAD_PATH}
                download="Filo_0.2.0_aarch64.dmg"
                data-testid="platform-option-macos"
                onClick={() => setMenuOpen(false)}
                className="flex items-center justify-between gap-3 rounded-[11px] px-3 py-2.5 transition hover:bg-[#F5F2EC]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-semibold text-[#141413]">macOS</div>
                  <div className="text-[11.5px] text-[#57534E]">Apple Silicon · v0.2.0</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full bg-[#EEF2FF] px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8]">
                  <ArrowDownToLine className="h-3 w-3" />
                  .dmg
                </span>
              </a>

              <div className="my-1 border-t border-[rgba(20,20,19,0.06)]" />

              <a
                role="menuitem"
                href={WIN_KIT_DOWNLOAD_PATH}
                download="Filo_Windows_Setup_Kit_v0.3.0.zip"
                data-testid="platform-option-windows"
                onClick={() => {
                  setMenuOpen(false)
                  onNavigate('help', '#windows')
                }}
                className="flex items-center justify-between gap-3 rounded-[11px] px-3 py-2.5 transition hover:bg-[#F5F2EC]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-medium text-[#141413]">Windows</div>
                  <div className="text-[11.5px] text-[#57534E]">WinRT OCR · Setup &amp; SDK Kit</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full bg-[#EEF2FF] px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8]">
                  <ArrowDownToLine className="h-3 w-3" />
                  .zip
                </span>
              </a>

              <a
                role="menuitem"
                href={LINUX_KIT_DOWNLOAD_PATH}
                download="Filo_Linux_Setup_Kit_v0.3.0.zip"
                data-testid="platform-option-linux"
                onClick={() => {
                  setMenuOpen(false)
                  onNavigate('help', '#linux')
                }}
                className="flex items-center justify-between gap-3 rounded-[11px] px-3 py-2.5 transition hover:bg-[#F5F2EC]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-medium text-[#141413]">Linux</div>
                  <div className="text-[11.5px] text-[#57534E]">Tesseract OCR · Setup &amp; SDK Kit</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full bg-[#EEF2FF] px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8]">
                  <ArrowDownToLine className="h-3 w-3" />
                  .zip
                </span>
              </a>
            </div>
          )}
        </div>
      </div>
    </header>
  )
}
