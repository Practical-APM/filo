export function resolveFiloBinary(explicitPath?: string): string

export interface FiloClientOptions {
  transport?: 'stdio' | 'http'
  binaryPath?: string
  httpUrl?: string
  token?: string
  allowedFolders?: string[]
}

export class FiloMcpClient {
  constructor(options?: FiloClientOptions)
  connect(): Promise<unknown>
  request<T = unknown>(method: string, params?: Record<string, unknown>): Promise<T>
  callTool<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T>
  searchLocalFiles(
    query: string,
    opts?: { mode?: 'hybrid' | 'exact' | 'semantic'; limit?: number },
  ): Promise<unknown>
  getFileHandle(fileId: string): Promise<unknown>
  readFileExcerpt(
    fileId: string,
    opts?: { chunkOffset?: number; maxChunks?: number },
  ): Promise<unknown>
  readSpreadsheetRows(
    fileId: string,
    opts?: { filter?: string; limit?: number },
  ): Promise<unknown>
  getDocumentOutline(fileId: string): Promise<unknown>
  readFilesBatch(fileIds: string[], maxChunksPerFile?: number): Promise<unknown>
  listRecentFiles(opts?: { limit?: number; extension?: string; folder?: string }): Promise<unknown>
  toOpenAiTools(): Promise<Array<{ type: 'function'; function: Record<string, unknown> }>>
  toAnthropicTools(): Promise<Array<{ name: string; description: string; input_schema: unknown }>>
  close(): void
}
