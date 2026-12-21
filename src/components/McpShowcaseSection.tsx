import { useState } from 'react'
import { Check, Copy, ShieldCheck, Terminal, Zap } from 'lucide-react'

interface McpClientPreset {
  id: 'claude' | 'claude_code' | 'cursor' | 'windsurf' | 'antigravity'
  name: string
  modeLabel: string
  summary: string
  commandLabel: string
  snippet: string
}

const MCP_PRESETS: McpClientPreset[] = [
  {
    id: 'claude',
    name: 'Claude Desktop',
    modeLabel: '1-Click in Fi/o Command Center',
    summary: 'Lets Claude Desktop search your local PDFs, docs, and Excel rows over private stdio.',
    commandLabel: 'Config added to claude_desktop_config.json',
    snippet: JSON.stringify(
      {
        mcpServers: {
          filo: {
            command: '/Applications/Filo.app/Contents/MacOS/filo',
            args: ['--mcp'],
          },
        },
      },
      null,
      2,
    ),
  },
  {
    id: 'claude_code',
    name: 'Claude Code',
    modeLabel: '1-Click or Terminal Command',
    summary: 'Connects Claude Code directly to your local file index with zero folder copying.',
    commandLabel: 'Run once in Terminal (or 1-Click in Command Center)',
    snippet: 'claude mcp add filo -- /Applications/Filo.app/Contents/MacOS/filo --mcp',
  },
  {
    id: 'cursor',
    name: 'Cursor',
    modeLabel: '1-Click in Fi/o Command Center',
    summary: 'Gives Cursor instant read-only file lookup across specs, notes, and spreadsheets.',
    commandLabel: 'Config added to ~/.cursor/mcp.json',
    snippet: JSON.stringify(
      {
        mcpServers: {
          filo: {
            command: '/Applications/Filo.app/Contents/MacOS/filo',
            args: ['--mcp'],
          },
        },
      },
      null,
      2,
    ),
  },
  {
    id: 'windsurf',
    name: 'Windsurf',
    modeLabel: '1-Click in Fi/o Command Center',
    summary: 'Registers Fi/o in Windsurf so your assistant finds exact files on disk locally.',
    commandLabel: 'Config added to ~/.codeium/windsurf/mcp_config.json',
    snippet: JSON.stringify(
      {
        mcpServers: {
          filo: {
            command: '/Applications/Filo.app/Contents/MacOS/filo',
            args: ['--mcp'],
          },
        },
      },
      null,
      2,
    ),
  },
  {
    id: 'antigravity',
    name: 'Antigravity',
    modeLabel: '1-Click in Fi/o Command Center',
    summary: 'Wires Fi/o globally into Antigravity for private local file discovery and handle checks.',
    commandLabel: 'Config added to ~/.gemini/antigravity/mcp_config.json',
    snippet: JSON.stringify(
      {
        mcpServers: {
          filo: {
            command: '/Applications/Filo.app/Contents/MacOS/filo',
            args: ['--mcp'],
          },
        },
      },
      null,
      2,
    ),
  },
]

