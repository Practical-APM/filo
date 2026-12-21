import { useState } from 'react'
import {
  ArrowDownToLine,
  ArrowRight,
  Check,
  CheckCircle2,
  Copy,
  Database,
  FileSpreadsheet,
  FileText,
  FolderSearch,
  Layers,
  ListTree,
  Lock,
  ShieldCheck,
  Terminal,
} from 'lucide-react'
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
    purpose: 'Hybrid exact + spreadsheet cell + OCR + semantic search with verified source citations.',
    params: 'query, mode ("hybrid" | "exact" | "semantic"), limit (1..20)',
  },
  {
    name: 'get_file_handle',
    icon: Lock,
    latency: '< 1 ms read check',
    purpose: 'Verifies File::open readability and returns canonical path, extension, and byte size.',
    params: 'file_id',
  },
  {
    name: 'read_file_excerpt',
    icon: FileText,
    latency: '< 2 ms SQLite read',
    purpose: 'Reads token-bounded chunks from PDFs, DOCX, Markdown, or OCR receipts with chunk citations.',
    params: 'file_id, chunk_offset, max_chunks',
  },
  {
    name: 'read_spreadsheet_rows',
    icon: FileSpreadsheet,
    latency: '< 2 ms row range',
    purpose: 'Fetches matching sheet tabs, rows, and cells inside large Excel/CSV files with row provenance.',
    params: 'file_id, filter, limit',
  },
  {
    name: 'get_document_outline',
    icon: ListTree,
    latency: '< 2 ms structure scan',
    purpose: 'Returns Excel sheet names + row counts or PDF/Doc chunk headings & count in one fast call.',
    params: 'file_id',
  },
  {
    name: 'read_files_batch',
    icon: Layers,
    latency: '< 3 ms multi-file',
    purpose: 'Cross-check 2 to 5 files together in a single turn with grounded excerpts & spreadsheet rows.',
    params: 'file_ids (1..5), max_chunks_per_file',
  },
  {
    name: 'list_recent_files',
    icon: Database,
    latency: '< 1 ms index query',
    purpose: 'Lists recently edited indexed files filtered cleanly by extension or allowed folder scope.',
    params: 'limit, extension, folder',
  },
] as const

type FrameworkTab = 'typescript' | 'python' | 'http' | 'cli'

const FRAMEWORK_EXAMPLES: Record<
  FrameworkTab,
  { label: string; subtitle: string; filename: string; code: string }
> = {
  typescript: {
    label: 'TypeScript / Node SDK',
    subtitle: 'Zero dependencies · Auto-discovers macOS, Windows & Linux binaries + OpenAI/Anthropic schemas',
    filename: 'agent.ts (@filo/mcp-client)',
    code: `import { FiloMcpClient } from '@filo/mcp-client'

const filo = new FiloMcpClient({
  allowedFolders: ['~/Documents/Invoices'], // Least-privilege scope
})
await filo.connect()

const hits = await filo.searchLocalFiles('8849')
const outline = await filo.getDocumentOutline(hits.results[0].fileId)
const rows = await filo.readSpreadsheetRows(hits.results[0].fileId, { filter: '8849' })

// Pass directly into OpenAI or Anthropic tool calls:
const openAiTools = await filo.toOpenAiTools()`,
  },
  python: {
    label: 'Python (LangGraph / CrewAI)',
    subtitle: 'Pure stdlib · Works with CrewAI, LangGraph, LlamaIndex & OpenAI Agents locally',
    filename: 'coworker.py (filo_mcp)',
    code: `from filo_mcp import FiloMcpClient

with FiloMcpClient(allowed_folders=["~/Finance"]) as filo:
    hits = filo.search_local_files("Signed Vendor Agreement")
    batch = filo.read_files_batch([h["fileId"] for h in hits["results"][:3]])

    # Export OpenAI / LiteLLM compatible function specs:
    tools = filo.as_openai_tools()`,
  },
  http: {
    label: 'HTTP / REST / n8n / Curl',
    subtitle: 'Runs standalone (`filo --mcp --http 3791`) or inside Fi/o Command Center on 127.0.0.1',
    filename: 'POST http://127.0.0.1:3791/v1/call',
    code: `# Start standalone headless HTTP + MCP server:
/Applications/Filo.app/Contents/MacOS/filo --mcp --http 3791 --scope ~/Work

# Call any of the 7 tools over plain HTTP JSON from any workflow:
curl -s http://127.0.0.1:3791/v1/call \\
  -H "Content-Type: application/json" \\
  -d '{"name":"search_local_files","arguments":{"query":"8849","mode":"exact"}}'`,
  },
  cli: {
    label: 'Standalone CLI & Manifest',
    subtitle: 'Drop-in stdio & JSON schema inspection for custom agent runners',
    filename: 'Shell',
    code: `# 1. Print machine-readable JSON manifest for all 7 tools:
filo --mcp-manifest

# 2. Launch standalone stdio MCP server scoped to Finance only:
filo --mcp --scope ~/Documents/Finance --scope ~/Downloads/Receipts

# 3. Inspect health & capabilities over localhost:
curl -s http://127.0.0.1:3791/manifest.json`,
  },
}

