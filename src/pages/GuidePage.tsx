import { FolderCheck, Keyboard, Mic, MousePointerClick } from 'lucide-react'

const GUIDE_STEPS = [
  {
    num: '01',
    icon: FolderCheck,
    title: 'Ten-Second Permission Setup',
    body: 'Download Filo_0.2.0_aarch64.dmg, drag Fi/o into Applications, and open it. Flip two switches — Full Disk Access (all folders except Library & caches) and Microphone — directly via macOS. On first preview launch, Right-Click → Open approves Gatekeeper.',
    pill: 'Step 1 of 2',
  },
  {
    num: '02',
    icon: Keyboard,
    title: 'Press One Hotkey Anywhere',
    body: 'Tap Option+Space over Chrome, Gmail, Slack, or Figma to wake Fi/o centered above your window without switching Desktops. Tap Option+Shift+Space to jump straight into voice.',
    pill: '⌥Space · ⌥⇧Space',
  },
  {
    num: '03',
    icon: Mic,
    title: 'Speak & Pause, or Hold-to-Talk',
    body: 'Tap Tab while focused or use your voice hotkey and speak naturally. Audio runs 100% locally on your Mac and stops automatically as soon as you finish.',
    pill: '100% Local Voice',
  },
  {
    num: '04',
    icon: MousePointerClick,
    title: 'First-Click Drag & Drop',
    body: 'Grab any matching document, spreadsheet, or highlighted Excel row on the very first click and drop it straight into your app. Fi/o disappears immediately on drop.',
    pill: 'Sub-30ms Reflex',
  },
]

export default function GuidePage() {
  return (
    <section className="mx-auto max-w-[900px] px-6 pt-10 pb-20">
      <div className="mb-12 text-center">
        <h1 className="font-editorial text-[40px] leading-[1.08] font-normal tracking-[-0.025em] text-[#141413] sm:text-[54px]">
          From install to instant drops in <em className="italic text-[#1D4ED8]">60 seconds.</em>
        </h1>
        <p className="mx-auto mt-3 max-w-[460px] text-[15.5px] text-[#57534E]">
          Four crisp beats—zero accounts, zero cloud setup, and zero manual re-indexing.
        </p>
      </div>

      <div className="overflow-hidden rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.07)]">
        {GUIDE_STEPS.map((s) => (
          <div
            key={s.num}
            className="flex flex-col gap-4 p-6 sm:flex-row sm:items-start sm:justify-between"
          >
            <div className="flex gap-4">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[12px] bg-[#FAF8F5] text-[#1D4ED8]">
                <s.icon className="h-5 w-5" />
              </div>
              <div>
                <h2 className="text-[17px] font-medium text-[#141413]">{s.title}</h2>
                <p className="mt-1.5 max-w-[560px] text-[14px] leading-[1.6] text-[#57534E]">
                  {s.body}
                </p>
              </div>
            </div>
            <span className="shrink-0 self-start rounded-full bg-[#F2EFE9] px-3 py-1 font-mono text-[11.5px] text-[#57534E]">
              {s.pill}
            </span>
          </div>
        ))}
      </div>
    </section>
  )
}
