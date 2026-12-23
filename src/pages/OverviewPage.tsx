import { ArrowDownToLine, ArrowRight } from 'lucide-react'
import { OverlaySimulator } from '../components/OverlaySimulator'

export const DMG_DOWNLOAD_PATH = '/downloads/Filo_0.4.0_aarch64.dmg'

export default function OverviewPage({
  onNavigate,
}: {
  onNavigate: (page: 'workflows' | 'guide' | 'developers') => void
}) {
  return (
    <section className="mx-auto max-w-[960px] px-6 pt-12 pb-20 text-center sm:pt-16">
      <h1 className="font-editorial mx-auto max-w-[700px] text-[50px] leading-[1.02] font-normal tracking-[-0.025em] text-[#141413] sm:text-[70px]">
        Press a key. Say the file.
        <br />
        <em className="italic">
          Drop it <span className="text-[#1D4ED8]">anywhere.</span>
        </em>
      </h1>

      <p className="mx-auto mt-5 max-w-[460px] text-[16.5px] leading-[1.6] text-[#57534E]">
        100% local voice, file, and Excel cell search for macOS. Zero Finder hunting, zero cloud
        uploads.
      </p>

      <div id="download" className="mt-8 flex flex-col items-center gap-3">
        <div className="flex flex-wrap items-center justify-center gap-3.5">
          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.4.0_aarch64.dmg"
            data-testid="landing-download-btn"
            className="inline-flex items-center gap-2 rounded-full bg-[#141413] px-6 py-3 text-[14.5px] font-medium text-[#FAF8F5] shadow-[0_10px_24px_rgba(20,20,19,0.14)] transition hover:bg-[#141413]/90"
          >
            <ArrowDownToLine className="h-4 w-4" />
            Download for macOS
          </a>
          <button
            type="button"
            onClick={() => onNavigate('workflows')}
            className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-5 py-3 text-[14px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.28)]"
          >
            See workflows in action <ArrowRight className="h-4 w-4" />
          </button>
        </div>
        <span className="text-[12.5px] text-[#8C877E]">
          Apple Silicon (v0.4.0) · Strictly read-only · Windows &amp; Linux installers ready
        </span>
      </div>

      <div className="mt-12">
        <OverlaySimulator />
      </div>
    </section>
  )
}
