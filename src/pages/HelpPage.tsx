import { useEffect, useState } from 'react'
import {
  ArrowDownToLine,
  CheckCircle2,
  Chrome,
  HelpCircle,
  Keyboard,
  Laptop,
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
    downloadLabel: 'Download for macOS (.dmg)',
    downloadHref: '/downloads/Filo_0.5.0_aarch64.dmg',
    downloadName: 'Filo_0.5.0_aarch64.dmg',
    note: 'Built for Apple Silicon Macs · Reads documents & screenshots privately · Fast drag & paste anywhere',
  },
  windows: {
    label: 'Windows',
    hotkey: 'Alt + Space',
    pasteHotkey: 'Ctrl + ↵',
    downloadLabel: 'Download for Windows (.exe)',
    downloadHref:
      'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_x64-setup.exe',
    downloadName: 'Filo_0.5.0_x64-setup.exe',
    note: 'Windows 10 & 11 (64-bit) · Simple .exe setup · Full parity with macOS on voice, OCR & Ctrl+Enter paste',
  },
  linux: {
    label: 'Linux (Beta · X11)',
    hotkey: 'Alt + Space',
    pasteHotkey: 'Ctrl + ↵',
    downloadLabel: 'Download for Linux (.AppImage)',
    downloadHref:
      'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_amd64.AppImage',
    downloadName: 'Filo_0.5.0_amd64.AppImage',
    note: 'Beta on Ubuntu & Debian X11 · Prebuilt .AppImage & .deb · Global X11 hotkeys & local search',
  },
  extension: {
    label: 'Chrome & Edge Extension',
    hotkey: '⌥ Space / Alt+Space',
    pasteHotkey: '1-Click Attach',
    downloadLabel: 'Download Browser Extension (.zip)',
    downloadHref: '/downloads/Filo_Chrome_Edge_Extension_v0.5.0.zip',
    downloadName: 'Filo_Chrome_Edge_Extension_v0.5.0.zip',
    note: 'Works on Mac, Windows & Linux · Sends picked files straight into web upload buttons',
  },
}

