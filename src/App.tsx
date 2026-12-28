import { useCallback, useEffect, useState } from 'react'
import { ArrowDownToLine } from 'lucide-react'
import { FeedbackModal } from './components/FeedbackModal'
import {
  DMG_DOWNLOAD_PATH,
  LINUX_DOWNLOAD_PATH,
  SiteHeader,
  WIN_DOWNLOAD_PATH,
  type LandingRoute,
} from './components/SiteHeader'
import { VideoShowcase } from './components/VideoShowcase'
import { Wordmark } from './components/Wordmark'
import AdminDashboardPage from './pages/AdminDashboardPage'
import HelpPage from './pages/HelpPage'
import McpPage from './pages/McpPage'
import PerformancePage from './pages/PerformancePage'
import ReleaseNotesPage from './pages/ReleaseNotesPage'
import RoadmapPage from './pages/RoadmapPage'

function resolveVisitorDownload(): {
  href: string
  filename: string
  caption: string
} {
  if (typeof navigator !== 'undefined') {
    const sig = `${navigator.platform ?? ''} ${navigator.userAgent ?? ''}`.toLowerCase()
    if (sig.includes('win')) {
      return {
        href: WIN_DOWNLOAD_PATH,
        filename: 'Filo_0.4.4_x64-setup.exe',
        caption: 'Windows 10/11 · Single & multi-file drop · Folder access by your choice',
      }
    }
    if (sig.includes('linux') && !sig.includes('android')) {
      return {
        href: LINUX_DOWNLOAD_PATH,
        filename: 'Filo_0.4.4_amd64.AppImage',
        caption: 'Linux x64 (.AppImage) · Single & multi-file drop · Folder access by your choice',
      }
    }
  }
  return {
    href: DMG_DOWNLOAD_PATH,
    filename: 'Filo_0.4.4_aarch64.dmg',
    caption: 'Apple Silicon · Single & multi-file drop · Folder access by your choice',
  }
}

type AppRoute = LandingRoute | 'admin'

function resolveRouteFromLocation(): AppRoute {
  if (typeof window === 'undefined') return 'home'
  const path = window.location.pathname.replace(/\/+$/, '').toLowerCase()
  const hash = window.location.hash.toLowerCase()
  if (path === '/admin' || path.startsWith('/admin/')) return 'admin'
  if (path === '/roadmap' || hash === '#roadmap') return 'roadmap'
  if (path === '/performance' || hash === '#performance') return 'performance'
  if (path === '/mcp' || hash === '#mcp') return 'mcp'
  if (path === '/releases' || path === '/release-notes' || hash === '#releases') return 'releases'
  if (path === '/help' || hash === '#windows' || hash === '#linux' || hash === '#extension')
    return 'help'
  return 'home'
}

