import { ArrowDownToLine, ArrowRight, CheckCircle2, Database, FileSpreadsheet, FileText, FolderSearch, Lock, Terminal } from 'lucide-react'
import { McpShowcaseSection } from '../components/McpShowcaseSection'
import { DMG_DOWNLOAD_PATH, type LandingRoute } from '../components/SiteHeader'

interface McpPageProps {
  onNavigate: (route: LandingRoute, hash?: string) => void
}

const MCP_TOOLS = [
  {
    name: 'search_local_files',
    icon: FolderSearch,
    latency: '< 2 ms exact · < 25 ms hybrid',
    purpose: 'Hybrid exact + spreadsheet cell + OCR + semantic vector search across indexed folders.',
    params: 'query, mode ("hybrid" | "exact" | "semantic"), limit (1..20)',
  },
  {
    name: 'get_file_handle',
    icon: Lock,
    latency: '< 1 ms read check',
    purpose: 'Verifies File::open readability and returns canonical path, extension, and size.',
    params: 'file_id',
  },
  {
    name: 'read_file_excerpt',
    icon: FileText,
    latency: '< 2 ms SQLite read',
    purpose: 'Reads clean token-bounded text chunks from PDFs, docs, or OCR receipts without reading raw binaries.',
    params: 'file_id, chunk_offset, max_chunks',
  },
  {
    name: 'read_spreadsheet_rows',
    icon: FileSpreadsheet,
    latency: '< 2 ms row range',
    purpose: 'Fetches structured rows by sheet name and row range inside large Excel/CSV files.',
    params: 'file_id, filter, limit',
  },
  {
    name: 'list_recent_files',
    icon: Database,
    latency: '< 1 ms index query',
    purpose: 'Lists recently modified files, optionally filtered by extension (e.g. xlsx, pdf, md).',
    params: 'limit, extension, folder',
  },
] as const

export default function McpPage({ onNavigate }: McpPageProps) {
  return (
    <main data-testid="mcp-page" className="mx-auto w-full max-w-[1160px] flex-1 px-6 pb-28 pt-12 sm:px-10">
      <header className="mx-auto max-w-[780px] text-center">
        <div className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.09)] bg-white px-3.5 py-1 text-[12px] font-medium text-[#57534E]">
          <Terminal className="h-3.5 w-3.5 text-[#1D4ED8]" />
          <span>Local Model Context Protocol · Zero Cloud Uploads</span>
        </div>

        <h1 className="font-editorial mt-5 text-[42px] leading-[1.06] font-normal tracking-[-0.024em] text-[#141413] sm:text-[56px]">
          Give every AI coworker{' '}
          <em className="italic text-[#1D4ED8]">instant local file memory.</em>
        </h1>

        <p className="font-narrative mx-auto mt-5 max-w-[630px] text-[16.5px] leading-[1.6] text-[#57534E]">
          Agents are smart, until they need the right contract, spreadsheet row, or scanned invoice
          sitting on your laptop. Fi/o exposes a strictly read-only MCP server over local stdio so
          your AI tools find and read local context in milliseconds without touching the cloud.
        </p>

        <div className="mt-8 flex flex-wrap items-center justify-center gap-3">
          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.2.0_aarch64.dmg"
            className="inline-flex items-center gap-2 rounded-full bg-[#1D4ED8] px-6 py-2.5 text-[14px] font-medium text-white shadow-[0_10px_24px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF]"
          >
            <ArrowDownToLine className="h-4 w-4" />
            Download Fi/o with Local MCP
          </a>
          <button
            type="button"
            onClick={() => onNavigate('performance')}
            className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-5 py-2.5 text-[14px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
          >
            View Latency Benchmarks
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      <McpShowcaseSection compactTop />

      <section className="mt-20 border-t border-[rgba(20,20,19,0.08)] pt-16">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              Coworker Capabilities
            </p>
            <h2 className="font-editorial mt-2 text-[32px] leading-[1.1] font-normal tracking-[-0.02em] text-[#141413]">
              Five strictly read-only tools &amp; live resource URIs
            </h2>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-full border border-[#15803D]/25 bg-[#F0FDF4] px-3 py-1 text-[12px] font-medium text-[#15803D]">
            <CheckCircle2 className="h-3.5 w-3.5" />
            Supports resources/list &amp; filo://file/… URIs
          </span>
        </div>

        <div className="mt-8 grid gap-4 md:grid-cols-2 lg:grid-cols-3">
          {MCP_TOOLS.map((tool) => {
            const Icon = tool.icon
            return (
              <div
                key={tool.name}
                data-testid={`mcp-tool-card-${tool.name}`}
                className="flex flex-col justify-between rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-5 shadow-[0_8px_24px_rgba(20,20,19,0.03)]"
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex h-8 w-8 items-center justify-center rounded-[10px] bg-[#FAF8F5] text-[#141413]">
                      <Icon className="h-4 w-4 text-[#1D4ED8]" />
                    </span>
                    <span className="font-mono text-[11px] text-[#15803D]">{tool.latency}</span>
                  </div>
                  <h3 className="mt-3.5 font-mono text-[14px] font-semibold text-[#141413]">
                    {tool.name}
                  </h3>
                  <p className="mt-1.5 text-[13.5px] leading-[1.55] text-[#57534E]">
                    {tool.purpose}
                  </p>
                </div>
                <div className="mt-4 border-t border-[rgba(20,20,19,0.06)] pt-3 font-mono text-[11.5px] text-[#78716C]">
                  Args: {tool.params}
                </div>
              </div>
            )
          })}
        </div>
      </section>

      <section className="mt-14 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-[#F4F0E8] p-7 sm:p-9">
        <div className="flex flex-wrap items-center justify-between gap-6">
          <div className="max-w-[680px]">
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              For Agent &amp; Coworker Builders
            </p>
            <h2 className="font-editorial mt-1.5 text-[28px] leading-[1.15] font-normal text-[#141413]">
              Make Fi/o your team’s local file &amp; spreadsheet memory layer
            </h2>
            <p className="mt-2 text-[14.5px] leading-[1.6] text-[#57534E]">
              Free forever for solo developers over stdio (`filo --mcp`). Teams and coworker
              startups unlock per-client scoped folder policies, compliance read audit trails, and
              cross-platform OEM SDK distribution—with zero file bytes leaving user laptops.
            </p>
          </div>
          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.2.0_aarch64.dmg"
            className="inline-flex shrink-0 items-center gap-2 rounded-full bg-[#141413] px-5 py-2.5 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#292826]"
          >
            <ArrowDownToLine className="h-4 w-4" />
            Download &amp; Test Live MCP
          </a>
        </div>
      </section>
    </main>
  )
}