export default function HelpPage({
  onOpenFeedback,
}: {
  onOpenFeedback?: () => void
}) {
  const resolveHashTab = (): PlatformTab => {
    if (typeof window === 'undefined') return 'macos'
    const h = window.location.hash.replace('#', '').toLowerCase()
    if (h === 'windows' || h === 'linux' || h === 'extension') return h
    return 'macos'
  }

  const [platform, setPlatform] = useState<PlatformTab>(() => resolveHashTab())

  useEffect(() => {
    const sync = () => setPlatform(resolveHashTab())
    window.addEventListener('hashchange', sync)
    window.addEventListener('popstate', sync)
    return () => {
      window.removeEventListener('hashchange', sync)
      window.removeEventListener('popstate', sync)
    }
  }, [])

  const active = PLATFORM_META[platform]

  return (
    <main data-testid="help-page" className="mx-auto w-full max-w-[1160px] flex-1 px-4 pt-9 pb-20 sm:px-8 sm:pt-12 sm:pb-28 lg:px-10">
      <header className="mx-auto max-w-[780px] text-center">
        <h1 className="font-editorial text-[34px] leading-[1.08] font-normal tracking-[-0.024em] text-[#141413] sm:text-[48px] md:text-[56px]">
          Up and running in{' '}
          <em className="italic text-[#1D4ED8]">under two minutes.</em>
        </h1>

        <p className="font-narrative mx-auto mt-4 max-w-[620px] text-[15.5px] leading-[1.6] text-[#57534E] sm:mt-5 sm:text-[16.5px]">
          Follow a few simple steps to install Fi/o, pick the folders you want to search, and drop
          your files straight into emails, chats, or upload forms on Mac, Windows, or Linux.
        </p>

        {/* Interactive Platform Switcher */}
        <div
          role="tablist"
          aria-label="Choose operating system guide"
          className="mt-7 grid w-full grid-cols-2 gap-1.5 rounded-[18px] border border-[rgba(20,20,19,0.1)] bg-white p-1.5 shadow-xs sm:mt-8 sm:inline-flex sm:w-auto sm:flex-wrap sm:items-center sm:justify-center sm:rounded-full"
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
        className="mt-8 rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-5 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:mt-10 sm:rounded-[22px] sm:p-9"
      >
        <div className="flex flex-wrap items-center justify-between gap-4 border-b border-[rgba(20,20,19,0.08)] pb-6 sm:gap-6">
          <div className="min-w-0">
            <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
              <Laptop className="h-4 w-4" />
              <span>{active.label} Guide</span>
            </div>
            <h2 className="font-editorial mt-1.5 text-[26px] leading-[1.15] font-normal text-[#141413] sm:text-[30px]">
              Install &amp; use Fi/o on {active.label}
            </h2>
            <p className="mt-1 text-[14px] text-[#57534E]">{active.note}</p>
          </div>
          <a
            href={active.downloadHref}
            download={active.downloadName}
            data-testid={`help-download-${platform}`}
            className="inline-flex w-full items-center justify-center gap-2 rounded-full bg-[#1D4ED8] px-5 py-2.5 text-[13.5px] font-medium text-white shadow-[0_10px_22px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF] sm:w-auto"
          >
            <ArrowDownToLine className="h-4 w-4" />
            {active.downloadLabel}
          </a>
        </div>

        {platform === 'macos' && (
          <div className="mt-7 grid gap-8 lg:grid-cols-12">
            <div className="space-y-4 lg:col-span-6">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                1 · Drag to Applications &amp; Open
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Open the downloaded <code className="font-mono text-[12.5px]">.dmg</code> file, drag{' '}
                <strong>Fi/o</strong> into <strong>Applications</strong>, and open it. The setup
                window appears right away with zero surprise permission popups.
              </p>
              <p className="rounded-[10px] bg-[#FAF8F5] px-3 py-2 text-[12.5px] leading-[1.55] text-[#57534E]">
                Preview builds use an ad-hoc signature until Apple Notarization is active: if macOS
                shows <strong>&ldquo;Apple could not verify Fi/o&rdquo;</strong>, click{' '}
                <strong>Done</strong> (not Move to Bin), open{' '}
                <strong>System Settings → Privacy &amp; Security</strong>, and click{' '}
                <strong>Open Anyway</strong> — or run{' '}
                <code className="font-mono text-[11.5px]">
                  xattr -dr com.apple.quarantine /Applications/Filo.app
                </code>{' '}
                once in Terminal.
              </p>

              <h3 className="pt-2 text-[16px] font-semibold text-[#141413]">
                2 · Pick Specific Folders or Full Mac Search
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Tap <strong>+ Desktop</strong>, <strong>+ Documents</strong>,{' '}
                <strong>+ Downloads</strong>, or any custom folder—or turn on{' '}
                <strong>Full System Access</strong> to index your whole user folder. Personal media
                like Apple Music and Photos are always left untouched.
              </p>

              <h3 className="pt-2 text-[16px] font-semibold text-[#141413]">
                3 · Turn on Quick Paste into Apps (Optional)
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Open <strong>Fi/o Settings → Voice &amp; Safety</strong> and flip{' '}
                <strong>Auto-Paste into Active Apps</strong> on so pressing{' '}
                <code className="font-mono text-[12.5px]">⌘↵</code> pastes files straight into your
                open email, chat, or upload window. You can verify any download against{' '}
                <code className="font-mono text-[12px]">SHA256SUMS.txt</code> on GitHub Releases.
              </p>
            </div>

            <div className="lg:col-span-6">
              <div className="overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-3">
                <img
                  src="/images/guide-onboarding-folders.png"
                  alt="Fi/o setup screen letting you choose specific folders or full system access"
                  className="w-full rounded-[10px] border border-[rgba(20,20,19,0.08)]"
                />
                <p className="mt-2.5 text-center text-[12px] text-[#78716C]">
                  You stay in charge: macOS only asks for access after you flip a toggle on.
                </p>
              </div>
            </div>
          </div>
        )}

        {platform === 'windows' && (
          <div className="mt-7 grid gap-8 md:grid-cols-2">
            <div className="min-w-0 space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                1 · Run the Windows Installer (.exe or .msi)
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Download and run{' '}
                <code className="font-mono text-[12.5px]">Filo_0.5.0_x64-setup.exe</code> using the
                blue button above. On first launch before Microsoft SmartScreen builds reputation,
                click <strong>More info → Run anyway</strong> once. You can also verify checksums with{' '}
                <code className="font-mono text-[12px]">SHA256SUMS.txt</code>.
              </p>
              <div className="flex flex-wrap gap-2 pt-1 text-[12.5px]">
                <a
                  href="https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_x64_en-US.msi"
                  download="Filo_0.5.0_x64_en-US.msi"
                  className="rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 font-medium text-[#141413] hover:border-[rgba(20,20,19,0.3)]"
                >
                  Download .msi installer
                </a>
                <a
                  href="/downloads/Filo_Windows_Setup_Kit_v0.5.0.zip"
                  download="Filo_Windows_Setup_Kit_v0.5.0.zip"
                  className="rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 font-medium text-[#57534E] hover:text-[#141413]"
                >
                  Source build kit (.zip)
                </a>
              </div>
            </div>
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                2 · Everyday Flow on Windows
              </h3>
              <ul className="space-y-2.5 text-[14px] text-[#57534E]">
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Reads Receipts &amp; Scans Offline:</strong> Built-in Windows text
                    recognition indexes screenshots and scanned PDFs privately on your laptop.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Copy &amp; Paste Files Anywhere:</strong> Press{' '}
                    <code className="font-mono text-[12px]">Enter</code> to copy files cleanly, or{' '}
                    <code className="font-mono text-[12px]">Ctrl+Enter</code> to paste them right
                    into Outlook, Slack, Teams, or File Open windows.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Same Fast Memory:</strong> Stays lightweight on your PC with zero cloud
                    accounts or uploads.
                  </span>
                </li>
              </ul>
            </div>
          </div>
        )}

        {platform === 'linux' && (
          <div className="mt-7 grid gap-8 md:grid-cols-2">
            <div className="min-w-0 space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                1 · Run AppImage or Install .deb Package
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Download <code className="font-mono text-[12.5px]">Filo_0.5.0_amd64.AppImage</code>{' '}
                above or grab the native <code className="font-mono text-[12.5px]">.deb</code>{' '}
                installer below. Global hotkeys and window paste require an <strong>X11</strong> session{' '}
                (Wayland compositors restrict global key captures). For offline OCR and clipboard paste on Ubuntu/Debian, install{' '}
                <code className="font-mono text-[12.5px]">tesseract-ocr</code> and{' '}
                <code className="font-mono text-[12.5px]">xclip</code>.
              </p>
              <pre className="overflow-x-auto rounded-[12px] bg-[#141413] p-4 font-mono text-[12px] leading-[1.6] text-[#FAF8F5]">
{`chmod +x Filo_0.5.0_amd64.AppImage
./Filo_0.5.0_amd64.AppImage`}
              </pre>
              <div className="flex flex-wrap gap-2 pt-1 text-[12.5px]">
                <a
                  href="https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_amd64.deb"
                  download="Filo_0.5.0_amd64.deb"
                  className="rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 font-medium text-[#141413] hover:border-[rgba(20,20,19,0.3)]"
                >
                  Download .deb package
                </a>
                <a
                  href="/downloads/Filo_Linux_Setup_Kit_v0.5.0.zip"
                  download="Filo_Linux_Setup_Kit_v0.5.0.zip"
                  className="rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 font-medium text-[#57534E] hover:text-[#141413]"
                >
                  Source build kit (.zip)
                </a>
              </div>
            </div>
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                2 · Beta Support (X11 Sessions)
              </h3>
              <ul className="space-y-2.5 text-[14px] text-[#57534E]">
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Paste Real Files Into Any App:</strong> Copies files straight to your
                    clipboard so <code className="font-mono text-[12px]">Ctrl+V</code> attaches them
                    inside Chrome, Firefox, and email clients.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Upload Window Shortcut:</strong> Press{' '}
                    <code className="font-mono text-[12px]">Ctrl+Enter</code> when a file picker is
                    open to jump straight to your chosen files.
                  </span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    <strong>Offline Image Text Search:</strong> Uses open local OCR so screenshots
                    and PDF scans are searchable immediately.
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
                1 · Add to Chrome or Edge (20 seconds)
              </h3>
              <ol className="list-decimal space-y-2 pl-5 text-[14px] leading-[1.6] text-[#57534E]">
                <li>
                  Download and unzip the browser extension file using the blue button above.
                </li>
                <li>
                  Visit <code className="font-mono text-[12.5px]">chrome://extensions</code> (or{' '}
                  <code className="font-mono text-[12.5px]">edge://extensions</code>) and switch on{' '}
                  <strong>Developer mode</strong> in the top corner.
                </li>
                <li>
                  Click <strong>Load unpacked</strong> and choose the unzipped folder.
                </li>
                <li>
                  In Fi/o <strong>Fi/o Settings → Advanced &amp; Help → AI Tools (MCP)</strong>, switch on{' '}
                  <strong>Localhost Bridge</strong>, copy the bridge token, and paste it once into
                  the extension popup.
                </li>
              </ol>
            </div>
            <div className="space-y-3">
              <h3 className="text-[16px] font-semibold text-[#141413]">
                2 · Helpful for Stubborn Web Upload Forms
              </h3>
              <p className="text-[14px] leading-[1.6] text-[#57534E]">
                Some websites block dragging or pasting files into their upload buttons. When that
                happens:
              </p>
              <ul className="space-y-2 text-[14px] text-[#57534E]">
                <li className="flex items-start gap-2">
                  <Chrome className="mt-0.5 h-4 w-4 shrink-0 text-[#1D4ED8]" />
                  <span>Pick one or several files in Fi/o and press <strong>⌘↵ / Insert</strong>.</span>
                </li>
                <li className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                  <span>
                    Click the Fi/o icon in your browser toolbar and choose{' '}
                    <strong>Attach Staged Files to Tab</strong> to fill the upload box in one click.
                  </span>
                </li>
              </ul>
            </div>
          </div>
        )}
      </section>

      {/* Everyday Mastery + Multi-File Overlay Visual */}
      <section className="mt-10 grid items-center gap-8 rounded-[20px] border border-[rgba(20,20,19,0.08)] bg-[#F4F0E8] p-5 sm:mt-12 sm:gap-10 sm:rounded-[22px] sm:p-10 lg:grid-cols-12">
        <div className="min-w-0 space-y-4 lg:col-span-5">
          <div className="inline-flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
            <Keyboard className="h-4 w-4" />
            <span>Shortcut Cheat Sheet</span>
          </div>
          <h2 className="font-editorial text-[27px] leading-[1.12] font-normal text-[#141413] sm:text-[32px]">
            Pick multiple files, then drop or paste them together.
          </h2>
          <dl className="divide-y divide-[rgba(20,20,19,0.08)] border-t border-[rgba(20,20,19,0.08)] text-[13.5px]">
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Open Search Bar</dt>
              <dd className="font-mono font-semibold text-[#141413]">{active.hotkey}</dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Single-Key Reflex (configurable)</dt>
              <dd className="font-mono font-semibold text-[#1D4ED8]">
                {platform === 'macos'
                  ? 'Hold Right ⌥ Speak · Tap Type'
                  : platform === 'windows'
                    ? 'Hold Right Alt Speak · Tap Type'
                    : 'Global Hotkey (Beta X11)'}
              </dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Instant Shrink / PDF / Portable</dt>
              <dd className="font-mono font-semibold text-[#141413]">
                {platform === 'macos' ? '⌥ 1 · ⌥ 2 · ⌥ 3' : 'Alt + 1 · Alt + 2 · Alt + 3'}
              </dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Speak Your Search</dt>
              <dd className="font-mono font-semibold text-[#141413]">Hold / Tap Tab</dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Pick multiple files</dt>
              <dd className="font-mono font-semibold text-[#141413]">Click file icons</dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Actions, Convert &amp; Pin Alias</dt>
              <dd className="font-mono font-semibold text-[#141413]">
                {platform === 'macos' ? '⌘ K · /pdf' : 'Ctrl + K · /pdf'}
              </dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Run Action &amp; Copy / Paste</dt>
              <dd className="font-mono font-semibold text-[#141413]">
                {platform === 'macos' ? '⌘ ⇧ ↵' : 'Ctrl + Shift + ↵'}
              </dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Copy Matched Row / Text</dt>
              <dd className="font-mono font-semibold text-[#141413]">
                {platform === 'macos' ? '⌘ ⇧ C' : 'Ctrl + Shift + C'}
              </dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Show Containing Folder</dt>
              <dd className="font-mono font-semibold text-[#141413]">
                {platform === 'macos' ? '⌘ O' : 'Ctrl + O'}
              </dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">IDE &amp; Terminal @filepath</dt>
              <dd className="font-mono font-semibold text-[#141413]">↵ in Cursor / VS Code / Terminal</dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Copy &amp; return to app</dt>
              <dd className="font-mono font-semibold text-[#141413]">↵ Enter</dd>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 py-2.5">
              <dt className="text-[#57534E]">Paste / Insert straight in</dt>
              <dd className="font-mono font-semibold text-[#1D4ED8]">{active.pasteHotkey}</dd>
            </div>
          </dl>
          <p className="pt-1 text-[12.5px] leading-[1.55] text-[#57534E]">
            When a new screenshot or download lands, Fi/o briefly shows a 3-second corner pill so
            you can drag it immediately. Open <strong>Fi/o Settings → Voice &amp; Safety</strong> to
            review auto-learned shortcuts or export a metadata-only{' '}
            <code className="font-mono text-[#141413]">.filo-aliases.json</code> pack with your team—all
            local search, voice, OCR, and transforms in Fi/o v0.5 are completely free.
          </p>
        </div>

        <div className="min-w-0 lg:col-span-7">
          <div className="rounded-[18px] border border-[rgba(20,20,19,0.1)] bg-white p-3.5 shadow-[0_18px_46px_rgba(20,20,19,0.08)]">
            <img
              src="/images/guide-overlay-handoff.png"
              alt="Fi/o search window showing two files selected and quick insert into Chrome"
              className="w-full rounded-[12px]"
            />
          </div>
          <p className="mt-2.5 flex items-center justify-center gap-1.5 text-center text-[12px] text-[#57534E]">
            <HelpCircle className="h-3.5 w-3.5 text-[#1D4ED8]" />
            Select files from different searches or folders, then drag, copy, or insert them all in
            one step.
          </p>
        </div>
      </section>

      {onOpenFeedback && (
        <section className="mt-8 flex flex-wrap items-center justify-between gap-4 rounded-[18px] border border-[rgba(20,20,19,0.09)] bg-white px-6 py-5">
          <div>
            <h3 className="text-[16px] font-semibold text-[#141413]">
              Something not working or missing a file?
            </h3>
            <p className="mt-0.5 text-[13.5px] text-[#57534E]">
              Pick what went wrong in plain English—no GitHub or technical background needed.
            </p>
          </div>
          <button
            type="button"
            data-testid="help-report-feedback"
            onClick={onOpenFeedback}
            className="rounded-full bg-[#141413] px-5 py-2.5 text-[13px] font-medium text-[#FAF8F5] transition hover:bg-[#141413]/90"
          >
            Report an Issue
          </button>
        </section>
      )}
    </main>
  )
}
