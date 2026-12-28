import { useEffect, useRef, useState } from 'react'
import { ArrowDownToLine, ChevronDown, Menu, X } from 'lucide-react'
import { Wordmark } from './Wordmark'

export type LandingRoute = 'home' | 'roadmap' | 'performance' | 'mcp' | 'releases' | 'help'

export const DMG_DOWNLOAD_PATH = '/downloads/Filo_0.4.4_aarch64.dmg'
export const WIN_DOWNLOAD_PATH =
  'https://github.com/Practical-APM/filo/releases/download/v0.4.4/Filo_0.4.4_x64-setup.exe'
export const WIN_MSI_DOWNLOAD_PATH =
  'https://github.com/Practical-APM/filo/releases/download/v0.4.4/Filo_0.4.4_x64_en-US.msi'
export const LINUX_DOWNLOAD_PATH =
  'https://github.com/Practical-APM/filo/releases/download/v0.4.4/Filo_0.4.4_amd64.AppImage'
export const LINUX_DEB_DOWNLOAD_PATH =
  'https://github.com/Practical-APM/filo/releases/download/v0.4.4/Filo_0.4.4_amd64.deb'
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
  { id: 'releases', label: 'Release Notes', route: 'releases' },
  { id: 'help', label: 'Help', route: 'help' },
]

