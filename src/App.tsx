import { ArrowDownToLine } from 'lucide-react'
import { VideoShowcase } from './components/VideoShowcase'
import { Wordmark } from './components/Wordmark'

export const DMG_DOWNLOAD_PATH = '/downloads/Filo_0.2.0_aarch64.dmg'

export function App() {
  return (
    <div className="flex min-h-screen flex-col bg-[#FAF8F5] text-[#141413]">
      {/* Minimal Top Bar */}
      <div className="mx-auto w-full max-w-[1400px] px-4 pt-5 sm:px-8">
        <header className="flex items-center justify-between rounded-[20px] border border-[rgba(20,20,19,0.08)] bg-white/88 px-5 py-2.5 backdrop-blur-xl shadow-[0_8px_28px_rgba(20,20,19,0.04)]">
          <Wordmark size="lg" />

          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.2.0_aarch64.dmg"
            data-testid="header-download-btn"
            className="inline-flex items-center gap-1.5 rounded-full bg-[#1D4ED8] px-4 py-2 text-[13px] font-medium text-white shadow-[0_6px_18px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF]"
          >
            <ArrowDownToLine className="h-3.5 w-3.5" />
            Download for macOS
          </a>
        </header>
      </div>

      {/* Hero Line + Scroll-Bound MacBook Pro Showcase */}
      <main className="mx-auto w-full max-w-[1400px] flex-1 px-6 pt-12 pb-24 text-center sm:px-8 sm:pt-16">
        <h1 className="font-editorial mx-auto max-w-[740px] text-[48px] leading-[1.03] font-normal tracking-[-0.025em] text-[#141413] sm:text-[68px]">
          Press a key. Say the file.
          <br />
          <em className="italic">
            Drop it <span className="text-[#1D4ED8]">anywhere.</span>
          </em>
        </h1>

        <p className="font-narrative mx-auto mt-5 max-w-[490px] text-[16.5px] leading-[1.6] text-[#57534E]">
          Find any document, spreadsheet invoice, or receipt text offline and drop it straight into what you&apos;re working on.
        </p>

        <div className="mt-8 flex flex-col items-center gap-2.5">
          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.2.0_aarch64.dmg"
            data-testid="landing-download-btn"
            className="inline-flex items-center gap-2 rounded-full bg-[#1D4ED8] px-6 py-3 text-[15px] font-medium text-white shadow-[0_12px_28px_rgba(29,78,216,0.26)] transition hover:bg-[#1E40AF]"
          >
            <ArrowDownToLine className="h-4 w-4" />
            Download for macOS
          </a>
          <span className="text-[12.5px] text-[#8C877E]">
            Apple Silicon (v0.2.0) · Strictly read-only · Zero cloud uploads
          </span>
          <span className="text-[11.5px] text-[#9C978E]">
            Preview build: on first launch, Right-click Filo in Applications → Open
          </span>
        </div>

        <div className="mt-8">
          <VideoShowcase />
        </div>

        <section
          id="mcp"
          data-testid="landing-mcp-section"
          className="mx-auto mt-20 max-w-3xl rounded-2xl border border-[#E6E1D8] bg-[#FAF8F4] p-7 text-left shadow-sm"
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="text-[11px] font-semibold uppercase tracking-[0.14em] text-[#1D4ED8]">
                Plug-and-Play Local MCP
              </p>
              <h2 className="mt-1 text-xl font-semibold tracking-tight text-[#141413]">
                Connect Fi/o to your AI tools in 1 click
              </h2>
            </div>
            <span className="rounded-full bg-[#EEF2FF] px-3 py-1 text-xs font-medium text-[#1D4ED8]">
              stdio · zero cloud bytes
            </span>
          </div>
          <p className="mt-2.5 text-sm leading-relaxed text-[#5C5852]">
            Open Fi/o Command Center → <strong className="font-medium text-[#141413]">MCP</strong> and click{' '}
            <strong className="font-medium text-[#141413]">Add to Claude Desktop</strong>,{' '}
            <strong className="font-medium text-[#141413]">Claude Code</strong>,{' '}
            <strong className="font-medium text-[#141413]">Cursor</strong>,{' '}
            <strong className="font-medium text-[#141413]">Windsurf</strong>, or{' '}
            <strong className="font-medium text-[#141413]">Antigravity</strong>, then run{' '}
            <strong className="font-medium text-[#141413]">Test Connection</strong>.
          </p>
          <div className="mt-4 grid gap-3 sm:grid-cols-2">
            <div className="rounded-xl border border-[#EAE5DC] bg-white p-3.5">
              <div className="text-xs font-medium text-[#141413]">Claude Code CLI (1 command)</div>
              <pre className="mt-1.5 overflow-x-auto text-[11.5px] leading-relaxed text-[#4A4640]">
                claude mcp add filo -- /Applications/Filo.app/Contents/MacOS/filo --mcp
              </pre>
            </div>
            <div className="rounded-xl border border-[#EAE5DC] bg-white p-3.5">
              <div className="text-xs font-medium text-[#141413]">Manual stdio config</div>
              <pre className="mt-1.5 overflow-x-auto text-[11.5px] leading-relaxed text-[#4A4640]">
                {`{"mcpServers":{"filo":{"command":"/Applications/Filo.app/Contents/MacOS/filo","args":["--mcp"]}}}`}
              </pre>
            </div>
          </div>
        </section>
      </main>
    </div>
  )
}

export default App
