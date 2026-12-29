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
    latency: '< 2 ms exact · < 25 ms meaning',
    purpose: 'Finds files by name, Excel cell value, screenshot text, date, or plain-English topic.',
    params: 'query, mode ("hybrid" | "exact" | "semantic"), limit (1..20)',
  },
  {
    name: 'get_file_handle',
    icon: Lock,
    latency: '< 1 ms read check',
    purpose: 'Confirms the file exists cleanly on disk and returns its exact local path and size.',
    params: 'file_id',
  },
  {
    name: 'read_file_excerpt',
    icon: FileText,
    latency: '< 2 ms text read',
    purpose: 'Reads clean sections from PDFs, docs, notes, or receipt scans with source citations.',
    params: 'file_id, chunk_offset, max_chunks',
  },
  {
    name: 'read_spreadsheet_rows',
    icon: FileSpreadsheet,
    latency: '< 2 ms row range',
    purpose: 'Pulls matching sheet tabs and row values out of large Excel and CSV files.',
    params: 'file_id, filter, limit',
  },
  {
    name: 'get_document_outline',
    icon: ListTree,
    latency: '< 2 ms outline',
    purpose: 'Shows workbook sheet names + row counts or document headings before reading details.',
    params: 'file_id',
  },
  {
    name: 'read_files_batch',
    icon: Layers,
    latency: '< 3 ms multi-file',
    purpose: 'Lets your assistant compare 2 to 5 local files together in a single turn.',
    params: 'file_ids (1..5), max_chunks_per_file',
  },
  {
    name: 'list_recent_files',
    icon: Database,
    latency: '< 1 ms lookup',
    purpose: 'Lists the most recently edited files inside the folders you allowed.',
    params: 'limit, extension, folder',
  },
] as const

type FrameworkTab = 'typescript' | 'python' | 'http' | 'cli'

const FRAMEWORK_EXAMPLES: Record<
  FrameworkTab,
  { label: string; subtitle: string; filename: string; code: string }
