import { useState } from 'react'
import { ArrowRight, CheckCircle2, Sparkles, Wrench } from 'lucide-react'
import { ReleaseDemoStage, type ReleaseDemoId } from '../components/ReleaseDemoStage'
import type { LandingRoute } from '../components/SiteHeader'

interface ReleaseHighlight {
  badge: 'New' | 'Faster' | 'Fixed'
  title: string
  detail: string
}

interface ReleaseEntry {
  id: ReleaseDemoId
  version: string
  kind: 'Major Update' | 'Feature Update' | 'Core Launch'
  date: string
  headline: string
  pmStory: string
  highlights: ReleaseHighlight[]
}

const RELEASES: ReleaseEntry[] = [
  {
    id: 'v0.4.4',
    version: 'v0.4.4',
    kind: 'Major Update',
    date: 'Privacy Lock, Safe File Prep & Honest Fixes',
    headline: 'Locks down local privacy, fixes PDF compression & Word exports, skips cloud-only files, and protects your clipboard.',
    pmStory:
      'Before chasing new features, we audited every corner of Fi/o for rough edges and safety gaps. Version 0.4.4 closes critical privacy holes, ensures long PDFs never lose pages when compressed, cleans up Word and accented PDF exports, stops indexing from downloading cloud files, and keeps every label honest across Mac, Windows, and Linux.',
    highlights: [
      {
        badge: 'Fixed',
        title: 'Safe multi-file uploads, locked local AI access & stricter license checks',
        detail:
          'Selecting 2+ files in the same folder now stages only the files you picked before opening an upload window—never surrounding files in Downloads. Your local AI connection requires a secret key on every request, blocks random websites from reading files, and fixes a bug where valid Pro license keys broke right after activation.',
      },
      {
        badge: 'Fixed',
        title: 'Compresses long PDFs cleanly, removes duplicate text & keeps photos upright',
        detail:
          'Compressing a PDF now keeps every single page (instead of stopping at 20) and keeps the smaller original if a file is already compact. PDF-to-Word and clean-text exports no longer repeat lines between paragraphs, accented letters stay readable in exported PDFs, portrait phone photos stay upright, and broken format buttons are hidden.',
      },
      {
        badge: 'Fixed',
        title: 'Zero accidental cloud downloads & opt-in clipboard screenshot saving',
        detail:
          'Indexing now skips online-only iCloud and OneDrive placeholders so your computer never downloads cloud files behind your back. Saving copied screenshots from your clipboard is now opt-in, auto-deletes temporary captures after 24 hours, and automatically ignores password managers and private browser windows.',
      },
      {
        badge: 'Fixed',
        title: 'Honest Beta labels, accurate screen hints & reliable recent-tray actions',
        detail:
          'Hands-Free Wake (now requiring at least 1 saved voice sample first) and Screen Context are clearly marked Beta, Fi/o no longer says it is reading an app when only the app name is visible, Actions now work cleanly on Just-Landed tray items, and Linux clearly notes its experimental status.',
      },
    ],
  },
  {
    id: 'v0.4.3',
    version: 'v0.4.3',
    kind: 'Major Update',
    date: 'Hands-Free Voice, Screen Context & Windows Polish',
    headline: 'Ask "Hey Fi/o" hands-free, pull files that match what is on your screen, and confirm out loud before pasting.',
    pmStory:
      'Sometimes both hands are busy—or you are replying to a thread without wanting to hunt for keywords. Version 0.4.3 adds optional offline "Hey Fi/o" hands-free listening trained to your own voice, understands which email or document you have open right now, requires a quick spoken confirmation before pasting, and upgrades the Windows icon and installer.',
    highlights: [
      {
        badge: 'New',
        title: 'Optional "Hey Fi/o" hands-free mode (Beta)',
        detail:
          'Turn on Hands-Free Mode (Beta) in Command Center after recording three quick samples of "Hey Fi/o." Filo listens silently using under 2 MB of extra memory and lets you speak a quick request.',
      },
      {
        badge: 'New',
        title: 'Screen Context hints for your active window (Beta)',
        detail:
          'When Fi/o wakes up, it checks only your active window title in RAM (plus deeper text when Accessibility is granted) and clears it when Fi/o closes. Saying "send the latest contract" boosts files matching that subject—and you can dismiss or pause any app in one click.',
      },
      {
        badge: 'New',
        title: 'Say "paste it" to attach safely—plus automatic call & battery protection',
        detail:
          'In hands-free mode, nothing gets pasted until you say "paste it" or "second one." If you click into another app mid-sentence, Fi/o stops safely before attaching. It also pauses listening automatically during Zoom/Meet calls, low battery, or password windows, and avoids triggering tinny Bluetooth headset mode.',
      },
      {
        badge: 'Fixed',
        title: 'Upgraded Windows brand icon, modern installer & full feature parity',
        detail:
          'Windows now ships with the crisp dark Fi/o emblem, a fast borderless setup flow that opens smoothly like Mac, and full parity with screen context, voice cleanup, file prep shortcuts, and hands-free controls.',
      },
    ],
  },
  {
    id: 'v0.4.1',
    version: 'v0.4.1',
    kind: 'Major Update',
    date: 'Everyday Habits, Quick Previews & Team Sharing',
    headline: 'Open Fi/o with one tap, grab screenshots from your screen corner, and teach Fi/o what you mean.',
    pmStory:
      'Great tools disappear into your day. Version 0.4.1 lets you tap or hold a single key to search or speak, grab fresh screenshots or downloads off a small corner pop-up with live previews, and teaches Fi/o to bring up your favorite files automatically when you pick them more than once.',
    highlights: [
      {
        badge: 'New',
        title: 'Open with one key & grab fresh screenshots from your corner',
        detail:
          'Tap Right Option (Mac) or Right Alt (Windows) to type, or hold it down while speaking—without getting in the way of Alt+Tab or clicks. When a screenshot or download arrives, a quiet 3-second corner pill pops up with a preview so you can Shrink, save as PDF, or Grab it in one click.',
      },
      {
        badge: 'New',
        title: 'Clearer voice search when speaking softly or changing your mind',
        detail:
          'Whether you speak quietly or correct yourself mid-sentence ("find resume, wait no, cover letter"), Fi/o filters room noise cleanly and follows your real intent. If you ever pick the right file twice after a misheard word, Fi/o learns that fix privately—and you can delete or reset any fix in Settings.',
      },
      {
        badge: 'New',
        title: 'Simple file shortcuts (Option+1/2/3) & smarter results over time',
        detail:
          'Press Option+1, Option+2, or Option+3 (Alt+1/2/3 on Windows) on any highlighted file to resize photos, shrink PDFs, or switch formats right on the spot. Pick the same file twice and it moves straight to #1 next time; pass over an old top hit and Fi/o adjusts quietly.',
      },
      {
        badge: 'Faster',
        title: 'Cleaner path paste in code editors, live setup practice & team sharing',
        detail:
          'Inside Cursor, VS Code, or Terminal, pressing Enter drops the short project file path straight in while Command+Enter still copies the real file. You can also export your saved shortcuts for teammates without sharing raw files, and test your real hotkeys live during setup.',
      },
    ],
  },
  {
    id: 'v0.4.0',
    version: 'v0.4.0',
    kind: 'Major Update',
    date: 'Everyday File Prep, Nicknames & Privacy',
    headline: 'Change a file format, save voice nicknames, and keep private files hidden.',
    pmStory:
      'Finding a file is only half the job—often a PDF needs to be a Word doc, a few receipt photos need to become one PDF, or a spreadsheet has thousands of extra rows. Version 0.4.0 lets you make ready-to-send copies right inside Fi/o without touching your original files, save personal voice nicknames, and hide sensitive folders automatically.',
    highlights: [
      {
        badge: 'New',
        title: 'Convert, shrink, and combine files safely',
        detail:
          'Turn a PDF into a Word doc or plain text, combine receipt photos into a single PDF, remove solid image backgrounds, or pull just the rows you searched for from a big spreadsheet. Originals stay untouched.',
      },
      {
        badge: 'New',
        title: 'One Actions menu (⌘K) & instant text copy',
        detail:
          'Press ⌘K (or Ctrl+K on Windows) on any file to convert it, copy all readable text straight to your clipboard, or add /pdf after a search to convert and paste in one go.',
      },
      {
        badge: 'New',
        title: 'Personal voice nicknames (like "my PAN card")',
        detail:
          'Save easy everyday nicknames inside Settings → Safety & Aliases—or on any search result—so saying "my PAN card" or "Q4 deck" always puts that exact file first.',
      },
      {
        badge: 'Fixed',
        title: 'Private files & password folders stay hidden by default',
        detail:
          'Password files, private keys, and any personal keywords you add are hidden automatically across both search results and connected AI tools.',
      },
    ],
  },
  {
    id: 'v0.3.6',
    version: 'v0.3.6',
    kind: 'Feature Update',
    date: 'Silky Speed & In-Place Actions',
    headline: 'Instant zero-lag copy, in-place snippet & folder actions, and a calmer Command Center.',
    pmStory:
      'You should not have to drag an entire spreadsheet just to copy one invoice line—or wade through technical toggles to adjust your mic. Version 0.3.6 removes subtle pauses, adds single-keystroke snippet & folder actions, and makes everyday controls effortless.',
    highlights: [
      {
        badge: 'New',
        title: 'Grab matched spreadsheet & receipt lines with ⌘⇧C',
        detail:
          'Press ⌘⇧C (or Ctrl+Shift+C on Windows & Linux) on any result to copy the matched invoice row or text snippet straight to your clipboard without leaving your workflow.',
      },
      {
        badge: 'New',
        title: 'Jump straight to any file folder with ⌘O',
        detail:
          'Click the folder icon or press ⌘O (Ctrl+O) on the selected result to highlight the exact file in Finder, Explorer, or Files—still 100% read-only.',
      },
      {
        badge: 'Faster',
        title: 'Zero-delay Enter copy & cleanly signed macOS installer',
        detail:
          'Removed the artificial pause after pressing Enter so copying and dismissing feels instant, and rebuilt the macOS download with clean inside-out bundle signatures.',
      },
      {
        badge: 'Fixed',
        title: 'Calmer Voice & AI controls + clearer everyday site guides',
        detail:
          'Command Center now keeps daily voice settings clean up front while tucking advanced search toggles neatly out of the way, and the homepage walks through all 5 daily workflows in plain English.',
      },
    ],
  },
  {
    id: 'v0.3.2',
    version: 'v0.3.2',
    kind: 'Feature Update',
    date: 'Clarity & Control Update',
    headline: '15-second issue reporting, per-folder AI scope, and cross-platform polish.',
    pmStory:
      'We smoothed out everyday rough edges across Mac, Windows, and Linux and made it effortless for anyone—technical or not—to tell us when something feels off, while keeping your files strictly private.',
    highlights: [
      {
        badge: 'New',
        title: '15-second Fix-It Card inside Fi/o & on the website',
        detail:
          'Tap what happened in plain English (like "Voice cut off" or "Missed a file"), preview the zero-files technical receipt, and send it in one click—no GitHub account required.',
      },
      {
        badge: 'New',
        title: 'Pick exactly which folders your AI tools can see',
        detail:
          'Inside Command Center → MCP, tap specific folder pills to limit Claude, Cursor, or scripts to only the directories you want shared.',
      },
      {
        badge: 'Fixed',
        title: 'Accurate Mac, Windows & Linux shortcuts + update progress',
        detail:
          'Every setup and Command Center tip now adapts cleanly between ⌘↵ and Ctrl+↵, in-app updates show live download progress, and offline Local Profile sign-in stays clear and honest.',
      },
    ],
  },
  {
    id: 'v0.3.1',
    version: 'v0.3.1',
    kind: 'Feature Update',
    date: 'Latest · Quality & Proof Update',
    headline: 'Smoother mic checks, reliable shortcuts, and open speed proof you can upload.',
    pmStory:
      'We put every screen of Fi/o through a careful hands-on test pass. This update fixes subtle glitches in onboarding mic tests, custom shortcuts, and browser uploads—while making every page comfortable on phones and letting you inspect your own speed results right on our Performance page.',
    highlights: [
      {
        badge: 'New',
        title: 'Run our speed suite & upload .json, .csv, or .md results',
        detail:
          'Generate triple-format benchmark reports on Mac, Windows, or Linux (now including Local AI tool checks) and upload them straight onto the Performance page.',
      },
      {
        badge: 'Fixed',
        title: 'Voice setup stays listening & Esc cancels cleanly',
        detail:
          'Clicking Test Mic in onboarding no longer stops early on release, and pressing Esc cancels listening immediately without running leftover searches.',
      },
      {
        badge: 'Fixed',
        title: 'Conflict-safe shortcuts & predictable multi-file paste',
        detail:
          'Your old hotkey stays intact if a new combo is blocked by your computer, local port edits take effect right away, and ⌘↵ sends only the exact files you staged.',
      },
      {
        badge: 'Fixed',
        title: 'Browser helper works on open tabs + mobile-ready pages',
        detail:
          'Upload injection now works on tabs opened before setup, and the entire website—including mobile navigation and stacked metric cards—reads cleanly on phones.',
      },
    ],
  },
  {
    id: 'v0.3.0',
    version: 'v0.3.0',
    kind: 'Major Update',
    date: 'Phase 3 Complete',
    headline: 'Skip upload popups. Drop files straight into what you are doing.',
    pmStory:
      'Searching for a file was only half the chore—clicking through endless “Choose File” windows still broke your focus. This release teaches Fi/o to paste, inject, and hand files straight into open emails, web forms, and AI tools across Mac, Windows, and Linux.',
    highlights: [
      {
        badge: 'New',
        title: 'Direct paste & upload dialog handoff',
        detail:
          'Press ⌘↵ (or Ctrl+↵) to jump back to your open window and paste files right in—or fill open upload popups automatically.',
      },
      {
        badge: 'New',
        title: 'Chrome & Edge upload helper',
        detail:
          'Sites that block drag-and-drop now let you attach all staged Fi/o files in one click from the browser toolbar.',
      },
      {
        badge: 'New',
        title: 'Windows & Linux setup kits',
        detail:
          'The same offline search, spreadsheet lookup, multi-file batching, and quick paste workflow now works on Windows 10/11 and Linux.',
      },
      {
        badge: 'Faster',
        title: 'Public Open Benchmark Suite & smarter AI memory',
        detail:
          'AI assistants can now compare multiple files at once, inspect document outlines before reading, and anyone can run our speed tests locally.',
      },
    ],
  },
  {
    id: 'v0.2.5',
    version: 'v0.2.5',
    kind: 'Feature Update',
    date: 'User Feedback & Onboarding Release',
    headline: 'Pick files across multiple folders at once—without surprise popups.',
    pmStory:
      'Real tasks rarely live inside one folder. Users needed to attach a contract from Documents alongside a spreadsheet from Downloads—and they told us getting hit by OS permission popups on launch felt jarring. We fixed both from the ground up.',
    highlights: [
      {
        badge: 'New',
        title: 'Multi-file batch selection',
        detail:
          'Click file icons across different searches to build a batch tray, then drag, copy, or paste the whole bundle together.',
      },
      {
        badge: 'Fixed',
        title: 'Calm, consent-first setup wizard',
        detail:
          'Pick exact folders (+ Desktop, + Documents, + Downloads) or full search yourself—system prompts only trigger after you flip a toggle on.',
      },
      {
        badge: 'Fixed',
        title: 'Zero unrelated Apple Music or Photos prompts',
        detail:
          'Fi/o skips personal music and photo libraries by default so you never see confusing media access requests.',
      },
      {
        badge: 'Fixed',
        title: 'Clear “No results found” state',
        detail:
          'If nothing matches what you typed or asked for, Fi/o tells you honestly instead of guessing unrelated files.',
      },
    ],
  },
  {
    id: 'v0.2.0',
    version: 'v0.2.0',
    kind: 'Major Update',
    date: 'Phase 2 · Voice & Meaning Release',
    headline: 'Speak naturally to find files—even when people are talking nearby.',
    pmStory:
      'Half the time you don’t remember a filename—you only remember “the last Excel file I edited” or “vendor contract from Tuesday”. Version 0.2.0 gave Fi/o accurate offline speech and meaning search that keeps working reliably in noisy rooms.',
    highlights: [
      {
        badge: 'Faster',
        title: '97.89% accurate voice understanding in 0.13 seconds',
        detail:
          'Hold Tab to speak naturally; Fi/o skips muffled Bluetooth headset mics and cleans up room background chatter automatically.',
      },
      {
        badge: 'New',
        title: 'Search by meaning, date, or vague memory',
        detail:
          'Find files by plain descriptions or relative dates even when those words aren’t inside the filename.',
      },
      {
        badge: 'New',
        title: 'Custom shortcuts & 1-click Local AI setup',
        detail:
          'Choose separate keys for typing vs. speaking and connect Claude Desktop or Cursor in one click.',
      },
      {
        badge: 'Faster',
        title: '67 MB idle memory footprint',
        detail:
          'Voice and meaning helpers stay asleep until you ask for them, then release memory back to your laptop right after.',
      },
    ],
  },
  {
    id: 'v0.1.5',
    version: 'v0.1.5',
    kind: 'Feature Update',
    date: 'Phase 1 · Offline Reading Release',
    headline: 'Every screenshot, receipt photo, and scanned PDF becomes searchable.',
    pmStory:
      'Desktop clutter is full of screenshots called IMG_4821.png and scanned contracts called scan_009.pdf. We added built-in offline reading so words printed inside images and scans are just as quick to find as regular text files.',
    highlights: [
      {
        badge: 'New',
        title: 'Reads text inside screenshots & photos offline',
        detail:
          'Find coffee receipts, ID photos, or whiteboard captures by typing any word printed inside the picture.',
      },
      {
        badge: 'New',
        title: 'Automatic background folder updates',
        detail:
          'New downloads, screenshots, and saved scans become searchable within seconds without touching original files.',
      },
    ],
  },
  {
    id: 'v0.1.0',
    version: 'v0.1.0',
    kind: 'Core Launch',
    date: 'Phase 0–1 · Initial Launch',
    headline: 'Instant search bar with sub-millisecond Excel lookup & first-click drag.',
    pmStory:
      'The first release of Fi/o proved a simple idea: you shouldn’t have to leave Chrome, Mail, or Slack and click through five Finder folders just to attach one file or verify a single row inside a spreadsheet.',
    highlights: [
      {
        badge: 'New',
        title: 'Instant wake anywhere (Option + Space)',
        detail:
          'Appears cleanly over any active app in under 30 milliseconds and disappears the second you drop your file.',
      },
      {
        badge: 'Faster',
        title: '0.3 ms Excel cell search across huge workbooks',
        detail:
          'Type any invoice ID or cell value to jump straight to the right spreadsheet tab and row without opening Excel.',
      },
      {
        badge: 'New',
        title: '1-click drag & 100% read-only promise',
        detail:
          'Grab results on the very first click—zero accounts, zero cloud uploads, and zero edits to your files.',
      },
    ],
  },
]