export function SiteHeader({ activeRoute, onNavigate }: SiteHeaderProps) {
  const [menuOpen, setMenuOpen] = useState(false)
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false)
  const dropdownRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    const onPointerDown = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setMenuOpen(false)
      }
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setMenuOpen(false)
        setMobileMenuOpen(false)
      }
    }
    document.addEventListener('mousedown', onPointerDown)
    document.addEventListener('keydown', onKeyDown)
    return () => {
      document.removeEventListener('mousedown', onPointerDown)
      document.removeEventListener('keydown', onKeyDown)
    }
  }, [])

  const handleNavClick = (route: LandingRoute) => {
    setMobileMenuOpen(false)
    onNavigate(route)
  }

  return (
    <header
      data-testid="site-header"
      className="relative mx-auto w-full max-w-[1360px] px-4 pt-5 pb-3 sm:px-8 lg:px-10 sm:pt-6"
    >
      <div className="flex items-center justify-between gap-3 sm:gap-4">
        <button
          type="button"
          onClick={() => handleNavClick('home')}
          aria-label="Fi/o Home"
          className="inline-flex shrink-0 items-center gap-2.5 text-left transition-opacity hover:opacity-80"
        >
          <Wordmark size="lg" />
        </button>

        {/* Desktop & Tablet Navigation */}
        <nav
          aria-label="Primary navigation"
          className="hidden items-center justify-center gap-5 md:flex lg:gap-7"
        >
          {NAV_ITEMS.map((item) => {
            const isActive = activeRoute === item.id
            return (
              <button
                key={item.id}
                type="button"
                data-testid={`nav-${item.id}`}
                onClick={() => handleNavClick(item.route)}
                className={`relative whitespace-nowrap py-1.5 text-[13.5px] lg:text-[14px] transition-colors ${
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

        <div className="flex items-center gap-2">
          <div ref={dropdownRef} className="relative">
            <button
              type="button"
              data-testid="header-download-dropdown"
              aria-expanded={menuOpen}
              aria-haspopup="menu"
              onClick={() => {
                setMobileMenuOpen(false)
                setMenuOpen((prev) => !prev)
              }}
              className="inline-flex items-center gap-1.5 rounded-full bg-[#1D4ED8] px-3.5 py-2 text-[13px] font-medium text-white shadow-[0_8px_20px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF] sm:gap-2 sm:px-4 sm:text-[13.5px]"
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
                className="absolute right-0 z-50 mt-2 w-[min(300px,calc(100vw-2rem))] rounded-[16px] border border-[rgba(20,20,19,0.09)] bg-white p-1.5 text-left shadow-[0_22px_50px_rgba(20,20,19,0.12)]"
              >
              <a
                role="menuitem"
                href={DMG_DOWNLOAD_PATH}
                download="Filo_0.4.4_aarch64.dmg"
                data-testid="platform-option-macos"
                onClick={() => setMenuOpen(false)}
                className="flex items-center justify-between gap-3 rounded-[11px] px-3 py-2.5 transition hover:bg-[#F5F2EC]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-semibold text-[#141413]">macOS</div>
                  <div className="text-[11.5px] text-[#57534E]">Apple Silicon · v0.4.4</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full bg-[#EEF2FF] px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8]">
                  <ArrowDownToLine className="h-3 w-3" />
                  .dmg
                </span>
              </a>

              <div className="my-1 border-t border-[rgba(20,20,19,0.06)]" />

              <a
                role="menuitem"
                href={WIN_DOWNLOAD_PATH}
                download="Filo_0.4.4_x64-setup.exe"
                data-testid="platform-option-windows"
                onClick={() => {
                  setMenuOpen(false)
                  onNavigate('help', '#windows')
                }}
                className="flex items-center justify-between gap-3 rounded-[11px] px-3 py-2.5 transition hover:bg-[#F5F2EC]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-medium text-[#141413]">Windows</div>
                  <div className="text-[11.5px] text-[#57534E]">Windows 10/11 · v0.4.4</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full bg-[#EEF2FF] px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8]">
                  <ArrowDownToLine className="h-3 w-3" />
                  .exe
                </span>
              </a>

              <a
                role="menuitem"
                href={LINUX_DOWNLOAD_PATH}
                download="Filo_0.4.4_amd64.AppImage"
                data-testid="platform-option-linux"
                onClick={() => {
                  setMenuOpen(false)
                  onNavigate('help', '#linux')
                }}
                className="flex items-center justify-between gap-3 rounded-[11px] px-3 py-2.5 transition hover:bg-[#F5F2EC]"
              >
                <div className="min-w-0">
                  <div className="text-[13.5px] font-medium text-[#141413]">Linux</div>
                  <div className="text-[11.5px] text-[#57534E]">AppImage / .deb · Experimental</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full bg-[#EEF2FF] px-2.5 py-1 text-[11px] font-medium text-[#1D4ED8]">
                  <ArrowDownToLine className="h-3 w-3" />
                  .AppImage
                </span>
              </a>
              </div>
            )}
          </div>

          <button
            type="button"
            data-testid="mobile-menu-toggle"
            aria-label={mobileMenuOpen ? 'Close navigation menu' : 'Open navigation menu'}
            aria-expanded={mobileMenuOpen}
            onClick={() => {
              setMenuOpen(false)
              setMobileMenuOpen((prev) => !prev)
            }}
            className="inline-flex h-9 w-9 items-center justify-center rounded-full border border-[rgba(20,20,19,0.12)] bg-white text-[#141413] transition hover:bg-[#F5F2EC] md:hidden"
          >
            {mobileMenuOpen ? <X className="h-4 w-4" /> : <Menu className="h-4 w-4" />}
          </button>
        </div>
      </div>

      {/* Mobile Navigation Drawer */}
      {mobileMenuOpen && (
        <nav
          aria-label="Mobile navigation"
          data-testid="mobile-nav-drawer"
          className="mt-3 grid grid-cols-2 gap-1.5 rounded-[18px] border border-[rgba(20,20,19,0.09)] bg-white p-2 shadow-[0_18px_40px_rgba(20,20,19,0.1)] md:hidden"
        >
          {NAV_ITEMS.map((item) => {
            const isActive = activeRoute === item.id
            return (
              <button
                key={item.id}
                type="button"
                data-testid={`mobile-nav-${item.id}`}
                onClick={() => handleNavClick(item.route)}
                className={`flex min-h-[42px] items-center justify-between rounded-[12px] px-3.5 py-2 text-left text-[13.5px] transition ${
                  isActive
                    ? 'bg-[#141413] font-semibold text-[#FAF8F5]'
                    : 'font-medium text-[#57534E] hover:bg-[#F5F2EC] hover:text-[#141413]'
                }`}
              >
                <span>{item.label}</span>
                {isActive && <span className="h-1.5 w-1.5 rounded-full bg-[#60A5FA]" />}
              </button>
            )
          })}
        </nav>
      )}
    </header>
  )
}
