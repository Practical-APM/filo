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
    id: 'v0.5.0',
    version: 'v0.5.0',
    kind: 'Major Update',
    date: 'Studio Polish & Offline Voice Upgrade',
    headline: 'Hold one key to talk even in a whisper, cut out subjects locally, and breeze through setup.',
    pmStory:
      'We rewrote the parts users notice most: softer voices are clearly understood offline, microphone listening stays off until you hold your key, file transforms no longer cut corners, and Setup + Settings feel calm from second one.',
    highlights: [
      {
        badge: 'New',
        title: 'Hold-to-talk default with zero constant mic indicator',
        detail:
          'Hold Right Option (or Right Alt on Windows) when you want voice, or turn on optional “Hey Fi/o” in Settings.',
      },
      {
        badge: 'Faster',
        title: 'Stronger offline voice on whispers, accents & room noise',
        detail:
          'Upgraded offline speech leveling and cleanup catches quiet queries cleanly without sending audio online.',
      },
      {
        badge: 'New',
        title: 'Real local AI subject cutouts & sharp smaller PDFs',
        detail:
          'Remove backgrounds accurately offline and shrink PDFs without turning selectable text into blurry images.',
      },
      {
        badge: 'Fixed',
        title: 'Calm 4-step Setup, 3-tab Settings & macOS/Windows parity',
        detail:
          'Removed cluttered menus and half-finished toggles so everything on Mac and Windows 10/11 works smoothly—plus one-click VS Code MCP setup, BMP/TIFF scan OCR, and an in-app Speed Check export.',
      },
    ],
  },
  {
    id: 'v0.4.4',
    version: 'v0.4.4',
    kind: 'Major Update',
    date: 'Safer Sharing & Full PDFs',
    headline: 'Shares only what you pick, shrinks full PDFs cleanly, and leaves cloud files alone.',
    pmStory:
      'Every small hiccup slows you down when you are busy. This update keeps multi-file sharing, PDF compression, and privacy completely effortless.',
    highlights: [
      {
        badge: 'Fixed',
        title: 'Shares only the exact files you pick',
        detail:
          'Picking two files shares only those two—never other files nearby.',
      },
      {
        badge: 'Fixed',
        title: 'Shrinks long PDFs with zero missing pages',
        detail:
          'Every page stays intact, Word copies stay clean, and photos stay upright.',
      },
      {
        badge: 'Fixed',
        title: 'Leaves cloud-only files untouched',
        detail:
          'Online-only iCloud and OneDrive files stay in the cloud unless you open them.',
      },
      {
        badge: 'Fixed',
        title: 'Clear previews & private shortcuts',
        detail:
          'Preview features are clearly labeled, and password apps are always skipped.',
      },
    ],
  },
  {
    id: 'v0.4.3',
    version: 'v0.4.3',
    kind: 'Major Update',
    date: 'Hands-Free Voice',
    headline: 'Say “Hey Fi/o” hands-free and attach with a quick “paste it.”',
    pmStory:
      'When your hands are busy, just say “Hey Fi/o.” It spots the email you are writing, shows the right file, and waits for you to say “paste it.”',
    highlights: [
      {
        badge: 'New',
        title: 'Hands-free “Hey Fi/o” (Preview)',
        detail:
          'Record three quick voice samples once and call Fi/o anytime without touching your keyboard.',
      },
      {
        badge: 'New',
        title: 'Matches what is open on your screen',
        detail:
          'Looks at your active email or document title to bring matching files straight to the top.',
      },
      {
        badge: 'New',
        title: 'Waits for “paste it” & skips calls',
        detail:
          'Never attaches without your okay, and pauses automatically during video calls or low battery.',
      },
      {
        badge: 'Fixed',
        title: 'Clean dark icon & faster setup on Windows',
        detail:
          'Windows gets the crisp dark Fi/o icon and the same smooth welcome setup as Mac.',
      },
    ],
  },
  {
    id: 'v0.4.1',
    version: 'v0.4.1',
    kind: 'Major Update',
    date: 'One-Key Wake & Corner Grab',
    headline: 'Open Fi/o with one key, grab new screenshots from your corner, and teach Fi/o your favorites.',
    pmStory:
      'Great tools stay out of your way. Tap one key to search, hold it to speak, or drag a fresh screenshot right out of your screen corner.',
    highlights: [
      {
        badge: 'New',
        title: 'One-key wake & 3-second screenshot grab',
        detail:
          'Tap Right Option (or Right Alt) to type, hold to speak, or grab new screenshots right from the corner.',
      },
      {
        badge: 'New',
        title: 'Follows soft voices & quick mind changes',
        detail:
          'Say “resume, wait no, cover letter” and Fi/o catches what you meant right away.',
      },
      {
        badge: 'New',
        title: 'One-key shortcuts & smarter picks',
        detail:
          'Press Option+1, 2, or 3 to resize or convert on the spot, and files you pick twice move to #1.',
      },
      {
        badge: 'Faster',
        title: 'Short links for coding apps & shared favorites',
        detail:
          'Pastes clean project links in coding tools, and lets teammates import your favorite file nicknames.',
      },
    ],
  },
  {
    id: 'v0.4.0',
    version: 'v0.4.0',
    kind: 'Major Update',
    date: 'Convert Files & Voice Nicknames',
    headline: 'Turn files into PDF or Word on the spot, save nicknames, and hide private folders.',
    pmStory:
      'Sometimes finding a file isn’t enough—it needs to be a smaller PDF or a Word doc first. Fi/o now makes ready-to-send copies without touching your originals.',
    highlights: [
      {
        badge: 'New',
        title: 'Convert, shrink, and bundle files safely',
        detail:
          'Turn PDFs into Word docs, merge receipt photos into one PDF, or pull just the spreadsheet rows you need.',
      },
      {
        badge: 'New',
        title: 'Quick actions menu & instant text copy',
        detail:
          'Press Command+K (or Ctrl+K) on any file to convert it or copy all readable text in one click.',
      },
      {
        badge: 'New',
        title: 'Personal nicknames like “my PAN card”',
        detail:
          'Save everyday names on any file so asking for them always puts that exact file first.',
      },
      {
        badge: 'Fixed',
        title: 'Passwords & private folders stay hidden',
        detail:
          'Password files and any words you block never show up in searches or AI tools.',
      },
    ],
  },
  {
    id: 'v0.3.6',
    version: 'v0.3.6',
    kind: 'Feature Update',
    date: 'Instant Copy & Cleaner Controls',
    headline: 'Zero-lag copy, single-row spreadsheet copy, and simpler settings.',
    pmStory:
      'You shouldn’t have to send an entire spreadsheet just to share one invoice line. This update removes tiny delays and adds quick row copy.',
    highlights: [
      {
        badge: 'New',
        title: 'Copy one spreadsheet row (⌘⇧C)',
        detail:
          'Copy just the matched invoice line or text snippet straight into chat.',
      },
      {
        badge: 'New',
        title: 'Jump straight to a folder (⌘O)',
        detail:
          'Open the exact folder in Finder or Explorer with one shortcut without editing anything.',
      },
      {
        badge: 'Faster',
        title: 'Zero-delay copy & smooth Mac install',
        detail:
          'Pressing Enter copies right away with no pause, and the Mac installer opens cleanly.',
      },
      {
        badge: 'Fixed',
        title: 'Cleaner voice settings',
        detail:
          'Everyday voice options stay clear upfront while extra switches stay neatly tucked away.',
      },
    ],
  },
  {
    id: 'v0.3.2',
    version: 'v0.3.2',
    kind: 'Feature Update',
    date: 'Quick Feedback & AI Folder Picks',
    headline: '15-second feedback cards and clear folder switches for AI tools.',
    pmStory:
      'Letting us know when something feels off should take seconds—and choosing what AI apps can read should be one tap.',
    highlights: [
      {
        badge: 'New',
        title: '15-second feedback card',
        detail:
          'Tap what went wrong in plain English and send a note with zero personal files attached.',
      },
      {
        badge: 'New',
        title: 'Pick exact folders AI tools can see',
        detail:
          'Flip switches to limit Claude or Cursor strictly to the folders you approve.',
      },
      {
        badge: 'Fixed',
        title: 'Right shortcuts on Mac, Windows & Linux',
        detail:
          'Every shortcut hint adjusts automatically to your computer, and updates show clear progress.',
      },
    ],
  },
  {
    id: 'v0.3.1',
    version: 'v0.3.1',
    kind: 'Feature Update',
    date: 'Smoother Mic & Mobile Pages',
    headline: 'Better setup mic tests, reliable shortcuts, and mobile-friendly guides.',
    pmStory:
      'A careful polish update fixing mic testing during setup, shortcut conflicts, browser uploads, and phone readability.',
    highlights: [
      {
        badge: 'New',
        title: 'Test Fi/o speed on your own computer',
        detail:
          'Run a quick check on your laptop and preview the results right on our Performance page.',
      },
      {
        badge: 'Fixed',
        title: 'Setup mic listens smoothly & Esc cancels fast',
        detail:
          'Testing your mic listens until you finish, and pressing Esc stops right away.',
      },
      {
        badge: 'Fixed',
        title: 'Safe shortcuts & predictable multi-file paste',
        detail:
          'Your old shortcut stays safe if a new key clashes, and pasting sends only what you picked.',
      },
      {
        badge: 'Fixed',
        title: 'Works on open browser tabs + reads well on phones',
        detail:
          'Browser uploads work on tabs already open, and every page looks great on mobile.',
      },
    ],
  },
  {
    id: 'v0.3.0',
    version: 'v0.3.0',
    kind: 'Major Update',
    date: 'Instant Paste & Windows / Linux',
    headline: 'Skip “Choose File” windows and paste straight into your work.',
    pmStory:
      'Finding a file fast only helps half as much if upload popups still slow you down. Press Command+Enter to drop files straight where you are working.',
    highlights: [
      {
        badge: 'New',
        title: 'Paste directly into open upload popups',
        detail:
          'Press Command+Enter (or Ctrl+Enter) to attach picked files straight into open apps or upload windows.',
      },
      {
        badge: 'New',
        title: 'Chrome & Edge helper',
        detail:
          'Attach picked files into websites in one click from your browser toolbar.',
      },
      {
        badge: 'New',
        title: 'Windows & Linux installers',
        detail:
          'The same offline search, spreadsheet answers, and instant paste arrive on Windows and Linux.',
      },
      {
        badge: 'Faster',
        title: 'Smarter folder sharing for AI tools',
        detail:
          'AI apps can now compare several files at once and check outlines before reading full docs.',
      },
    ],
  },
  {
    id: 'v0.2.5',
    version: 'v0.2.5',
    kind: 'Feature Update',
    date: 'Multi-File Bundles & Guided Setup',
    headline: 'Pick files across different folders together—with calm permissions.',
    pmStory:
      'You often need a contract from Documents alongside a sheet from Downloads. Now you can bundle them together and pick folders calmly during setup.',
    highlights: [
      {
        badge: 'New',
        title: 'Multi-file bundle selection',
        detail:
          'Checkmark files across separate searches and drag or paste the whole bundle together.',
      },
      {
        badge: 'Fixed',
        title: 'Step-by-step guided setup',
        detail:
          'Choose specific folders or full search—system prompts only appear when you turn them on.',
      },
      {
        badge: 'Fixed',
        title: 'Skips Music and personal Photo libraries',
        detail:
          'Fi/o leaves your personal media untouched so you never see surprise permission popups.',
      },
      {
        badge: 'Fixed',
        title: 'Clear “No results found” state',
        detail:
          'If nothing matches your search, Fi/o says so clearly instead of guessing.',
      },
    ],
  },
  {
    id: 'v0.2.0',
    version: 'v0.2.0',
    kind: 'Major Update',
    date: 'Voice & Search by Meaning',
    headline: 'Speak naturally to find files—even in noisy rooms.',
    pmStory:
      'Half the time you don’t know the filename—only “the spreadsheet I edited yesterday.” Fi/o understands natural voice and meaning completely offline.',
    highlights: [
      {
        badge: 'Faster',
        title: '97.89% accurate voice in busy rooms',
        detail:
          'Speak naturally while Fi/o skips muffled headset mics and filters background chatter.',
      },
      {
        badge: 'New',
        title: 'Search by meaning or rough dates',
        detail:
          'Find files from plain descriptions or phrases like “last Tuesday” even when none of those words are in the name.',
      },
      {
        badge: 'New',
        title: 'Custom shortcuts & 1-click AI setup',
        detail:
          'Pick your own keys for typing vs. speaking and connect Claude or Cursor in one click.',
      },
      {
        badge: 'Faster',
        title: 'Light 67 MB idle memory',
        detail:
          'Voice and smart search go right back to sleep after each search to keep your laptop fast.',
      },
    ],
  },
  {
    id: 'v0.1.5',
    version: 'v0.1.5',
    kind: 'Feature Update',
    date: 'Search Inside Photos & Scans',
    headline: 'Every screenshot, receipt photo, and scanned PDF becomes searchable.',
    pmStory:
      'Folders fill up with screenshots called IMG_4821.png. Fi/o reads the words inside pictures and scans offline so you can find them in seconds.',
    highlights: [
      {
        badge: 'New',
        title: 'Reads words inside screenshots & photos',
        detail:
          'Find receipts, IDs, or whiteboard shots by typing any word printed inside the picture.',
      },
      {
        badge: 'New',
        title: 'Automatic background updates',
        detail:
          'New screenshots and saved scans become searchable within seconds without touching originals.',
      },
    ],
  },
  {
    id: 'v0.1.0',
    version: 'v0.1.0',
    kind: 'Core Launch',
    date: 'First Release',
    headline: 'Instant search bar with spreadsheet lookup & 1-click drag.',
    pmStory:
      'Fi/o started with one simple goal: attach any file or check a spreadsheet line without digging through five folders.',
    highlights: [
      {
        badge: 'New',
        title: 'Appears anywhere with Option + Space',
        detail:
          'Opens over whatever app you are using and disappears as soon as you drop your file.',
      },
      {
        badge: 'Faster',
        title: 'Instant Excel lookup',
        detail:
          'Type any invoice number to find the exact tab and row without waiting for Excel to open.',
      },
      {
        badge: 'New',
        title: '1-click drag & zero file changes',
        detail:
          'Grab results on the first click—no account, no cloud upload, and no edits to your files.',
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
          See what changed in each release—short, clear, and easy to try yourself.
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
            <span>What’s next in v0.6</span>
          </div>
          <h3 className="font-editorial mt-1.5 text-[24px] leading-[1.15] font-normal text-[#141413] sm:text-[28px]">
            Optional cloud team backups, deeper folder connectors, and multilingual voice search
          </h3>
          <p className="mt-1.5 text-[14px] leading-[1.6] text-[#57534E]">
            Curious what is coming next, or want to test Fi/o’s speed on your own computer?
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
