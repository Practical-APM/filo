import { useState } from 'react'
import {
  ArrowDownToLine,
  CheckCircle2,
  Chrome,
  FolderCheck,
  HelpCircle,
  Keyboard,
  Laptop,
  Mic,
  ShieldCheck,
  Terminal,
} from 'lucide-react'

type PlatformTab = 'macos' | 'windows' | 'linux' | 'extension'

const PLATFORM_META: Record<
  PlatformTab,
  {
    label: string
    hotkey: string
    pasteHotkey: string
    downloadLabel: string
    downloadHref: string
    downloadName: string
    note: string
  }
> = {
  macos: {
    label: 'macOS',
    hotkey: '⌥ Space',
    pasteHotkey: '⌘ ↵',
    downloadLabel: 'Download macOS Installer (.dmg)',
    downloadHref: '/downloads/Filo_0.2.0_aarch64.dmg',
    downloadName: 'Filo_0.2.0_aarch64.dmg',
    note: 'Apple Silicon native app · Apple Vision OCR · NSDraggingSession · AXUIElement handoff',
  },
  windows: {
    label: 'Windows',
    hotkey: 'Alt + Space',
    pasteHotkey: 'Ctrl + ↵',
    downloadLabel: 'Download Windows Setup Kit (.zip)',
    downloadHref: '/downloads/Filo_Windows_Setup_Kit_v0.3.0.zip',
    downloadName: 'Filo_Windows_Setup_Kit_v0.3.0.zip',
    note: 'Windows 10/11 · WinRT OCR · CF_HDROP multi-file paste · #32770 upload dialog inject · MV3 + SDKs included',
  },
  linux: {
    label: 'Linux',
    hotkey: 'Alt + Space',
    pasteHotkey: 'Ctrl + ↵',
    downloadLabel: 'Download Linux Setup Kit (.zip)',
    downloadHref: '/downloads/Filo_Linux_Setup_Kit_v0.3.0.zip',
    downloadName: 'Filo_Linux_Setup_Kit_v0.3.0.zip',
    note: 'Ubuntu / Debian / Fedora / Arch · Tesseract OCR · wl-copy / xclip URI paste · xdotool/wtype dialog handoff',
  },
  extension: {
    label: 'Chrome & Edge Extension',
    hotkey: '⌥ Space / Alt+Space',
    pasteHotkey: '1-Click Attach',
    downloadLabel: 'Download Browser Extension (.zip)',
    downloadHref: '/downloads/Filo_Chrome_Edge_Extension_v0.3.0.zip',
    downloadName: 'Filo_Chrome_Edge_Extension_v0.3.0.zip',
    note: 'Works on macOS, Windows & Linux · Injects staged Fi/o files straight into <input type="file"> & dropzones',
  },
}

