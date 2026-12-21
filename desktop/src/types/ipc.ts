export type SearchMode = 'hybrid' | 'exact' | 'semantic'
export type SourceType = 'local' | 'gdrive' | 'onedrive'

export interface SearchResult {
  fileId: string
  filename: string
  extension: string
  uri: string
  sourceType: SourceType
  matchType: 'filename' | 'chunk' | 'cell' | 'semantic'
  snippet: string
  modifiedAt: number
  score: number
}

export interface IndexStatus {
  totalFiles: number
  indexedFiles: number
  isIndexing: boolean
  lastUpdated: number
}

export interface UserIdentity {
  provider: 'github' | 'google' | 'local' | string
  name: string
  email?: string | null
  handle?: string | null
  avatarUrl?: string | null
  signedInAt: number
}

export interface AppSettings {
  hotkey: string
  voiceHotkey: string
  voiceTrigger: string
  voiceAutoStop: boolean
  voiceEnabled: boolean
  semanticEnabled: boolean
  deepDocReading: boolean
  ocrEnabled: boolean
  useSystemDictation: boolean
  preferredMic?: string
  noiseCancellationMode?: 'auto' | 'always' | 'off' | string
  folderAccessMode?: 'manual' | 'full_system' | string
  foldersAuthorized: boolean
  directHandoffEnabled?: boolean
  watchedFolders: string[]
  mcpLocalhostEnabled: boolean
  mcpLocalhostPort: number
  mcpAllowedFolders?: string[]
  mcpBridgeToken?: string
  onboardingCompleted: boolean
  onboardingVersion: number
  telemetryOptIn: boolean
  account: UserIdentity | null
}

export interface PermissionStatus {
  fullDiskAccess: boolean
  foldersGranted: boolean
  microphoneStatus: string
  speechStatus: string
  accessibilityGranted?: boolean
}

export interface OverlayWokePayload {
  mode: string
  targetApp?: string | null
  isFileDialog?: boolean
  accessibilityGranted?: boolean
  directHandoffEnabled?: boolean
}

export interface HandoffOutcome {
  action: 'copied' | 'pasted' | 'injected' | string
  count: number
  targetApp?: string | null
  isFileDialog: boolean
  stagedDir?: string | null
  needsAccessibility: boolean
}

export interface ModelsStatus {
  embeddingsReady: boolean
  asrReady: boolean
  modelsDir: string
}

export interface WatchedFoldersPayload {
  defaultRoots: string[]
  customRoots: string[]
  activeRoots: string[]
}

export interface UpdateCheckPayload {
  available: boolean
  currentVersion: string
  version: string | null
  notes: string | null
  error: string | null
}

export interface OAuthCapabilities {
  githubConfigured: boolean
  googleConfigured: boolean
}

export interface McpClientStatus {
  id: string
  name: string
  description: string
  installed: boolean
  detected: boolean
  configPath: string
}

export interface AudioInputDeviceInfo {
  name: string
  sampleRate: number
  channels: number
  isDefault: boolean
  isBluetoothHfp: boolean
}

export interface McpTestResult {
  ok: boolean
  latencyMs: number
  executable: string
  toolsCount: number
  sampleHits: number
  message: string
}

export interface McpBridgeInfo {
  enabled: boolean
  port: number
  token: string
  allowedFolders: string[]
}

export interface McpAuditEntry {
  timestampMs: number
  tool: string
  summary: string
  fileIds: string[]
  resultCount: number
}

export function formatShortcutDisplay(raw: string): string {
  return raw
    .replace(/\bCommand\b/gi, '⌘')
    .replace(/\bOption\b/gi, '⌥')
    .replace(/\bControl\b/gi, '⌃')
    .replace(/\bShift\b/gi, '⇧')
    .replace(/\+/g, ' ')
}