export default function McpPage({ onNavigate }: McpPageProps) {
  const [fwTab, setFwTab] = useState<FrameworkTab>('typescript')
  const [copiedCode, setCopiedCode] = useState(false)
  const activeFw = FRAMEWORK_EXAMPLES[fwTab]

  const copyFw = async () => {
    try {
      await navigator.clipboard.writeText(activeFw.code)
      setCopiedCode(true)
      window.setTimeout(() => setCopiedCode(false), 1500)
    } catch {
      setCopiedCode(false)
    }
  }

  return (
    <main data-testid="mcp-page" className="mx-auto w-full max-w-[1160px] flex-1 px-6 pb-28 pt-12 sm:px-10">
      <header className="mx-auto max-w-[790px] text-center">
        <div className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.09)] bg-white px-3.5 py-1 text-[12px] font-medium text-[#57534E]">
          <Terminal className="h-3.5 w-3.5 text-[#1D4ED8]" />
          <span>Standalone Local MCP · Stdio &amp; Localhost REST · Zero Cloud Uploads</span>
        </div>

        <h1 className="font-editorial mt-5 text-[42px] leading-[1.06] font-normal tracking-[-0.024em] text-[#141413] sm:text-[56px]">
          Give every AI coworker{' '}
          <em className="italic text-[#1D4ED8]">instant local file memory.</em>
        </h1>

        <p className="font-narrative mx-auto mt-5 max-w-[650px] text-[16.5px] leading-[1.6] text-[#57534E]">
          Connect Claude Desktop, Cursor, Windsurf, or your own custom Python/TypeScript agents
          directly to indexed PDFs, receipts, and 50,000-row spreadsheets—100% locally in under
          25 ms with built-in folder scoping and read audit logs.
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
          <a
            href="/downloads/Filo_MCP_SDK_Bundle_v0.3.0.zip"
            download="Filo_MCP_SDK_Bundle_v0.3.0.zip"
            data-testid="mcp-download-sdk-btn"
            className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-5 py-2.5 text-[14px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
          >
            <ArrowDownToLine className="h-3.5 w-3.5 text-[#1D4ED8]" />
            Download TS + Python SDKs (.zip)
          </a>
          <button
            type="button"
            onClick={() => onNavigate('help')}
            className="inline-flex items-center gap-2 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-5 py-2.5 text-[14px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
          >
            OS Setup Guide
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Novice-Friendly Visual 3-Step Walkthrough */}
      <section className="mt-16 rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-white p-7 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:p-9">
        <div className="grid items-center gap-10 lg:grid-cols-12">
          <div className="space-y-5 lg:col-span-5">
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              Novice-Friendly Walkthrough
            </p>
            <h2 className="font-editorial text-[32px] leading-[1.1] font-normal text-[#141413]">
              Three clicks—no JSON editing needed.
            </h2>
            <ol className="space-y-3.5 text-[14px] leading-[1.55] text-[#57534E]">
              <li className="flex gap-3">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#141413] text-[12px] font-semibold text-white">
                  1
                </span>
                <span>
                  Open <strong>Fi/o Command Center → MCP</strong> from your menu bar tray.
                </span>
              </li>
              <li className="flex gap-3">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#141413] text-[12px] font-semibold text-white">
                  2
                </span>
                <span>
                  Click <strong>Add to Claude Desktop</strong>, <strong>Cursor</strong>,{' '}
                  <strong>Claude Code</strong>, or <strong>Antigravity</strong>—Fi/o merges your
                  config cleanly without breaking existing servers.
                </span>
              </li>
              <li className="flex gap-3">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#1D4ED8] text-[12px] font-semibold text-white">
                  3
                </span>
                <span>
                  Click <strong>Test Connection</strong> to verify all 7 tools respond live over
                  stdio, or turn on <strong>Localhost HTTP</strong> for custom agents &amp; browser
                  uploads.
                </span>
              </li>
            </ol>
          </div>

          <div className="lg:col-span-7">
            <div className="overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-3">
              <img
                src="/images/guide-mcp-center.png"
                alt="Fi/o Command Center MCP tab showing 1-click connectors, localhost HTTP toggle, and MCP audit log"
                className="w-full rounded-[10px] border border-[rgba(20,20,19,0.07)]"
              />
            </div>
          </div>
        </div>
      </section>

      <McpShowcaseSection compactTop />

      {/* Integrate With Any Custom Agentic Framework */}
      <section className="mt-20 border-t border-[rgba(20,20,19,0.08)] pt-16">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              Standalone &amp; Custom Agent SDKs
            </p>
            <h2 className="font-editorial mt-2 text-[32px] leading-[1.1] font-normal tracking-[-0.02em] text-[#141413]">
              Drop Fi/o into LangGraph, CrewAI, or custom agents
            </h2>
          </div>
          <a
            href="/downloads/Filo_MCP_SDK_Bundle_v0.3.0.zip"
            download="Filo_MCP_SDK_Bundle_v0.3.0.zip"
            className="text-[13px] font-medium text-[#1D4ED8] hover:underline"
          >
            Download @filo/mcp-client + filo_mcp (.zip) →
          </a>
        </div>

        <div className="mt-6 overflow-hidden rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white shadow-[0_16px_42px_rgba(20,20,19,0.04)]">
          <div className="flex flex-wrap items-center gap-1.5 border-b border-[rgba(20,20,19,0.07)] bg-[#F7F4EE] px-4 py-3">
            {(Object.keys(FRAMEWORK_EXAMPLES) as FrameworkTab[]).map((tab) => {
              const selected = fwTab === tab
              return (
                <button
                  key={tab}
                  type="button"
                  data-testid={`mcp-fw-tab-${tab}`}
                  onClick={() => {
                    setFwTab(tab)
                    setCopiedCode(false)
                  }}
                  className={`rounded-full px-3.5 py-1.5 text-[12.5px] font-medium transition ${
                    selected
                      ? 'bg-[#141413] text-[#FAF8F5]'
                      : 'text-[#57534E] hover:bg-white hover:text-[#141413]'
                  }`}
                >
                  {FRAMEWORK_EXAMPLES[tab].label}
                </button>
              )
            })}
          </div>

          <div className="p-6 sm:p-7">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-[17px] font-semibold text-[#141413]">{activeFw.filename}</h3>
                <p className="mt-0.5 text-[13.5px] text-[#57534E]">{activeFw.subtitle}</p>
              </div>
              <button
                type="button"
                onClick={() => void copyFw()}
                className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1 text-[12px] font-medium text-[#141413] hover:border-[rgba(20,20,19,0.28)]"
              >
                {copiedCode ? (
                  <>
                    <Check className="h-3.5 w-3.5 text-[#15803D]" /> Copied
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5 text-[#57534E]" /> Copy
                  </>
                )}
              </button>
            </div>
            <pre className="mt-4 overflow-x-auto rounded-[12px] bg-[#141413] p-4 font-mono text-[12.5px] leading-[1.65] text-[#FAF8F5]">
              {activeFw.code}
            </pre>
          </div>
        </div>
      </section>

      {/* 7 Golden-Standard Tools */}
      <section className="mt-20 border-t border-[rgba(20,20,19,0.08)] pt-16">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              Coworker Capabilities (v0.3 Golden Standard)
            </p>
            <h2 className="font-editorial mt-2 text-[32px] leading-[1.1] font-normal tracking-[-0.02em] text-[#141413]">
              Seven read-only tools with provenance citations &amp; folder scoping
            </h2>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-full border border-[#15803D]/25 bg-[#F0FDF4] px-3 py-1 text-[12px] font-medium text-[#15803D]">
            <CheckCircle2 className="h-3.5 w-3.5" />
            Supports resources/list, filo://file/… &amp; JSONL Audit Logs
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
            <p className="flex items-center gap-1.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              <ShieldCheck className="h-3.5 w-3.5" /> For Teams &amp; Coworker Startups
            </p>
            <h2 className="font-editorial mt-1.5 text-[28px] leading-[1.15] font-normal text-[#141413]">
              Make Fi/o your team’s private file &amp; spreadsheet memory layer
            </h2>
            <p className="mt-2 text-[14.5px] leading-[1.6] text-[#57534E]">
              Free forever for solo developers (<code className="font-mono text-[12.5px]">filo --mcp</code>).
              Teams &amp; OEM partners unlock least-privilege scoped folder policies, SIEM-ready MCP
              audit trails, and cross-platform SDK distribution—zero cloud egress.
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