export default function HelpPage() {
  const initialTab = (() => {
    if (typeof window === 'undefined') return 'macos'
    const h = window.location.hash.replace('#', '').toLowerCase()
    if (h === 'windows' || h === 'linux' || h === 'extension') return h as PlatformTab
    return 'macos'
  })()
  const [platform, setPlatform] = useState<PlatformTab>(initialTab)
  const active = PLATFORM_META[platform]

  return (
    <main data-testid="help-page" className="mx-auto w-full max-w-[1160px] flex-1 px-6 pt-12 pb-28 sm:px-10">
      <header className="mx-auto max-w-[800px] text-center">
        <div className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.09)] bg-white px-3.5 py-1 text-[12px] font-medium text-[#57534E]">
          <HelpCircle className="h-3.5 w-3.5 text-[#1D4ED8]" />
          <span>Platform Setup &amp; Everyday Onboarding Guide</span>
        </div>

        <h1 className="font-editorial mt-5 text-[42px] leading-[1.06] font-normal tracking-[-0.024em] text-[#141413] sm:text-[56px]">
          Up and running in{' '}
          <em className="italic text-[#1D4ED8]">under two minutes.</em>
        </h1>

        <p className="font-narrative mx-auto mt-5 max-w-[640px] text-[16.5px] leading-[1.6] text-[#57534E]">
          Everything you need to install Fi/o cleanly, pick the folders you want indexed, select
          multiple files at once, and inject them straight into emails, chats, or web uploads on
          every operating system.
        </p>

        {/* Interactive Platform Switcher */}
        <div
          role="tablist"
          aria-label="Choose operating system guide"
          className="mt-8 inline-flex flex-wrap items-center justify-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.1)] bg-white p-1.5 shadow-xs"
        >
          {(Object.keys(PLATFORM_META) as PlatformTab[]).map((key) => {
            const isSel = platform === key
            return (
              <button
                key={key}
                type="button"
                role="tab"
                aria-selected={isSel}
                data-testid={`help-tab-${key}`}
                onClick={() => setPlatform(key)}
                className={`rounded-full px-4 py-1.5 text-[13px] font-medium transition ${
                  isSel
                    ? 'bg-[#141413] text-[#FAF8F5]'
                    : 'text-[#57534E] hover:bg-[#FAF8F5] hover:text-[#141413]'
                }`}
              >
                {PLATFORM_META[key].label}
              </button>
            )
          })}
        </div>
      </header>

      {/* Active Platform Install Panel */}
      <section
        data-testid="help-platform-card"
        className="mt-10 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-white p-7 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:p-9"
      >
        <div className="flex flex-wrap items-center justify-between gap-6 border-b border-[rgba(20,20,19,0.08)] pb-6">
          <div>
            <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
              <Laptop className="h-4 w-4" />
              <span>{active.label} Installation</span>
            </div>
            <h2 className="font-editorial mt-1.5 text-[30px] leading-[1.12] font-normal text-[#141413]">
              Install &amp; configure Fi/o on {active.label}
            </h2>
            <p className="mt-1 text-[14px] text-[#57534E]">{active.note}</p>
          </div>
          <a
            href={active.downloadHref}
            download={active.downloadName}
            data-testid={`help-download-${platform}`}
            className="inline-flex items-center gap-2 rounded-full bg-[#1D4ED8] px-5 py-2.5 text-[13.5px] font-medium text-white shadow-[0_10px_22px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF]"
          >
            <ArrowDownToLine className="h-4 w-4" />
            {active.downloadLabel}
          </a>
        </div>

        {platform === 'macos' && (
          <div className="mt-7 grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-6">
              <h3 className="text-[16px] font-semibold text-[#141413]">1 · Drag into Applications &amp; Open</h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Open <code className="font-mono text-[12.5px]">Filo_0.2.0_aarch64.dmg</code>, drag
                <strong> Fi/o</strong> into <strong>Applications</strong>, and launch it. The Setup
                Wizard opens cleanly in the foreground without spamming OS permission prompts.
              </p>

              <h3 className="pt-2 text-[16px] font-semibold text-[#141413]">
                2 · Pick Manual Folders (Default) or Full System Access
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Choose <strong>+ Desktop</strong>, <strong>+ Documents</strong>,{' '}
                <strong>+ Downloads</strong>, or any custom folder—or flip{' '}
                <strong>Full System Access</strong> on if you want whole-Mac indexing. Fi/o always
                skips <code className="font-mono text-[12.5px]">~/Music</code>,{' '}
                <code className="font-mono text-[12.5px]">~/Pictures</code>, and caches so macOS never
                asks for Apple Music permissions.
              </p>

              <h3 className="pt-2 text-[16px] font-semibold text-[#141413]">
                3 · Optional Direct Handoff (⌘↵ &amp; File Pickers)
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Inside <strong>Command Center → Hotkeys</strong>, toggle{' '}
                <strong>Direct App &amp; Upload Dialog Handoff</strong> on if you want{' '}
                <code className="font-mono text-[12.5px]">⌘↵</code> to auto-paste files straight into
                Gmail/Slack or inject paths directly into Open/Upload dialogs.
              </p>
            </div>

            <div className="lg:col-span-6">
              <div className="overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-3">
                <img
                  src="/images/guide-onboarding-folders.png"
                  alt="Fi/o Onboarding Setup Wizard showing Manual Folders and Full System Access options"
                  className="w-full rounded-[10px] border border-[rgba(20,20,19,0.08)]"
                />
                <p className="mt-2.5 text-center text-[12px] text-[#78716C]">
                  Consent-first onboarding: prompts trigger only when you flip a toggle on.
                </p>
              </div>
            </div>
          </div>
        )}

        {platform === 'windows' && (
          <div className="mt-7 grid gap-8 md:grid-cols-2">
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                1 · Run the Windows Setup &amp; Build Kit
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Unzip <code className="font-mono text-[12.5px]">Filo_Windows_Setup_Kit_v0.3.0.zip</code>.
                It contains <code className="font-mono text-[12.5px]">BUILD_WINDOWS.ps1</code>,
                Tauri bundle rules, the Chrome/Edge Extension, and Python/TypeScript MCP SDKs. Run
                from PowerShell to build the native <code className="font-mono text-[12.5px]">.exe</code> /{' '}
                <code className="font-mono text-[12.5px]">.msi</code> installer with PDFium bundled:
              </p>
              <pre className="overflow-x-auto rounded-[12px] bg-[#141413] p-4 font-mono text-[12px] leading-[1.6] text-[#FAF8F5]">
{`git clone https://github.com/Practical-APM/filo.git
cd filo
powershell -ExecutionPolicy Bypass -File .\\BUILD_WINDOWS.ps1`}
              </pre>
            </div>
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                2 · Windows Native Capabilities
              </h3>
              <ul className="space-y-2.5 text-[14px] text-[#57534E]">
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>WinRT Neural OCR:</strong> Reads screenshots, invoices, and scanned PDFs offline with zero cloud calls.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>CF_HDROP Multi-File Paste:</strong> Pressing <code className="font-mono text-[12px]">Enter</code> copies real file handles ready for <code className="font-mono text-[12px]">Ctrl+V</code> in Outlook, Slack, Teams, or Explorer.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Win32 File Picker Injection:</strong> <code className="font-mono text-[12px]">Ctrl+Enter</code> injects single or multi-file selections directly into Windows <code className="font-mono text-[12px]">#32770</code> Open dialogs.
                  </span>
                </li>
              </ul>
            </div>
          </div>
        )}

        {platform === 'linux' && (
          <div className="mt-7 grid gap-8 md:grid-cols-2">
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                1 · Install System Tools &amp; Build (.deb / .AppImage)
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Extract <code className="font-mono text-[12.5px]">Filo_Linux_Setup_Kit_v0.3.0.zip</code> and
                run <code className="font-mono text-[12.5px]">install_filo_linux.sh</code> to install
                WebKitGTK, Tesseract OCR, clipboard/handoff helpers (<code className="font-mono text-[12.5px]">wl-clipboard</code>,{' '}
                <code className="font-mono text-[12.5px]">xclip</code>, <code className="font-mono text-[12.5px]">xdotool</code>),
                and compile native packages:
              </p>
              <pre className="overflow-x-auto rounded-[12px] bg-[#141413] p-4 font-mono text-[12px] leading-[1.6] text-[#FAF8F5]">
{`git clone https://github.com/Practical-APM/filo.git
cd filo
bash ./install_filo_linux.sh`}
              </pre>
            </div>
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                2 · X11 &amp; Wayland Handoff Notes
              </h3>
              <ul className="space-y-2.5 text-[14px] text-[#57534E]">
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>URI Pasteboard:</strong> Installs <code className="font-mono text-[12px]">wl-copy</code> (Wayland) or <code className="font-mono text-[12px]">xclip</code> (X11) so multi-file <code className="font-mono text-[12px]">text/uri-list</code> pastes into Firefox, Chrome, and Thunderbird.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>GTK/Qt Open Dialog Inject:</strong> With <code className="font-mono text-[12px]">xdotool</code> installed, Track B opens the path bar (<code className="font-mono text-[12px]">Ctrl+L</code>) and confirms your file selection.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Offline Receipt OCR:</strong> Install <code className="font-mono text-[12px]">tesseract-ocr</code> for instant screenshot &amp; scanned PDF indexing.
                  </span>
                </li>
              </ul>
            </div>
          </div>
        )}

        {platform === 'extension' && (
          <div className="mt-7 grid gap-8 md:grid-cols-2">
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                1 · Load Chrome / Edge MV3 Extension (20 seconds)
              </h3>
              <ol className="list-decimal space-y-2 pl-5 text-[14px] leading-[1.6] text-[#57534E]">
                <li>
                  Download &amp; unzip <code className="font-mono text-[12.5px]">Filo_Chrome_Edge_Extension_v0.3.0.zip</code>.
                </li>
                <li>
                  Open <code className="font-mono text-[12.5px]">chrome://extensions</code> (or{' '}
                  <code className="font-mono text-[12.5px]">edge://extensions</code>) and enable{' '}
                  <strong>Developer mode</strong>.
                </li>
                <li>
                  Click <strong>Load unpacked</strong> and select the extracted folder.
                </li>
                <li>
                  In Fi/o <strong>Command Center → MCP</strong>, flip <strong>Localhost HTTP Listener</strong> ON and click{' '}
                  <strong>Copy Token</strong>, then paste it into the extension popup once.
                </li>
              </ol>
            </div>
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                2 · How Track C Helps on Strict Web Portals
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                When a website uses a strict <code className="font-mono text-[12px]">&lt;input type=&quot;file&quot;&gt;</code> dialog or blocks clipboard pasting:
              </p>
              <ul className="space-y-2 text-[14px] text-[#57534E]">
                <li className="flex items-start gap-2">
                  <Chrome className="mt-0.5 h-4 w-4 shrink-0 text-[#1D4ED8]" />
                  <span>Stage 1 or multiple files in Fi/o and trigger <strong>⌘↵ / Insert</strong>.</span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>Click the Fi/o extension icon → <strong>Attach Staged Files to Tab</strong> to populate the form directly via local <code className="font-mono text-[12px]">DataTransfer</code>.</span>
                </li>
              </ul>
            </div>
          </div>
        )}
      </section>

      {/* Everyday Mastery + Multi-File Overlay Visual */}
      <section className="mt-12 grid items-center gap-10 rounded-[22px] border border-[rgba(20,20,19,0.08)] bg-[#F4F0E8] p-7 sm:p-10 lg:grid-cols-12">
        <div className="space-y-4 lg:col-span-5">
          <div className="inline-flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
            <Keyboard className="h-4 w-4" />
            <span>Shortcut Cheat Sheet</span>
          </div>
          <h2 className="font-editorial text-[32px] leading-[1.1] font-normal text-[#141413]">
            Select across folders, then drag or insert together.
          </h2>
          <dl className="divide-y divide-[rgba(20,20,19,0.08)] border-t border-[rgba(20,20,19,0.08)] text-[13.5px]">
            <div className="flex items-center justify-between py-2.5">
              <dt className="text-[#57534E]">Wake Search Overlay</dt>
              <dd className="font-mono font-semibold text-[#141413]">{active.hotkey}</dd>
            </div>
            <div className="flex items-center justify-between py-2.5">
              <dt className="text-[#57534E]">Voice Search (in overlay)</dt>
              <dd className="font-mono font-semibold text-[#141413]">Hold / Tap Tab</dd>
            </div>
            <div className="flex items-center justify-between py-2.5">
              <dt className="text-[#57534E]">Pick multiple files</dt>
              <dd className="font-mono font-semibold text-[#141413]">Click icons or ⌘+Click</dd>
            </div>
            <div className="flex items-center justify-between py-2.5">
              <dt className="text-[#57534E]">Copy safely &amp; restore app</dt>
              <dd className="font-mono font-semibold text-[#141413]">↵ Enter</dd>
            </div>
            <div className="flex items-center justify-between py-2.5">
              <dt className="text-[#57534E]">Auto-Paste / Inject Dialog</dt>
              <dd className="font-mono font-semibold text-[#1D4ED8]">{active.pasteHotkey}</dd>
            </div>
          </dl>
        </div>

        <div className="lg:col-span-7">
          <div className="rounded-[18px] border border-[rgba(20,20,19,0.1)] bg-white p-3.5 shadow-[0_18px_46px_rgba(20,20,19,0.08)]">
            <img
              src="/images/guide-overlay-handoff.png"
              alt="Fi/o overlay showing 2 files selected across folders and Chrome upload dialog detection"
              className="w-full rounded-[12px]"
            />
          </div>
          <p className="mt-2.5 text-center text-[12px] text-[#57534E]">
            Live render: selecting files across different folders stages them read-only inside{' '}
            <code className="font-mono">/tmp/filo-cache/</code> for 1-shot upload pickers.
          </p>
        </div>
      </section>

      {/* Quick Troubleshooting Cards */}
      <section className="mt-12 grid gap-4 md:grid-cols-3">
        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-5">
          <FolderCheck className="h-5 w-5 text-[#15803D]" />
          <h3 className="mt-3 text-[15px] font-semibold text-[#141413]">
            Why “No results found” appears cleanly
          </h3>
          <p className="mt-1.5 text-[13px] leading-[1.55] text-[#57534E]">
            If no indexed file matches your query, Fi/o shows an explicit empty state rather than guessing unrelated files. Check <strong>Command Center → Folders</strong> to verify your folder is listed.
          </p>
        </div>

        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-5">
          <Mic className="h-5 w-5 text-[#1D4ED8]" />
          <h3 className="mt-3 text-[15px] font-semibold text-[#141413]">
            Noisy room or Bluetooth headset audio
          </h3>
          <p className="mt-1.5 text-[13px] leading-[1.55] text-[#57534E]">
            Fi/o automatically prefers your wide-band built-in mic over muffled 16 kHz Bluetooth HFP and engages neural cleanup when background chatter rises.
          </p>
        </div>

        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-5">
          <ShieldCheck className="h-5 w-5 text-[#141413]" />
          <h3 className="mt-3 text-[15px] font-semibold text-[#141413]">
            Strict Read-Only Promise
          </h3>
          <p className="mt-1.5 text-[13px] leading-[1.55] text-[#57534E]">
            Every parser opens user files read-only (<code className="font-mono text-[11.5px]">File::open</code>). Zero files are edited, moved, or uploaded.
          </p>
        </div>
      </section>

      <div className="mt-10 flex items-center justify-center gap-2 text-[13px] text-[#57534E]">
        <Terminal className="h-4 w-4 text-[#1D4ED8]" />
        <span>Want to connect AI coworkers over MCP? Visit the Local MCP guide from the header above.</span>
      </div>
    </main>
  )
}