export function McpShowcaseSection({ compactTop = false }: { compactTop?: boolean }) {
  const [selectedId, setSelectedId] = useState<McpClientPreset['id']>('claude')
  const [copied, setCopied] = useState(false)

  const active = MCP_PRESETS.find((item) => item.id === selectedId) ?? MCP_PRESETS[0]

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(active.snippet)
      setCopied(true)
      window.setTimeout(() => setCopied(false), 1600)
    } catch {
      setCopied(false)
    }
  }

  return (
    <section
      id="mcp"
      data-testid="landing-mcp-section"
      className={
        compactTop
          ? 'mx-auto mt-14 max-w-[1220px] border-t border-[rgba(20,20,19,0.08)] pt-12 text-left'
          : 'mx-auto mt-28 max-w-[1220px] border-t border-[rgba(20,20,19,0.08)] pt-20 text-left'
      }
    >
      <div className="grid items-start gap-8 sm:gap-12 lg:grid-cols-12">
        <div className="min-w-0 lg:col-span-5">
          <h2 className="font-editorial text-[30px] leading-[1.1] font-normal tracking-[-0.02em] text-[#141413] sm:text-[44px]">
            Plug into your AI tools{' '}
            <em className="italic text-[#1D4ED8]">in one click.</em>
          </h2>
          <p className="font-narrative mt-4 text-[16px] leading-[1.65] text-[#57534E]">
            Open Fi/o Command Center, go to the MCP tab, and connect Claude Desktop, Claude Code,
            Cursor, Windsurf, or Antigravity—then verify the live connection in one click.
          </p>

          <dl className="mt-8 divide-y divide-[rgba(20,20,19,0.08)] border-t border-b border-[rgba(20,20,19,0.08)]">
            <div className="flex items-start gap-3.5 py-4">
              <Zap className="mt-0.5 h-4 w-4 shrink-0 text-[#1D4ED8]" />
              <div>
                <dt className="text-[14px] font-semibold text-[#141413]">
                  Sub-2ms local search &amp; Excel lookup
                </dt>
                <dd className="mt-0.5 text-[13.5px] leading-[1.5] text-[#57534E]">
                  Your assistant receives verified local file paths and spreadsheet cell matches
                  over local stdio.
                </dd>
              </div>
            </div>
            <div className="flex items-start gap-3.5 py-4">
              <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
              <div>
                <dt className="text-[14px] font-semibold text-[#141413]">
                  Strictly read-only · zero background network
                </dt>
                <dd className="mt-0.5 text-[13.5px] leading-[1.5] text-[#57534E]">
                  Exposes <code className="font-mono text-[12px]">search_local_files</code>,{' '}
                  <code className="font-mono text-[12px]">get_file_handle</code>,{' '}
                  <code className="font-mono text-[12px]">read_file_excerpt</code>,{' '}
                  <code className="font-mono text-[12px]">read_spreadsheet_rows</code>,{' '}
                  <code className="font-mono text-[12px]">get_document_outline</code>,{' '}
                  <code className="font-mono text-[12px]">read_files_batch</code>, and{' '}
                  <code className="font-mono text-[12px]">list_recent_files</code>. Never edits or
                  uploads files on its own.
                </dd>
              </div>
            </div>
            <div className="flex items-start gap-3.5 py-4">
              <Terminal className="mt-0.5 h-4 w-4 shrink-0 text-[#141413]" />
              <div>
                <dt className="text-[14px] font-semibold text-[#141413]">
                  Built-in Connection Self-Test
                </dt>
                <dd className="mt-0.5 text-[13.5px] leading-[1.5] text-[#57534E]">
                  Run <strong className="font-medium text-[#141413]">Test Connection</strong> inside
                  Fi/o to verify protocol handshake and real database search results immediately.
                </dd>
              </div>
            </div>
          </dl>
        </div>

        <div className="min-w-0 overflow-hidden rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white shadow-[0_20px_54px_rgba(20,20,19,0.06)] lg:col-span-7">
          <div className="flex flex-wrap items-center gap-1.5 border-b border-[rgba(20,20,19,0.07)] bg-[#F7F4EE] px-4 py-3">
            {MCP_PRESETS.map((preset) => {
              const selected = preset.id === active.id
              return (
                <button
                  key={preset.id}
                  type="button"
                  data-testid={`mcp-tab-${preset.id}`}
                  onClick={() => {
                    setSelectedId(preset.id)
                    setCopied(false)
                  }}
                  className={`rounded-full px-3.5 py-1.5 text-[12.5px] font-medium transition ${
                    selected
                      ? 'bg-[#141413] text-[#FAF8F5]'
                      : 'text-[#57534E] hover:bg-white/70 hover:text-[#141413]'
                  }`}
                >
                  {preset.name}
                </button>
              )
            })}
          </div>

          <div className="p-4 sm:p-7">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <h3 className="text-[19px] font-semibold text-[#141413]">{active.name}</h3>
              <span className="text-[12.5px] font-medium text-[#15803D]">
                {active.modeLabel}
              </span>
            </div>
            <p className="mt-1.5 text-[14px] leading-[1.6] text-[#57534E]">{active.summary}</p>

            <div className="mt-5 flex items-center justify-between gap-3">
              <span className="text-[12px] font-medium text-[#8C877E]">{active.commandLabel}</span>
              <button
                type="button"
                onClick={() => void handleCopy()}
                className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1 text-[12px] font-medium text-[#141413] transition hover:border-[rgba(20,20,19,0.28)]"
              >
                {copied ? (
                  <>
                    <Check className="h-3.5 w-3.5 text-[#15803D]" />
                    Copied
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5 text-[#57534E]" />
                    Copy
                  </>
                )}
              </button>
            </div>

            <pre className="mt-2.5 overflow-x-auto rounded-[12px] bg-[#141413] p-4 font-mono text-[12px] leading-[1.65] whitespace-pre-wrap break-all text-[#FAF8F5]">
              {active.snippet}
            </pre>

            <div className="mt-5 flex flex-wrap items-center justify-between gap-3 border-t border-[rgba(20,20,19,0.07)] pt-4 text-[12.5px] text-[#57534E]">
              <span>
                Tools: <code className="font-mono text-[#141413]">search_local_files</code> ·{' '}
                <code className="font-mono text-[#141413]">read_spreadsheet_rows</code> ·{' '}
                <code className="font-mono text-[#141413]">get_document_outline</code> ·{' '}
                <code className="font-mono text-[#141413]">read_files_batch</code> · +3 more
              </span>
              <span className="font-mono text-[11.5px] text-[#8C877E]">
                protocol 2024-11-05 · stdio
              </span>
            </div>
          </div>
        </div>
      </div>
    </section>
  )
}
