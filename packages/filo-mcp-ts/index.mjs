import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Resolve the local Filo executable across macOS, Windows, and Linux.
 */
export function resolveFiloBinary(explicitPath) {
  if (explicitPath && fs.existsSync(explicitPath)) return explicitPath
  if (process.env.FILO_BIN && fs.existsSync(process.env.FILO_BIN)) return process.env.FILO_BIN

  const platform = process.platform
  const home = os.homedir()
  const candidates =
    platform === 'darwin'
      ? ['/Applications/Filo.app/Contents/MacOS/filo', path.join(home, 'Applications/Filo.app/Contents/MacOS/filo')]
      : platform === 'win32'
        ? [
            path.join(process.env.LOCALAPPDATA || path.join(home, 'AppData/Local'), 'Filo/filo.exe'),
            'C:\\Program Files\\Filo\\filo.exe',
          ]
        : ['/usr/bin/filo', '/usr/local/bin/filo', path.join(home, '.local/bin/filo')]

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate
  }
  return 'filo'
}

/**
 * Zero-dependency MCP client for Fi/o supporting either `stdio` subprocess or localhost REST/MCP HTTP.
 */
export class FiloMcpClient {
  constructor(options = {}) {
    this.transport = options.transport || 'stdio'
    this.binaryPath = options.binaryPath || resolveFiloBinary()
    this.httpUrl = (options.httpUrl || 'http://127.0.0.1:3791').replace(/\/+$/, '')
    this.token = options.token || process.env.FILO_MCP_TOKEN || ''
    this.allowedFolders = Array.isArray(options.allowedFolders) ? options.allowedFolders : []
    this._proc = null
    this._reqId = 1
    this._pending = new Map()
    this._buffer = ''
    this._stderr = ''
  }

  _rejectAllPending(reason) {
    for (const [id, pending] of this._pending.entries()) {
      this._pending.delete(id)
      pending.reject(reason)
    }
  }

  _httpHeaders(extra = {}) {
    const headers = { ...extra }
    if (this.token) headers['X-Filo-Token'] = this.token
    return headers
  }

  async connect() {
    if (this.transport === 'http') {
      const res = await fetch(`${this.httpUrl}/health`)
      if (!res.ok) throw new Error(`Fi/o HTTP bridge unreachable at ${this.httpUrl}`)
      return res.json()
    }

    const args = ['--mcp']
    for (const folder of this.allowedFolders) {
      args.push('--scope', folder)
    }

    this._proc = spawn(this.binaryPath, args, { stdio: ['pipe', 'pipe', 'pipe'] })
    this._proc.on('error', (err) => {
      this._proc = null
      this._rejectAllPending(new Error(`Failed to spawn Filo MCP binary (${this.binaryPath}): ${err.message}`))
    })
    this._proc.on('exit', (code, signal) => {
      this._proc = null
      if (this._pending.size > 0) {
        const tail = this._stderr.trim()
        const detail = tail ? ` — ${tail.slice(-300)}` : ''
        this._rejectAllPending(
          new Error(`Filo MCP exited unexpectedly (code=${code ?? 'null'}, signal=${signal ?? 'null'})${detail}`),
        )
      }
    })
    this._proc.stderr.setEncoding('utf8')
    this._proc.stderr.on('data', (chunk) => {
      this._stderr = (this._stderr + chunk).slice(-2048)
    })
    this._proc.stdout.setEncoding('utf8')
    this._proc.stdout.on('data', (chunk) => {
      this._buffer += chunk
      const lines = this._buffer.split('\n')
      this._buffer = lines.pop() ?? ''
      for (const line of lines) {
        if (!line.trim()) continue
        try {
          const msg = JSON.parse(line)
          const pending = this._pending.get(msg.id)
          if (pending) {
            this._pending.delete(msg.id)
            if (msg.error) pending.reject(new Error(msg.error.message || 'MCP error'))
            else pending.resolve(msg.result)
          }
        } catch {
          // ignore non-JSON debug lines
        }
      }
    })

    return this.request('initialize', {})
  }

  async request(method, params = {}) {
    if (this.transport === 'http') {
      const headers = this._httpHeaders({ 'Content-Type': 'application/json' })
      const res = await fetch(`${this.httpUrl}/mcp`, {
        method: 'POST',
        headers,
        body: JSON.stringify({ jsonrpc: '2.0', id: this._reqId++, method, params }),
      })
      if (!res.ok) {
        const msg = await res.text().catch(() => res.statusText)
        throw new Error(`Fi/o MCP HTTP ${res.status}: ${msg}`)
      }
      const payload = await res.json()
      if (payload.error) throw new Error(payload.error.message)
      return payload.result
    }

    if (!this._proc) await this.connect()
    const id = this._reqId++
    return new Promise((resolve, reject) => {
      this._pending.set(id, { resolve, reject })
      this._proc.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`)
    })
  }

  async callTool(name, args = {}) {
    if (this.transport === 'http') {
      const res = await fetch(`${this.httpUrl}/v1/call`, {
        method: 'POST',
        headers: this._httpHeaders({ 'Content-Type': 'application/json' }),
        body: JSON.stringify({ name, arguments: args }),
      })
      if (!res.ok) {
        const msg = await res.text().catch(() => res.statusText)
        throw new Error(`Fi/o MCP HTTP ${res.status}: ${msg}`)
      }
      const payload = await res.json()
      if (payload.error) throw new Error(payload.error.message)
      return payload.result?.structuredContent ?? payload.result
    }
    const res = await this.request('tools/call', { name, arguments: args })
    return res?.structuredContent ?? res
  }

  searchLocalFiles(query, { mode = 'hybrid', limit = 5 } = {}) {
    return this.callTool('search_local_files', { query, mode, limit })
  }

  getFileHandle(fileId) {
    return this.callTool('get_file_handle', { file_id: fileId })
  }

  readFileExcerpt(fileId, { chunkOffset = 0, maxChunks = 3 } = {}) {
    return this.callTool('read_file_excerpt', {
      file_id: fileId,
      chunk_offset: chunkOffset,
      max_chunks: maxChunks,
    })
  }

  readSpreadsheetRows(fileId, { filter, limit = 15 } = {}) {
    return this.callTool('read_spreadsheet_rows', { file_id: fileId, filter, limit })
  }

  getDocumentOutline(fileId) {
    return this.callTool('get_document_outline', { file_id: fileId })
  }

  readFilesBatch(fileIds, maxChunksPerFile = 2) {
    return this.callTool('read_files_batch', {
      file_ids: fileIds,
      max_chunks_per_file: maxChunksPerFile,
    })
  }

  listRecentFiles({ limit = 10, extension, folder } = {}) {
    return this.callTool('list_recent_files', { limit, extension, folder })
  }

  /** Export tool schemas compatible with OpenAI Responses / Chat Completions function calling. */
  async toOpenAiTools() {
    const { tools } = await this.request('tools/list', {})
    return (tools || []).map((t) => ({
      type: 'function',
      function: {
        name: t.name,
        description: t.description,
        parameters: t.inputSchema,
      },
    }))
  }

  /** Export tool schemas compatible with Anthropic Messages API tools. */
  async toAnthropicTools() {
    const { tools } = await this.request('tools/list', {})
    return (tools || []).map((t) => ({
      name: t.name,
      description: t.description,
      input_schema: t.inputSchema,
    }))
  }

  close() {
    if (this._proc) {
      this._proc.kill()
      this._proc = null
    }
  }
}
