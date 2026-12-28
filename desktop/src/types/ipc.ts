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
  matchedAlias?: string | null
  thumbnailDataUrl?: string | null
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
  sensitiveGuardrailEnabled?: boolean
  customBlockedTerms?: string[]
  confirmBeforeInsert?: boolean
  singleKeyTrigger?: 'right_option' | 'left_option' | 'right_command' | 'disabled' | string
  ambientPillEnabled?: boolean
  clipboardOcrCapture?: boolean
  ideAtPathEnabled?: boolean
  screenContextEnabled?: boolean
  screenContextBlockedApps?: string[]
  handsFreeEnabled?: boolean
  handsFreeWakePhrase?: string
  handsFreePauseInCalls?: boolean
  handsFreeBatterySaver?: boolean
  handsFreeChimeEnabled?: boolean
}

export interface TransformActionSpec {
  id: string
  label: string
  hint: string
  targetExtension: string
  action: Record<string, unknown>
}

export interface TransformOutput {
  sourcePath: string
  stagedPath: string
  filename: string
  extension: string
  sizeBytes: number
  actionLabel: string
  summary: string
}

export interface FilePreviewInfo {
  fileId: string
  filename: string
  extension: string
  uri: string
  sizeBytes: number
  modifiedAt: number
  aliases: string[]
  supportedActions: TransformActionSpec[]
  contextLabel?: string | null
  previewExcerpt?: string | null
  pageCount?: number | null
  dimensions?: [number, number] | null
  sheetNames?: string[]
}

export interface BatchTransformOutput {
  stagedPath: string
  allStagedPaths: string[]
  filename: string
  extension: string
  sizeBytes: number
  actionLabel: string
  summary: string
}

export interface ParsedCommandIntent {
  rawQuery: string
  cleanSearchQuery: string
  actionHint?: Record<string, unknown> | null
  actionLabel?: string | null
  actionSummary?: string | null
}

export interface FileAliasRecord {
  id: string
  fileId: string
  alias: string
  filename: string
  extension: string
  uri: string
  createdAt: number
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
  contextLabel?: string | null
  isFileDialog?: boolean
  accessibilityGranted?: boolean
  directHandoffEnabled?: boolean
  screenContextLabel?: string | null
  screenContextEntities?: string[]
  screenContextSuppressed?: string | null
}

export type VoiceOverlayCommand =
  | { type: 'confirmPaste' }
  | { type: 'copyFile' }
  | { type: 'copyText' }
  | { type: 'selectOrdinal'; value: number }
  | { type: 'selectOrdinalAndPaste'; value: number }
  | { type: 'revealInFolder' }
  | { type: 'openPreview' }
  | { type: 'transformAndCopy'; value: string }
  | { type: 'cancel' }

export interface HandsFreeStatusPayload {
  enabled: boolean
  active: boolean
  pauseReason?: string | null
  calibrated: boolean
  sampleCount: number
  wakePhrase: string
}

export interface PillLandedPayload {
  fileId: string
  filename: string
  uri: string
  extension: string
  thumbnailDataUrl?: string | null
}

export interface LearnedQueryAliasRecord {
  queryNorm: string
  fileId: string
  filename: string
  extension: string
  uri: string
  confirmCount: number
  lastConfirmedAt: number
}

export interface VoiceCorrectionRecord {
  heardNorm: string
  targetTerm: string
  confirmCount: number
}

export interface TeamAliasImportReport {
  imported: number
  unmatched: string[]
  skippedSensitive: number
}

export interface QuotaStatus {
  tier: string
  softMetered: boolean
  weeklyDeepLimit: number
  weeklyDeepUsed: number
  weekId: string
  resetsHint: string
  bonusProDays: number
  referralCode: string
  referralGrabsProgress: number
  referralGrabsTarget: number
  referralUnlocked: boolean
  pricingGlobalUsd: string
  pricingIndiaInr: string
}