export function App() {
  const [route, setRoute] = useState<AppRoute>(() => resolveRouteFromLocation())
  const [feedbackOpen, setFeedbackOpen] = useState(false)
  const primaryDownload = resolveVisitorDownload()

  useEffect(() => {
    const sync = () => setRoute(resolveRouteFromLocation())
    window.addEventListener('popstate', sync)
    window.addEventListener('hashchange', sync)
    return () => {
      window.removeEventListener('popstate', sync)
      window.removeEventListener('hashchange', sync)
    }
  }, [])

  const navigate = useCallback((next: LandingRoute, hash?: string) => {
    const targetPath = next === 'home' ? '/' : `/${next}`
    const targetUrl = hash ? `${targetPath}${hash}` : targetPath
    window.history.pushState({}, '', targetUrl)
    setRoute(next)

    if (hash && hash.startsWith('#')) {
      window.requestAnimationFrame(() => {
        const el = document.querySelector(hash)
        if (el) {
          el.scrollIntoView({ behavior: 'smooth', block: 'start' })
        }
      })
    } else {
      window.scrollTo({ top: 0, behavior: 'smooth' })
    }
  }, [])

  if (route === 'admin') {
    return <AdminDashboardPage />
  }

  return (
    <div className="flex min-h-screen flex-col bg-[#FAF8F5] text-[#141413]">
      <SiteHeader activeRoute={route} onNavigate={navigate} />

      {route === 'roadmap' ? (
        <RoadmapPage onGoHomeDownload={() => navigate('home')} />
      ) : route === 'performance' ? (
        <PerformancePage />
      ) : route === 'mcp' ? (
        <McpPage onNavigate={navigate} />
      ) : route === 'releases' ? (
        <ReleaseNotesPage onNavigate={navigate} />
      ) : route === 'help' ? (
        <HelpPage onOpenFeedback={() => setFeedbackOpen(true)} />
      ) : (
        <main className="mx-auto w-full max-w-[1360px] flex-1 px-4 pt-9 pb-20 text-center sm:px-8 sm:pt-14 sm:pb-24 lg:px-10 lg:pt-16">
          <h1 className="font-editorial mx-auto max-w-[780px] text-[36px] leading-[1.06] font-normal tracking-[-0.025em] text-[#141413] sm:text-[52px] md:text-[66px]">
            Looking for a file?
            <br />
            <em className="italic text-[#1D4ED8]">Just ask Filo.</em>
          </h1>

          <p className="font-narrative mx-auto mt-4 max-w-[540px] text-[15.5px] leading-[1.6] text-[#57534E] sm:mt-5 sm:text-[17px]">
            Search your computer by typing, speaking, or just saying “Hey Fi/o”—and drop the right file straight into your work.
          </p>

          <div className="mt-7 flex flex-col items-center gap-3 sm:mt-8">
            <a
              href={primaryDownload.href}
              download={primaryDownload.filename}
              data-testid="landing-download-btn"
              className="inline-flex w-full max-w-[260px] items-center justify-center gap-2 rounded-full bg-[#1D4ED8] px-7 py-3 text-[15px] font-medium text-white shadow-[0_12px_28px_rgba(29,78,216,0.26)] transition hover:bg-[#1E40AF] sm:w-auto"
            >
              <ArrowDownToLine className="h-4 w-4" />
              Download
            </a>
            <span className="max-w-[460px] text-[12px] leading-[1.5] text-[#8C877E] sm:max-w-none sm:text-[12.5px]">
              {primaryDownload.caption} · Unlimited search free forever · Early Access Pro preview ($12/mo · ₹320/mo)
            </span>
          </div>

          <div className="mt-9 sm:mt-10">
            <VideoShowcase />
          </div>
        </main>
      )}

      <footer className="mx-auto w-full max-w-[1360px] px-4 py-8 sm:px-8 sm:py-10 lg:px-10">
        <div className="flex flex-col items-start justify-between gap-5 border-t border-[rgba(20,20,19,0.08)] pt-7 text-[13px] text-[#57534E] sm:flex-row sm:flex-wrap sm:items-center sm:gap-4">
          <div className="flex items-center gap-3">
            <Wordmark size="sm" />
            <span>100% local &amp; read-only file reflex.</span>
          </div>

          <div className="flex flex-wrap items-center gap-x-5 gap-y-2.5 sm:gap-6">
            <button
              type="button"
              onClick={() => navigate('home')}
              className="transition hover:text-[#141413]"
            >
              Overview
            </button>
            <button
              type="button"
              onClick={() => navigate('roadmap')}
              className="transition hover:text-[#141413]"
            >
              Roadmap
            </button>
            <button
              type="button"
              onClick={() => navigate('performance')}
              className="transition hover:text-[#141413]"
            >
              Performance
            </button>
            <button
              type="button"
              onClick={() => navigate('mcp')}
              className="transition hover:text-[#141413]"
            >
              Local MCP
            </button>
            <button
              type="button"
              onClick={() => navigate('releases')}
              className="transition hover:text-[#141413]"
            >
              Release Notes
            </button>
            <button
              type="button"
              onClick={() => navigate('help')}
              className="transition hover:text-[#141413]"
            >
              Help
            </button>
            <button
              type="button"
              data-testid="footer-report-feedback"
              onClick={() => setFeedbackOpen(true)}
              className="transition hover:text-[#141413]"
            >
              Report Issue / Feedback
            </button>
            <a
              href={primaryDownload.href}
              download={primaryDownload.filename}
              className="font-medium text-[#1D4ED8] hover:underline"
            >
              Download
            </a>
          </div>
        </div>
      </footer>

      <FeedbackModal
        open={feedbackOpen}
        activeRoute={route}
        onClose={() => setFeedbackOpen(false)}
      />
    </div>
  )
}

export default App
