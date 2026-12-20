import { Check, ShieldCheck, Terminal } from 'lucide-react'

const MCP_INTEGRATIONS = [
  { name: 'Claude Desktop', desc: 'Query indexed PDFs & Excel cells straight from Claude chats.' },
  { name: 'Cursor', desc: 'Fetch verified read-only local paths with sub-2ms lookups.' },
  { name: 'Windsurf', desc: 'One-click stdio setup inside Fi/o Command Center.' },
]

export default function DevelopersPage() {
  return (
    <section className="mx-auto max-w-[920px] px-6 pt-10 pb-20">
      <div className="mb-12 text-center">
        <h1 className="font-editorial text-[40px] leading-[1.08] font-normal tracking-[-0.025em] text-[#141413] sm:text-[54px]">
          Offline privacy meets <em className="italic text-[#1D4ED8]">deterministic MCP.</em>
        </h1>
        <p className="mx-auto mt-3 max-w-[490px] text-[15.5px] text-[#57534E]">
          Connect Claude, Cursor, or Windsurf in one click from Command Center → MCP.
        </p>
      </div>

      <div className="grid gap-6 md:grid-cols-2">
        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-6">
          <ShieldCheck className="h-5 w-5 text-[#15803D]" />
          <h2 className="mt-3 text-[18px] font-medium">Read-only &amp; offline guarantee</h2>
          <p className="mt-2 text-[14px] leading-[1.6] text-[#57534E]">
            Every parser opens documents strictly read-only (
            <code className="font-mono text-[12.5px] text-[#141413]">File::open</code>), caps
            spreadsheets at 50,000 rows, and evaluates search, embeddings, and voice locally on
            your Mac.
          </p>
          <div className="mt-5 divide-y divide-[rgba(20,20,19,0.07)] border-t border-[rgba(20,20,19,0.07)] text-[13.5px]">
            <div className="flex justify-between py-2.5">
              <span className="text-[#57534E]">Exact &amp; Excel lookup</span>
              <span className="font-mono text-[#141413]">&lt; 2ms</span>
            </div>
            <div className="flex justify-between py-2.5">
              <span className="text-[#57534E]">Idle footprint</span>
              <span className="font-mono text-[#141413]">&lt; 50 MB</span>
            </div>
            <div className="flex justify-between py-2.5">
              <span className="text-[#57534E]">App updates</span>
              <span className="font-mono text-[#141413]">Tauri Signed Updater</span>
            </div>
          </div>
        </div>

        <div className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-[#141413] p-6 text-[#FAF8F5]">
          <Terminal className="h-5 w-5 text-[#1D4ED8]" />
          <h2 className="mt-3 text-[18px] font-medium">Claude Desktop / Cursor MCP</h2>
          <p className="mt-1.5 text-[13.5px] leading-[1.55] text-[#FAF8F5]/70">
            1-click setup inside Fi/o Command Center, or wire{' '}
            <code className="font-mono text-[12px] text-[#FAF8F5]">filo --mcp</code> over stdio
            manually.
          </p>
          <div className="mt-4 divide-y divide-white/10 rounded-[12px] border border-white/10 bg-white/5">
            {MCP_INTEGRATIONS.map((item) => (
              <div key={item.name} className="flex items-center justify-between gap-3 px-3.5 py-2.5">
                <div className="min-w-0">
                  <div className="text-[13px] font-medium text-[#FAF8F5]">{item.name}</div>
                  <div className="truncate text-[11.5px] text-[#FAF8F5]/55">{item.desc}</div>
                </div>
                <span className="inline-flex shrink-0 items-center gap-1 rounded-[8px] border border-white/15 bg-white/10 px-2.5 py-1 text-[11px] font-medium text-[#FAF8F5]">
                  <Check className="h-3 w-3 text-[#1D4ED8]" /> 1-Click
                </span>
              </div>
            ))}
          </div>
          <pre className="mt-4 overflow-x-auto rounded-[10px] bg-black/30 p-3 font-mono text-[11px] text-[#E7E3DC]">
            {JSON.stringify(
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
            )}
          </pre>
        </div>
      </div>
    </section>
  )
}