export interface ImpactSummary {
  totalGrabs: number
  weeklyGrabs: number
  excelSkipsEstimate: number
  ocrHitsCount: number
  top1RatePct: number
  top2RatePct: number
  pasteSuccessRatePct: number
  pasteAttempts: number
  topApp?: string | null
  avgWakeMs: number
  activationProgress: number
  activationTarget: number
  activationUnlocked: boolean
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

export interface DeviceCodePrompt {
  provider: string
  userCode: string
  verificationUri: string
}

export interface LocalReflexStats {
  enabled: boolean
  hotkeyWakeCount: number
  lastWakeUs: number
  avgWakeUs: number
  dropCount: number
  lastSearchToDropMs: number
  top1PickCount?: number
  top2PickCount?: number
  totalPickCount?: number
  pasteAttemptCount?: number
  pasteSuccessCount?: number
}

export interface ReflexMetrics {
  lastWakeUs: number
  hotkey: string
  voiceHotkey: string
  voiceTrigger: string
  singleKeyChordSafe?: boolean
}

export interface DiagnosticPacket {
  appVersion: string
  os: string
  arch: string
  voiceEngine: string
  noiseCancellationMode: string
  semanticEnabled: boolean
  ocrEnabled: boolean
  deepDocReading: boolean
  folderAccessMode: string
  watchedFoldersCount: number
  indexedFiles: number
  mcpLocalhostEnabled: boolean
  embeddingsReady: boolean
  asrReady: boolean
  microphoneStatus: string
  accessibilityGranted: boolean
  fullDiskAccess: boolean
  telemetryOptIn: boolean
  lastWakeUs: number
  avgWakeUs: number
  dropCount: number
  lastSearchToDropMs: number
}

export type DesktopPlatform = 'macos' | 'windows' | 'linux'

export function detectDesktopPlatform(): DesktopPlatform {
  if (typeof navigator === 'undefined') return 'macos'
  const nav = `${navigator.platform ?? ''} ${navigator.userAgent ?? ''}`.toLowerCase()
  if (nav.includes('win')) return 'windows'
  if (nav.includes('linux') && !nav.includes('android')) return 'linux'
  return 'macos'
}

export function platformCopy(os?: DesktopPlatform) {
  const active = os ?? detectDesktopPlatform()
  if (active === 'windows') {
    return {
      os: active,
      deviceLabel: 'PC',
      osLabel: 'Windows',
      defaultSearchHotkey: 'Alt+Space',
      defaultVoiceHotkey: 'Alt+Shift+Space',
      pasteShortcut: 'Ctrl+↵',
      revealShortcut: 'Ctrl+O',
      snippetShortcut: 'Ctrl+Shift+C',
      fileManagerLabel: 'Explorer',
      systemDefaultMic: 'Windows System Default',
    }
  }
  if (active === 'linux') {
    return {
      os: active,
      deviceLabel: 'Linux desktop',
      osLabel: 'Linux',
      defaultSearchHotkey: 'Alt+Space',
      defaultVoiceHotkey: 'Alt+Shift+Space',
      pasteShortcut: 'Ctrl+↵',
      revealShortcut: 'Ctrl+O',
      snippetShortcut: 'Ctrl+Shift+C',
      fileManagerLabel: 'Files',
      systemDefaultMic: 'System Default Mic',
    }
  }
  return {
    os: active,
    deviceLabel: 'Mac',
    osLabel: 'macOS',
    defaultSearchHotkey: 'Option+Space',
    defaultVoiceHotkey: 'Option+Shift+Space',
    pasteShortcut: '⌘↵',
    revealShortcut: '⌘O',
    snippetShortcut: '⌘⇧C',
    fileManagerLabel: 'Finder',
    systemDefaultMic: 'macOS System Default',
  }
}

export function formatShortcutDisplay(raw: string): string {
  const isMac = detectDesktopPlatform() === 'macos'
  if (isMac) {
    return raw
      .replace(/\bCommand\b/gi, '⌘')
      .replace(/\bOption\b/gi, '⌥')
      .replace(/\bControl\b/gi, '⌃')
      .replace(/\bShift\b/gi, '⇧')
      .replace(/\+/g, ' ')
  }
  return raw
    .replace(/\bCommand\b|\bSuper\b/gi, 'Win')
    .replace(/\bOption\b/gi, 'Alt')
    .replace(/\bControl\b/gi, 'Ctrl')
    .replace(/\bShift\b/gi, 'Shift')
    .replace(/\+/g, ' + ')
}