> = {
  typescript: {
    label: 'TypeScript / Node',
    subtitle: 'Zero extra dependencies · Finds Fi/o automatically on Mac, Windows & Linux',
    filename: 'agent.ts (@filo/mcp-client)',
    code: `import { FiloMcpClient } from '@filo/mcp-client'

const filo = new FiloMcpClient({
  allowedFolders: ['~/Documents/Invoices'], // Only expose approved folders
})
await filo.connect()

const hits = await filo.searchLocalFiles('8849')
const outline = await filo.getDocumentOutline(hits.results[0].fileId)
const rows = await filo.readSpreadsheetRows(hits.results[0].fileId, { filter: '8849' })

// Drop straight into OpenAI or Anthropic tool calls:
const openAiTools = await filo.toOpenAiTools()`,
  },
  python: {
    label: 'Python (LangGraph / CrewAI)',
    subtitle: 'Pure Python stdlib · Plugs straight into CrewAI, LangGraph, LlamaIndex & OpenAI',
    filename: 'coworker.py (filo_mcp)',
    code: `from filo_mcp import FiloMcpClient

with FiloMcpClient(allowed_folders=["~/Finance"]) as filo:
    hits = filo.search_local_files("Signed Vendor Agreement")
    batch = filo.read_files_batch([h["fileId"] for h in hits["results"][:3]])

    # Export OpenAI / LiteLLM compatible tool definitions:
    tools = filo.as_openai_tools()`,
  },
  http: {
    label: 'Local Web Request (REST)',
    subtitle: 'Runs standalone or from Fi/o Settings → Advanced & Help → AI Tools (MCP) with X-Filo-Token auth',
    filename: 'POST http://127.0.0.1:3791/v1/call',
    code: `# Start standalone headless HTTP + MCP server:
/Applications/Filo.app/Contents/MacOS/filo --mcp --http 3791 --scope ~/Work

# On Windows: %LOCALAPPDATA%\\Filo\\filo.exe --mcp --http 3791 --scope C:\\Users\\You\\Work
# Set FILO_MCP_TOKEN to the Bridge Token shown in Fi/o Settings → AI Tools (MCP):
curl -s http://127.0.0.1:3791/v1/call \\
  -H "Content-Type: application/json" \\
  -H "X-Filo-Token: $FILO_MCP_TOKEN" \\
  -d '{"name":"search_local_files","arguments":{"query":"8849","mode":"exact"}}'`,
  },
  cli: {
    label: 'Command Line & Manifest',
    subtitle: 'Works identically on macOS, Windows (filo.exe), and Linux (Beta X11)',
    filename: 'Terminal / PowerShell',
    code: `# 1. Print full JSON tool list & schemas:
filo --mcp-manifest

# 2. Launch standalone stdio server limited to approved folders only:
filo --mcp --scope ~/Documents/Finance --scope ~/Downloads/Receipts

# 3. Check local health (no token needed for /health; token required for /manifest.json):
curl -s http://127.0.0.1:3791/health`,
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
    <main data-testid="mcp-page" className="mx-auto w-full max-w-[1160px] flex-1 px-4 pt-9 pb-20 sm:px-8 sm:pt-12 sm:pb-28 lg:px-10">
      <header className="mx-auto max-w-[780px] text-center">
        <h1 className="font-editorial text-[34px] leading-[1.08] font-normal tracking-[-0.024em] text-[#141413] sm:text-[48px] md:text-[56px]">
          Give your AI tools{' '}
          <em className="italic text-[#1D4ED8]">instant local file memory.</em>
        </h1>

        <p className="font-narrative mx-auto mt-4 max-w-[620px] text-[15.5px] leading-[1.6] text-[#57534E] sm:mt-5 sm:text-[16.5px]">
          Let Claude, Cursor, or your own AI assistants find the exact PDF, receipt, or spreadsheet
          row sitting on your computer—privately, in milliseconds, without uploading your folders to
          the cloud.
        </p>

        <div className="mt-7 flex flex-col items-stretch justify-center gap-2.5 sm:mt-8 sm:flex-row sm:flex-wrap sm:items-center sm:gap-3">
          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.5.0_aarch64.dmg"
            className="inline-flex items-center justify-center gap-2 rounded-full bg-[#1D4ED8] px-6 py-2.5 text-[14px] font-medium text-white shadow-[0_10px_24px_rgba(29,78,216,0.22)] transition hover:bg-[#1E40AF]"
          >
            <ArrowDownToLine className="h-4 w-4" />
            Download Fi/o with Local MCP
          </a>
          <a
            href="/downloads/Filo_MCP_SDK_Bundle_v0.5.0.zip"
            download="Filo_MCP_SDK_Bundle_v0.5.0.zip"
            data-testid="mcp-download-sdk-btn"
            className="inline-flex items-center justify-center gap-2 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-5 py-2.5 text-[14px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
          >
            <ArrowDownToLine className="h-3.5 w-3.5 text-[#1D4ED8]" />
            Download TS + Python SDKs (.zip)
          </a>
          <button
            type="button"
            onClick={() => onNavigate('help')}
            className="inline-flex items-center justify-center gap-2 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-5 py-2.5 text-[14px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.3)]"
          >
            Setup Help
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Novice-Friendly Visual 3-Step Walkthrough */}
      <section className="mt-10 rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-5 shadow-[0_18px_48px_rgba(20,20,19,0.04)] sm:mt-14 sm:rounded-[22px] sm:p-9">
        <div className="grid items-center gap-8 sm:gap-10 lg:grid-cols-12">
          <div className="min-w-0 space-y-5 lg:col-span-5">
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              Easy 3-Step Setup
            </p>
            <h2 className="font-editorial text-[32px] leading-[1.1] font-normal text-[#141413]">
              Three clicks—no config editing needed.
            </h2>
            <ol className="space-y-3.5 text-[14px] leading-[1.55] text-[#57534E]">
              <li className="flex gap-3">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#141413] text-[12px] font-semibold text-white">
                  1
                </span>
                <span>
                  Open <strong>Fi/o Settings → Advanced &amp; Help → AI Tools (MCP)</strong> from the
                  top menu bar icon.
                </span>
              </li>
              <li className="flex gap-3">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#141413] text-[12px] font-semibold text-white">
                  2
                </span>
                <span>
                  Click <strong>Add to Claude Desktop</strong>, <strong>Cursor</strong>,{' '}
                  <strong>Claude Code</strong>, or <strong>Antigravity</strong>—Fi/o connects
                  everything automatically without touching other settings.
                </span>
              </li>
              <li className="flex gap-3">
                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#1D4ED8] text-[12px] font-semibold text-white">
                  3
                </span>
                <span>
                  Click <strong>Test Connection</strong> to confirm live answers right away, or turn
                  on local HTTP access for custom scripts.
                </span>
              </li>
            </ol>
          </div>

          <div className="min-w-0 lg:col-span-7">
            <div className="overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-3">
              <img
                src="/images/guide-mcp-center.png"
                alt="Fi/o Settings MCP panel showing 1-click connectors and live test controls"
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
              For Builders &amp; Custom Workflows
            </p>
            <h2 className="font-editorial mt-2 text-[32px] leading-[1.1] font-normal tracking-[-0.02em] text-[#141413]">
              Use Fi/o inside your own AI scripts
            </h2>
          </div>
          <a
            href="/downloads/Filo_MCP_SDK_Bundle_v0.5.0.zip"
            download="Filo_MCP_SDK_Bundle_v0.5.0.zip"
            className="text-[13px] font-medium text-[#1D4ED8] hover:underline"
          >
            Download TS + Python SDKs (.zip) →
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

          <div className="p-4 sm:p-7">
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
            {(fwTab === 'typescript' || fwTab === 'python') && (
              <p className="mt-3 text-[12.5px] text-[#57534E]">
                Unzip{' '}
                <code className="font-mono text-[12px]">Filo_MCP_SDK_Bundle_v0.5.0.zip</code> and
                install locally with{' '}
                <code className="font-mono text-[12px]">
                  {fwTab === 'typescript'
                    ? 'npm install ./filo-mcp-ts'
                    : 'pip install ./filo-mcp-py'}
                </code>{' '}
                (zero external runtime dependencies).
              </p>
            )}
          </div>
        </div>
      </section>

      {/* 7 Golden-Standard Tools */}
      <section className="mt-20 border-t border-[rgba(20,20,19,0.08)] pt-16">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="text-[12px] font-semibold uppercase tracking-[0.12em] text-[#1D4ED8]">
              Built-In Tools
            </p>
            <h2 className="font-editorial mt-2 text-[32px] leading-[1.1] font-normal tracking-[-0.02em] text-[#141413]">
              Seven read-only tools with source citations &amp; folder limits
            </h2>
          </div>
          <span className="inline-flex items-center gap-1.5 rounded-full border border-[#15803D]/25 bg-[#F0FDF4] px-3 py-1 text-[12px] font-medium text-[#15803D]">
            <CheckCircle2 className="h-3.5 w-3.5" />
            Every access logged locally · Zero edits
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
              <ShieldCheck className="h-3.5 w-3.5" /> For Teams &amp; AI Builders
            </p>
            <h2 className="font-editorial mt-1.5 text-[28px] leading-[1.15] font-normal text-[#141413]">
              Make Fi/o your team’s private file &amp; spreadsheet memory layer
            </h2>
            <p className="mt-2 text-[14.5px] leading-[1.6] text-[#57534E]">
              Free forever for individual users. Teams and AI agent builders get folder-restricted
              access rules, compliance read logs, and cross-platform SDK helpers with zero files
              leaving user computers.
            </p>
          </div>
          <a
            href={DMG_DOWNLOAD_PATH}
            download="Filo_0.5.0_aarch64.dmg"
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