function badgeStyle(badge: ReleaseHighlight['badge']) {
  if (badge === 'New') return 'bg-[#EFF6FF] text-[#1D4ED8]'
  if (badge === 'Faster') return 'bg-[#EEF5F0] text-[#15803D]'
  return 'bg-[#FEF6E8] text-[#B45309]'
}

export default function ReleaseNotesPage({
  onNavigate,
}: {
  onNavigate: (route: LandingRoute, hash?: string) => void
}) {
  const [filter, setFilter] = useState<'all' | ReleaseDemoId>('all')

  const visibleReleases =
    filter === 'all' ? RELEASES : RELEASES.filter((item) => item.id === filter)

  return (
    <main
      data-testid="releases-page"
      className="mx-auto w-full max-w-[1160px] flex-1 px-4 pt-9 pb-20 sm:px-8 sm:pt-14 sm:pb-28 lg:px-10"
    >
      {/* Editorial Header */}
      <header className="max-w-[720px]">
        <h1 className="font-editorial text-[34px] leading-[1.08] font-normal tracking-[-0.025em] text-[#141413] sm:text-[48px] md:text-[58px]">
          Every improvement,{' '}
          <em className="italic text-[#1D4ED8]">explained simply.</em>
        </h1>
        <p className="font-narrative mt-4 text-[15.5px] leading-[1.6] text-[#57534E] sm:text-[16.5px]">
          Follow along as Fi/o gets faster and easier to use. Each update includes plain-English
          highlights and an interactive prototype showing what changed in practice.
        </p>

        {/* Version Filter Pills */}
        <div
          role="tablist"
          aria-label="Filter release notes by version"
          className="mt-7 flex flex-wrap items-center gap-2"
        >
          <button
            type="button"
            role="tab"
            aria-selected={filter === 'all'}
            data-testid="release-filter-all"
            onClick={() => setFilter('all')}
            className={`rounded-full px-3.5 py-1.5 text-[12.5px] font-medium transition ${
              filter === 'all'
                ? 'bg-[#141413] text-[#FAF8F5]'
                : 'border border-[rgba(20,20,19,0.12)] bg-white text-[#57534E] hover:text-[#141413]'
            }`}
          >
            All Updates ({RELEASES.length})
          </button>

          {RELEASES.map((r) => (
            <button
              key={r.id}
              type="button"
              role="tab"
              aria-selected={filter === r.id}
              data-testid={`release-filter-${r.id}`}
              onClick={() => setFilter(r.id)}
              className={`rounded-full px-3.5 py-1.5 text-[12.5px] font-medium transition ${
                filter === r.id
                  ? 'bg-[#1D4ED8] text-white'
                  : 'border border-[rgba(20,20,19,0.12)] bg-white text-[#57534E] hover:text-[#141413]'
              }`}
            >
              {r.version}
            </button>
          ))}
        </div>
      </header>

      {/* Release Feed */}
      <div className="mt-10 space-y-8 sm:mt-12 sm:space-y-10">
        {visibleReleases.map((release, idx) => (
          <article
            key={release.id}
            data-testid={`release-card-${release.id}`}
            className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-5 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:rounded-[24px] sm:p-8 lg:p-10"
          >
            <div className="grid items-start gap-7 lg:grid-cols-12 lg:gap-10">
              {/* Left: Plain-English PM Notes */}
              <div className="min-w-0 lg:col-span-6">
                <div className="flex flex-wrap items-center gap-2">
                  <span
                    className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[12px] font-semibold ${
                      idx === 0 && filter === 'all'
                        ? 'bg-[#1D4ED8] text-white'
                        : 'bg-[#141413] text-[#FAF8F5]'
                    }`}
                  >
                    {idx === 0 && <Sparkles className="h-3 w-3" />}
                    {release.version}
                  </span>
                  <span className="rounded-full bg-[#F2EFE9] px-3 py-1 text-[11.5px] font-medium text-[#57534E]">
                    {release.kind}
                  </span>
                  <span className="text-[12px] font-medium text-[#8C877E]">{release.date}</span>
                </div>

                <h2 className="font-editorial mt-4 text-[26px] leading-[1.14] font-normal tracking-[-0.015em] text-[#141413] sm:text-[32px]">
                  {release.headline}
                </h2>

                <p className="font-narrative mt-3 text-[15px] leading-[1.65] text-[#57534E]">
                  {release.pmStory}
                </p>

                <ul className="mt-5 divide-y divide-[rgba(20,20,19,0.07)] border-t border-[rgba(20,20,19,0.07)]">
                  {release.highlights.map((item) => (
                    <li key={item.title} className="py-3.5">
                      <div className="flex flex-wrap items-center gap-2">
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10.5px] font-semibold ${badgeStyle(
                            item.badge,
                          )}`}
                        >
                          {item.badge}
                        </span>
                        <span className="text-[14px] font-semibold text-[#141413]">
                          {item.title}
                        </span>
                      </div>
                      <p className="mt-1 text-[13.5px] leading-[1.55] text-[#57534E]">
                        {item.detail}
                      </p>
                    </li>
                  ))}
                </ul>
              </div>

              {/* Right: Live Interactive Prototype Visual */}
              <div className="min-w-0 lg:sticky lg:top-6 lg:col-span-6">
                <ReleaseDemoStage releaseId={release.id} />
              </div>
            </div>
          </article>
        ))}
      </div>

      {/* Bottom Helpful Links Banner */}
      <section className="mt-12 flex flex-col items-start justify-between gap-5 rounded-[20px] border border-[rgba(20,20,19,0.08)] bg-[#F4F0E8] p-6 sm:flex-row sm:items-center sm:p-8">
        <div className="max-w-[640px]">
          <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.1em] text-[#1D4ED8]">
            <CheckCircle2 className="h-4 w-4" />
            <span>Up next in v0.5</span>
          </div>
          <h3 className="font-editorial mt-1.5 text-[24px] leading-[1.15] font-normal text-[#141413] sm:text-[28px]">
            Visual screenshot thumbnails, Windows/Linux single-key &amp; live Apple Speech AGC
          </h3>
          <p className="mt-1.5 text-[14px] leading-[1.6] text-[#57534E]">
            Want to see what we are building next or verify our speed on your own computer?
          </p>
        </div>

        <div className="flex w-full flex-col gap-2.5 sm:w-auto sm:flex-row">
          <button
            type="button"
            onClick={() => onNavigate('roadmap')}
            className="inline-flex items-center justify-center gap-1.5 rounded-full bg-[#141413] px-5 py-2.5 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#292826]"
          >
            <span>View Roadmap</span>
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => onNavigate('performance')}
            className="inline-flex items-center justify-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.16)] bg-white px-5 py-2.5 text-[13.5px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
          >
            <Wrench className="h-3.5 w-3.5 text-[#1D4ED8]" />
            <span>Run Speed Test</span>
          </button>
        </div>
      </section>
    </main>
  )
}
