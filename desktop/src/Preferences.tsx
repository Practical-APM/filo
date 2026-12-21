import { useEffect, useState } from 'react'
import {
  ArrowDownToLine,
  Check,
  Copy,
  Download,
  FolderOpen,
  FolderPlus,
  Github,
  Keyboard,
  LogOut,
  Mic,
  Play,
  RefreshCw,
  Terminal,
  Trash2,
  User,
  UserCheck,
} from 'lucide-react'
import { HotkeyRecorder } from './components/HotkeyRecorder'
import { SliderToggle } from './components/SliderToggle'
import { invokeIpc, listenIpc } from './ipcClient'
import type {
  AppSettings,
  AudioInputDeviceInfo,
  IndexStatus,
  McpAuditEntry,
  McpBridgeInfo,
  McpClientStatus,
  ModelsStatus,
  McpTestResult,
  PermissionStatus,
  UpdateCheckPayload,
  UserIdentity,
  WatchedFoldersPayload,
} from './types/ipc'

type TabId = 'shortcuts' | 'folders' | 'voice' | 'mcp' | 'updates' | 'account'

const SIDEBAR_GROUPS: {
  title: string
  items: { id: TabId; label: string; icon: typeof User }[]
}[] = [
  {
    title: 'SEARCH',
    items: [
      { id: 'shortcuts', label: 'Hotkeys', icon: Keyboard },
      { id: 'folders', label: 'Folders', icon: FolderOpen },
      { id: 'voice', label: 'Voice & AI', icon: Mic },
    ],
  },
  {
    title: 'INTEGRATIONS',
    items: [
      { id: 'mcp', label: 'MCP', icon: Terminal },
      { id: 'updates', label: 'Updates', icon: ArrowDownToLine },
    ],
  },
  {
    title: 'ACCOUNT',
    items: [{ id: 'account', label: 'Account', icon: User }],
  },
]

export function Preferences() {
  const [tab, setTab] = useState<TabId>('shortcuts')
  const [settings, setSettings] = useState<AppSettings | null>(null)
  const [models, setModels] = useState<ModelsStatus | null>(null)
  const [indexStatus, setIndexStatus] = useState<IndexStatus | null>(null)
  const [folders, setFolders] = useState<WatchedFoldersPayload | null>(null)
  const [perms, setPerms] = useState<PermissionStatus | null>(null)
  const [mcpClients, setMcpClients] = useState<McpClientStatus[]>([])
  const [installingMcp, setInstallingMcp] = useState<string | null>(null)
  const [appVersion, setAppVersion] = useState('0.2.0')

  const [mcpSnippet, setMcpSnippet] = useState('')
  const [copiedMcp, setCopiedMcp] = useState(false)
  const [testingMcp, setTestingMcp] = useState(false)
  const [mcpTestResult, setMcpTestResult] = useState<McpTestResult | null>(null)
  const [mcpBridgeInfo, setMcpBridgeInfo] = useState<McpBridgeInfo | null>(null)
  const [mcpAuditLogs, setMcpAuditLogs] = useState<McpAuditEntry[]>([])
  const [copiedBridgeToken, setCopiedBridgeToken] = useState(false)
  const [saveError, setSaveError] = useState<string | null>(null)

  const [localName, setLocalName] = useState('')
  const [localEmail, setLocalEmail] = useState('')
  const [authNotice, setAuthNotice] = useState<string | null>(null)

  const [updateCheck, setUpdateCheck] = useState<UpdateCheckPayload | null>(null)
  const [checkingUpdates, setCheckingUpdates] = useState(false)
  const [installingUpdate, setInstallingUpdate] = useState(false)
  const [audioDevices, setAudioDevices] = useState<AudioInputDeviceInfo[]>([])

  useEffect(() => {
    const load = () => {
      void invokeIpc<AppSettings>('get_settings').then(setSettings)
      void invokeIpc<ModelsStatus>('get_models_status').then(setModels)
      void invokeIpc<IndexStatus>('get_index_status').then(setIndexStatus)
      void invokeIpc<WatchedFoldersPayload>('get_watched_folders').then(setFolders)
      void invokeIpc<PermissionStatus>('check_permissions').then(setPerms)
      void invokeIpc<McpClientStatus[]>('get_mcp_clients_status').then((list) => {
        if (Array.isArray(list)) setMcpClients(list)
      })
      void invokeIpc<McpBridgeInfo>('get_mcp_bridge_info')
        .then(setMcpBridgeInfo)
        .catch(() => {})
      void invokeIpc<McpAuditEntry[]>('get_mcp_audit_logs', { limit: 10 })
        .then((rows) => {
          if (Array.isArray(rows)) setMcpAuditLogs(rows)
        })
        .catch(() => {})
      void invokeIpc<AudioInputDeviceInfo[]>('list_audio_input_devices')
        .then((devs) => {
          if (Array.isArray(devs)) setAudioDevices(devs)
        })
        .catch(() => {})
    }
    load()
    void invokeIpc<string>('get_mcp_config_snippet').then(setMcpSnippet)
    void invokeIpc<string>('get_app_version').then(setAppVersion)
    const timer = window.setInterval(() => {
      if (!document.hidden) load()
    }, 2400)

    const unAuth = listenIpc<UserIdentity>('auth:complete', (e) => {
      setAuthNotice(null)
      setSettings((prev) => (prev ? { ...prev, account: e.payload } : prev))
    })
    const unAuthErr = listenIpc<string>('auth:error', (e) => {
      setAuthNotice(e.payload)
    })

    return () => {
      window.clearInterval(timer)
      void unAuth.then((fn) => fn())
      void unAuthErr.then((fn) => fn())
    }
  }, [])

  const saveSettings = async (patch: Partial<AppSettings>) => {
    if (!settings) return
    setSaveError(null)
    const next = { ...settings, ...patch }
    try {
      const updated = await invokeIpc<AppSettings>('update_settings', { next })
      setSettings(updated)
    } catch (err) {
      setSaveError(String(err))
    }
  }

  const handleCheckUpdates = async () => {
    setCheckingUpdates(true)
    try {
      const res = await invokeIpc<UpdateCheckPayload>('check_for_updates')
      setUpdateCheck(res)
    } finally {
      setCheckingUpdates(false)
    }
  }

  const handleInstallUpdate = async () => {
    setInstallingUpdate(true)
    try {
      await invokeIpc('install_update')
    } catch (err) {
      setInstallingUpdate(false)
      setUpdateCheck((prev) =>
        prev
          ? { ...prev, error: String(err) }
          : {
              available: false,
              currentVersion: appVersion,
              version: null,
              notes: null,
              error: String(err),
            },
      )
    }
  }

  const handleLocalSignIn = async (e: React.FormEvent) => {
    e.preventDefault()
    setAuthNotice(null)
    try {
      const identity = await invokeIpc<UserIdentity>('sign_in_local_profile', {
        name: localName,
        email: localEmail || null,
      })
      setSettings((prev) => (prev ? { ...prev, account: identity } : prev))
      setLocalName('')
      setLocalEmail('')
    } catch (err) {
      setAuthNotice(String(err))
    }
  }

  const handleInstallMcp = async (clientId: string) => {
    setSaveError(null)
    setInstallingMcp(clientId)
    try {
      const updated = await invokeIpc<McpClientStatus[]>('install_mcp_client', { clientId })
      if (Array.isArray(updated)) setMcpClients(updated)
    } catch (err) {
      setSaveError(String(err))
    } finally {
      setInstallingMcp(null)
    }
  }

  const copyMcp = async () => {
    await navigator.clipboard.writeText(mcpSnippet)
    setCopiedMcp(true)
    window.setTimeout(() => setCopiedMcp(false), 1600)
  }

  const handleTestMcp = async () => {
    setTestingMcp(true)
    setSaveError(null)
    try {
      const res = await invokeIpc<McpTestResult>('test_mcp_server')
      setMcpTestResult(res)
    } catch (err) {
      setSaveError(String(err))
    } finally {
      setTestingMcp(false)
    }
  }

  const modelsReady = Boolean(models?.embeddingsReady && models?.asrReady)

  return (
    <div
      data-testid="filo-command-center"
      className="flex min-h-screen bg-[#FAF8F5] text-[#141413] select-text"
    >
      {/* Flow-Inspired Grouped Left Sidebar */}
      <aside className="flex w-[210px] shrink-0 flex-col justify-between border-r border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/60 p-4">
        <div>
          <div className="px-2 pb-5">
            <img
              src="/filo-logo.png"
              alt="Fi/o"
              draggable={false}
              className="h-7 w-7 select-none object-contain"
            />
          </div>

          <div className="space-y-4">
            {SIDEBAR_GROUPS.map((group) => (
              <div key={group.title}>
                <div className="px-2.5 pb-1.5 text-[10.5px] font-medium tracking-[0.07em] text-[#8C877E]">
                  {group.title}
                </div>
                <nav className="space-y-0.5">
                  {group.items.map((item) => {
                    const active = tab === item.id
                    return (
                      <button
                        key={item.id}
                        type="button"
                        data-testid={`cc-tab-${item.id}`}
                        onClick={() => setTab(item.id)}
                        className={`flex w-full items-center gap-2.5 rounded-[9px] px-2.5 py-2 text-left text-[13px] transition ${
                          active
                            ? 'bg-white font-medium text-[#141413] shadow-xs'
                            : 'text-[#57534E] hover:bg-white/55 hover:text-[#141413]'
                        }`}
                      >
                        <item.icon className={`h-4 w-4 ${active ? 'text-[#1D4ED8]' : ''}`} />
                        {item.label}
                      </button>
                    )
                  })}
                </nav>
              </div>
            ))}
          </div>
        </div>

        {/* Bottom-Pinned Version + Update Pill (Wispr Flow Style) */}
        <div className="flex items-center justify-between border-t border-[rgba(20,20,19,0.08)] pt-3 px-1">
          <span className="font-mono text-[11px] text-[#8C877E]">v{appVersion}</span>
          <button
            type="button"
            onClick={() => {
              setTab('updates')
              void handleCheckUpdates()
            }}
            className="rounded-full bg-[#141413] px-2.5 py-0.5 text-[11px] font-medium text-[#FAF8F5] transition hover:bg-[#141413]/85"
          >
            Update
          </button>
        </div>
      </aside>

      {/* Main Content Area */}
      <main className="flex-1 px-8 py-6">
        {saveError && (
          <div className="mb-4 rounded-[10px] border border-[#1D4ED8]/30 bg-[#EFF6FF] px-3.5 py-2 text-[12.5px] text-[#1D4ED8]">
            {saveError}
          </div>
        )}

        {tab === 'shortcuts' && settings && (
          <section className="space-y-5">
            <div className="flex items-start justify-between gap-4">
              <div>
                <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                  Global Hotkeys
                </h2>
                <p className="mt-1 text-[13px] text-[#57534E]">
                  Click a shortcut pill and press any modifier key combo on your keyboard.
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void invokeIpc('open_onboarding_window')}
                  className="inline-flex shrink-0 whitespace-nowrap items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#141413] hover:bg-[#F2EFE9]/60"
                >
                  <Play className="h-3 w-3 text-[#1D4ED8]" /> Start tutorial
                </button>
              </div>
            </div>

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="p-4">
                <HotkeyRecorder
                  label="Search Overlay Hotkey"
                  hint="Wakes Fi/o focused for instant typing"
                  value={settings.hotkey}
                  testId="recorder-search-hotkey"
                  onChange={(hotkey) => void saveSettings({ hotkey })}
                />
              </div>

              <div className="p-4">
                <HotkeyRecorder
                  label="Voice Search Hotkey"
                  hint="Hold for push-to-talk, or tap to toggle listening"
                  value={settings.voiceHotkey}
                  testId="recorder-voice-hotkey"
                  onChange={(voiceHotkey) => void saveSettings({ voiceHotkey })}
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">Auto-stop on silence</div>
                  <div className="text-[12px] text-[#8C877E]">
                    Automatically finish hands-free capture after you pause speaking
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Auto-stop on silence"
                  accent="terracotta"
                  checked={settings.voiceAutoStop}
                  onChange={(voiceAutoStop) => void saveSettings({ voiceAutoStop })}
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium">
                    <span>Direct App &amp; Upload Dialog Handoff</span>
                    {settings.directHandoffEnabled && perms?.accessibilityGranted ? (
                      <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                        Ready
                      </span>
                    ) : settings.directHandoffEnabled ? (
                      <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
                        Awaiting Accessibility
                      </span>
                    ) : null}
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Lets ⌘↵ auto-paste files into apps and ↵ inject directly into open upload
                    dialogs
                  </div>
                </div>
                <SliderToggle
                  testId="prefs-toggle-direct-handoff"
                  ariaLabel="Direct App and Upload Dialog Handoff"
                  accent="green"
                  checked={Boolean(settings.directHandoffEnabled)}
                  onChange={(enabled) => {
                    if (!enabled) {
                      void saveSettings({ directHandoffEnabled: false })
                    } else {
                      void saveSettings({ directHandoffEnabled: true }).then(() =>
                        invokeIpc<PermissionStatus>('request_accessibility_permission').then(
                          setPerms,
                        ),
                      )
                    }
                  }}
                />
              </div>
            </div>

            <button
              type="button"
              onClick={() =>
                void saveSettings({
                  hotkey: 'Option+Space',
                  voiceHotkey: 'Option+Shift+Space',
                })
              }
              className="text-[12px] text-[#8C877E] hover:text-[#141413] hover:underline"
            >
              Reset hotkeys to defaults
            </button>
          </section>
        )}

        {tab === 'folders' && (
          <section className="space-y-5">
            <div className="flex items-start justify-between gap-4">
              <div>
                <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                  Indexed Folders
                </h2>
                <p className="mt-1 text-[13px] text-[#57534E]">
                  {indexStatus?.indexedFiles ?? 0} files indexed{' '}
                  {indexStatus?.isIndexing ? '· syncing…' : '· ready'}
                </p>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  data-testid="cc-add-folder"
                  onClick={() =>
                    void invokeIpc<WatchedFoldersPayload>('pick_watched_folder').then(setFolders)
                  }
                  className="inline-flex items-center gap-1.5 rounded-full bg-[#141413] px-3.5 py-1.5 text-[12.5px] font-medium text-[#FAF8F5]"
                >
                  <FolderPlus className="h-3.5 w-3.5" /> Add Folder
                </button>
                <button
                  type="button"
                  onClick={() => void invokeIpc('trigger_reindex')}
                  className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1.5 text-[12.5px]"
                >
                  <RefreshCw className="h-3.5 w-3.5" /> Re-index
                </button>
              </div>
            </div>

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="px-4 py-3 text-[12.5px]">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <p className="font-medium text-[#141413]">Folder access mode</p>
                    <p className="text-[11.5px] text-[#78716C]">
                      Choose manual folder selection (recommended) or full system access.
                    </p>
                  </div>
                  <div className="inline-flex rounded-full border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-0.5 text-[11.5px]">
                    <button
                      type="button"
                      data-testid="prefs-mode-manual"
                      onClick={() =>
                        void saveSettings({
                          folderAccessMode: 'manual',
                          foldersAuthorized: false,
                        })
                      }
                      className={`rounded-full px-3 py-1 font-medium transition ${
                        settings?.folderAccessMode !== 'full_system'
                          ? 'bg-[#141413] text-[#FAF8F5]'
                          : 'text-[#57534E] hover:text-[#141413]'
                      }`}
                    >
                      Manual Folders
                    </button>
                    <button
                      type="button"
                      data-testid="prefs-mode-full"
                      onClick={() =>
                        void saveSettings({
                          folderAccessMode: 'full_system',
                          foldersAuthorized: true,
                        }).then(() =>
                          invokeIpc<PermissionStatus>('request_full_disk_access').then(setPerms),
                        )
                      }
                      className={`rounded-full px-3 py-1 font-medium transition ${
                        settings?.folderAccessMode === 'full_system'
                          ? 'bg-[#141413] text-[#FAF8F5]'
                          : 'text-[#57534E] hover:text-[#141413]'
                      }`}
                    >
                      Full System Access
                    </button>
                  </div>
                </div>
                <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                  <span className="text-[11px] text-[#78716C]">Quick add:</span>
                  {(['desktop', 'documents', 'downloads'] as const).map((folder) => (
                    <button
                      key={folder}
                      type="button"
                      data-testid={`prefs-quick-add-${folder}`}
                      onClick={() =>
                        void invokeIpc<WatchedFoldersPayload>('add_standard_folder', {
                          folder,
                        }).then((res) => {
                          setFolders(res)
                          setSettings((prev) =>
                            prev
                              ? {
                                  ...prev,
                                  folderAccessMode: 'manual',
                                  watchedFolders: res.customRoots ?? prev.watchedFolders,
                                }
                              : prev,
                          )
                        })
                      }
                      className="rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-2.5 py-0.5 text-[11px] font-medium capitalize text-[#141413] hover:bg-[#F3EFEA]"
                    >
                      + {folder}
                    </button>
                  ))}
                </div>
              </div>
              {settings?.folderAccessMode === 'full_system' && !perms?.fullDiskAccess && (
                <div className="flex items-center justify-between gap-3 bg-[#EFF6FF] px-4 py-3 text-[12.5px]">
                  <span className="text-[#57534E]">
                    Enable <strong className="font-medium text-[#141413]">Full Disk Access</strong>{' '}
                    to search every folder across your Mac without per-folder prompts.
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      void invokeIpc<PermissionStatus>('request_full_disk_access').then(setPerms)
                    }
                    className="shrink-0 rounded-full bg-[#141413] px-3 py-1 text-[11.5px] font-medium text-[#FAF8F5]"
                  >
                    Grant Full Access
                  </button>
                </div>
              )}

              {folders?.defaultRoots.map((root) => (
                <div
                  key={root}
                  className="flex items-center justify-between px-4 py-3 font-mono text-[12px] text-[#57534E]"
                >
                  <span className="truncate">{root}</span>
                  <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 font-sans text-[11px] font-medium text-[#15803D]">
                    {perms?.fullDiskAccess ? 'Full Mac (skips Library & caches)' : 'Default'}
                  </span>
                </div>
              ))}

              {folders?.customRoots
                .filter((root) => !folders.defaultRoots.includes(root))
                .map((root) => (
                <div
                  key={root}
                  className="flex items-center justify-between px-4 py-3 font-mono text-[12px]"
                >
                  <span className="truncate">{root}</span>
                  <button
                    type="button"
                    onClick={() =>
                      void invokeIpc<WatchedFoldersPayload>('remove_watched_folder', {
                        path: root,
                      }).then(setFolders)
                    }
                    className="text-[#8C877E] hover:text-[#1D4ED8]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </section>
        )}

        {tab === 'voice' && settings && (
          <section className="space-y-5">
            <div>
              <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                Voice &amp; Local AI
              </h2>
              <p className="mt-1 text-[13px] text-[#57534E]">
                Every engine stays 100% local on your Mac. Toggle any module independently.
              </p>
            </div>

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium">
                    <span>Offline Neural Voice Engine</span>
                    <span className="font-mono text-[11px] text-[#8C877E]">~100 MB</span>
                    {models?.asrReady && (
                      <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] text-[#15803D]">
                        Installed
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Compact high-accuracy offline speech search without Siri or cloud uploads
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Offline Voice Dictation Resources"
                  accent="terracotta"
                  checked={settings.voiceEnabled}
                  onChange={(voiceEnabled) => void saveSettings({ voiceEnabled })}
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium">
                    <span>Semantic Meaning &amp; Topic Search</span>
                    <span className="font-mono text-[11px] text-[#8C877E]">~23 MB</span>
                    {models?.embeddingsReady && (
                      <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] text-[#15803D]">
                        Installed
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Conceptual ranking for plain-English queries; disable for pure keyword lookup
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Semantic Meaning Search"
                  checked={settings.semanticEnabled}
                  onChange={(semanticEnabled) => void saveSettings({ semanticEnabled })}
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">
                    Document &amp; Spreadsheet Content Reader
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Read-only extraction for PDFs, DOCX, CSV, and Excel sheets
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Document Content Reader"
                  checked={settings.deepDocReading}
                  onChange={(deepDocReading) => void saveSettings({ deepDocReading })}
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium">
                    <span>Image &amp; Scanned Document OCR</span>
                    <span className="font-mono text-[11px] text-[#8C877E]">0 MB · Neural Engine</span>
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Reads screenshots, receipts, photos, and scanned PDFs locally with zero downloads
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Image and Scanned Document OCR"
                  checked={settings.ocrEnabled}
                  onChange={(ocrEnabled) => void saveSettings({ ocrEnabled })}
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">
                    Microphone Input
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Auto skips narrowband 16 kHz Bluetooth speakers when your built-in Mac mic is ready
                  </div>
                </div>
                <select
                  aria-label="Microphone Input"
                  data-testid="cc-mic-select"
                  value={settings.preferredMic ?? 'auto'}
                  onChange={(e) => void saveSettings({ preferredMic: e.target.value })}
                  className="max-w-[230px] rounded-[10px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-2.5 py-1.5 text-[12px] text-[#141413] outline-none"
                >
                  <option value="auto">Auto (Wideband Mic Priority)</option>
                  <option value="system_default">macOS System Default</option>
                  {audioDevices.map((dev) => (
                    <option key={dev.name} value={dev.name}>
                      {dev.name} ({Math.round(dev.sampleRate / 1000)} kHz{dev.isBluetoothHfp ? ' · BT' : ''})
                    </option>
                  ))}
                </select>
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">
                    Noise Cancellation
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Auto keeps quiet rooms crisp and only enables neural cleanup when background noise is loud
                  </div>
                </div>
                <select
                  aria-label="Noise Cancellation"
                  data-testid="cc-noise-select"
                  value={settings.noiseCancellationMode ?? 'auto'}
                  onChange={(e) =>
                    void saveSettings({
                      noiseCancellationMode: e.target.value as 'auto' | 'always' | 'off',
                    })
                  }
                  className="rounded-[10px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-2.5 py-1.5 text-[12px] text-[#141413] outline-none"
                >
                  <option value="auto">Auto (Adaptive)</option>
                  <option value="always">Always Clean (Noisy Room)</option>
                  <option value="off">Off (Pure High-Pass)</option>
                </select>
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">
                    Prefer macOS System Dictation (Optional)
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Uses Apple&apos;s built-in Speech framework instead of Fi/o&apos;s neural voice engine
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Prefer Apple System Dictation"
                  checked={settings.useSystemDictation}
                  onChange={(useSystemDictation) => void saveSettings({ useSystemDictation })}
                />
              </div>

              {!modelsReady && (
                <div className="px-4 py-3">
                  <button
                    type="button"
                    onClick={() => void invokeIpc('download_offline_models')}
                    className="inline-flex items-center gap-1.5 rounded-full bg-[#141413] px-3.5 py-1.5 text-[12px] font-medium text-[#FAF8F5]"
                  >
                    <Download className="h-3.5 w-3.5" /> Download Missing Resources
                  </button>
                </div>
              )}
            </div>
          </section>
        )}

        {tab === 'mcp' && settings && (
          <section className="space-y-5">
            <div className="flex items-start justify-between gap-4">
              <div>
                <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">MCP</h2>
                <p className="mt-1 text-[13px] text-[#57534E]">
                  Connect your AI apps directly to local file &amp; Excel search with one click.
                </p>
              </div>
              <button
                type="button"
                data-testid="cc-test-mcp"
                disabled={testingMcp}
                onClick={() => void handleTestMcp()}
                className="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#141413] hover:bg-[#F2EFE9]/60 disabled:opacity-50"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${testingMcp ? 'animate-spin' : ''}`} />
                {testingMcp ? 'Testing…' : 'Test Connection'}
              </button>
            </div>

            {mcpTestResult && (
              <div
                data-testid="cc-mcp-test-result"
                className={`rounded-[12px] border px-4 py-2.5 text-[12.5px] ${
                  mcpTestResult.ok
                    ? 'border-[#15803D]/25 bg-[#EEF5F0] text-[#15803D]'
                    : 'border-[#B45309]/25 bg-[#FEF6E8] text-[#B45309]'
                }`}
              >
                {mcpTestResult.message}
              </div>
            )}

            {/* 1-Click MCP Client Connectors (Wispr Flow Style) */}
            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              {mcpClients.map((client) => (
                <div
                  key={client.id}
                  data-testid={`mcp-client-${client.id}`}
                  className="flex items-center justify-between gap-4 px-4 py-3.5"
                >
                  <div className="min-w-0">
                    <div className="text-[13.5px] font-medium text-[#141413]">{client.name}</div>
                    <div className="mt-0.5 truncate text-[12px] text-[#8C877E]">
                      {client.description}
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={installingMcp === client.id}
                    onClick={() => void handleInstallMcp(client.id)}
                    className={`inline-flex shrink-0 items-center gap-1.5 rounded-[9px] border px-3 py-1.5 text-[12px] font-medium transition ${
                      client.installed
                        ? 'border-[#15803D]/25 bg-[#EEF5F0] text-[#15803D]'
                        : 'border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] text-[#141413] hover:bg-[#F2EFE9]'
                    }`}
                  >
                    {client.installed ? (
                      <>
                        <Check className="h-3.5 w-3.5" /> Added
                      </>
                    ) : installingMcp === client.id ? (
                      'Adding…'
                    ) : (
                      `Add to ${client.name}`
                    )}
                  </button>
                </div>
              ))}
            </div>

            {/* Other MCP Options */}
            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="flex items-center justify-between px-4 py-3.5 text-[13px]">
                <div>
                  <div className="font-medium text-[#141413]">Localhost HTTP Listener</div>
                  <div className="font-mono text-[11.5px] text-[#8C877E]">
                    127.0.0.1:{settings.mcpLocalhostPort}
                  </div>
                </div>
                <SliderToggle
                  ariaLabel="Localhost HTTP Listener"
                  checked={settings.mcpLocalhostEnabled}
                  onChange={(mcpLocalhostEnabled) => void saveSettings({ mcpLocalhostEnabled })}
                />
              </div>

              <div className="flex items-center justify-between px-4 py-3 text-[13px]">
                <span className="text-[#57534E]">All other MCP apps (stdio JSON)</span>
                <button
                  type="button"
                  onClick={() => void copyMcp()}
                  className="inline-flex items-center gap-1 font-mono text-[12px] text-[#141413] hover:underline"
                >
                  {copiedMcp ? (
                    <Check className="h-3.5 w-3.5 text-[#15803D]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {copiedMcp ? 'Copied' : 'Copy JSON'}
                </button>
              </div>

              {mcpBridgeInfo?.token && (
                <div className="flex items-center justify-between gap-3 px-4 py-3 text-[12.5px]">
                  <div className="min-w-0">
                    <div className="font-medium text-[#141413]">
                      Browser Extension Bridge Token
                    </div>
                    <div className="truncate font-mono text-[11px] text-[#8C877E]">
                      Paste into Chrome/Edge MV3 popup when Localhost HTTP is enabled
                    </div>
                  </div>
                  <button
                    type="button"
                    data-testid="cc-copy-bridge-token"
                    onClick={() => {
                      void navigator.clipboard.writeText(mcpBridgeInfo.token)
                      setCopiedBridgeToken(true)
                      window.setTimeout(() => setCopiedBridgeToken(false), 1600)
                    }}
                    className="inline-flex shrink-0 items-center gap-1 font-mono text-[12px] text-[#1D4ED8] hover:underline"
                  >
                    {copiedBridgeToken ? (
                      <Check className="h-3.5 w-3.5 text-[#15803D]" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    {copiedBridgeToken ? 'Copied' : 'Copy Token'}
                  </button>
                </div>
              )}
            </div>

            {mcpAuditLogs.length > 0 && (
              <div
                data-testid="cc-mcp-audit-log"
                className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white"
              >
                <div className="border-b border-[rgba(20,20,19,0.06)] bg-[#FAF8F5] px-4 py-2 text-[11px] font-semibold uppercase tracking-[0.06em] text-[#8C877E]">
                  Recent Local MCP Audit Trail
                </div>
                <div className="divide-y divide-[rgba(20,20,19,0.05)]">
                  {mcpAuditLogs.slice(0, 5).map((entry, idx) => (
                    <div
                      key={`${entry.timestampMs}-${idx}`}
                      className="flex items-center justify-between gap-3 px-4 py-2 text-[12px]"
                    >
                      <span className="font-mono font-medium text-[#141413]">{entry.tool}</span>
                      <span className="min-w-0 flex-1 truncate text-[#57534E]">
                        {entry.summary}
                      </span>
                      <span className="shrink-0 font-mono text-[11px] text-[#15803D]">
                        {entry.resultCount} hits
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </section>
        )}

        {tab === 'updates' && (
          <section className="space-y-5">
            <div>
              <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                App Updates
              </h2>
              <p className="mt-1 text-[13px] text-[#57534E]">
                Installed version: <span className="font-mono">v{appVersion}</span>
              </p>
            </div>

            <div className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-5">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[14px] font-medium">Automatic Releases</div>
                  <div className="text-[12.5px] text-[#8C877E]">
                    Signed macOS app updates fetched cleanly in-app
                  </div>
                </div>
                <button
                  type="button"
                  data-testid="cc-check-updates"
                  disabled={checkingUpdates}
                  onClick={() => void handleCheckUpdates()}
                  className="inline-flex items-center gap-1.5 rounded-full bg-[#141413] px-4 py-1.5 text-[12.5px] font-medium text-[#FAF8F5] disabled:opacity-50"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${checkingUpdates ? 'animate-spin' : ''}`} />
                  {checkingUpdates ? 'Checking…' : 'Check for Updates'}
                </button>
              </div>

              {updateCheck && (
                <div
                  data-testid="cc-update-status"
                  className="mt-4 rounded-[10px] bg-[#FAF8F5] p-3.5 text-[13px]"
                >
                  {updateCheck.available ? (
                    <div className="flex items-center justify-between">
                      <div>
                        <div className="font-medium text-[#15803D]">
                          Update v{updateCheck.version} ready to install
                        </div>
                        {updateCheck.notes && (
                          <div className="mt-1 text-[12px] text-[#57534E]">{updateCheck.notes}</div>
                        )}
                      </div>
                      <button
                        type="button"
                        disabled={installingUpdate}
                        onClick={() => void handleInstallUpdate()}
                        className="rounded-full bg-[#1D4ED8] px-3.5 py-1.5 text-[12px] font-medium text-white"
                      >
                        {installingUpdate ? 'Installing…' : 'Install & Relaunch'}
                      </button>
                    </div>
                  ) : updateCheck.error ? (
                    <div className="text-[#57534E]">
                      Update check unavailable offline ({updateCheck.error}). Running v
                      {updateCheck.currentVersion}.
                    </div>
                  ) : (
                    <div className="text-[#15803D]">
                      Fi/o v{updateCheck.currentVersion} is up to date.
                    </div>
                  )}
                </div>
              )}
            </div>
          </section>
        )}

        {tab === 'account' && (
          <section className="space-y-5">
            <div>
              <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                Account &amp; Profile
              </h2>
              <p className="mt-1 text-[13px] text-[#57534E]">
                Optional profile for preferences &amp; upcoming v2 sync. Files stay 100% local.
              </p>
            </div>

            {settings?.account ? (
              <div className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-5">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-3">
                    <div className="flex h-11 w-11 items-center justify-center rounded-full bg-[#EEF5F0] text-[#15803D]">
                      <UserCheck className="h-5 w-5" />
                    </div>
                    <div>
                      <div data-testid="cc-account-name" className="text-[15px] font-medium">
                        {settings.account.name}
                      </div>
                      <div className="text-[12.5px] text-[#8C877E]">
                        {settings.account.email || `@${settings.account.handle || 'local'}`} · via{' '}
                        {settings.account.provider}
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    data-testid="cc-sign-out"
                    onClick={() =>
                      void invokeIpc('sign_out_account').then(() =>
                        setSettings((p) => (p ? { ...p, account: null } : p)),
                      )
                    }
                    className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] px-3.5 py-1.5 text-[12.5px] font-medium hover:bg-[#FAF8F5]"
                  >
                    <LogOut className="h-3.5 w-3.5" /> Sign Out
                  </button>
                </div>
              </div>
            ) : (
              <div className="space-y-3">
                <div className="grid grid-cols-2 gap-3">
                  <button
                    type="button"
                    onClick={() => void invokeIpc('start_oauth_login', { provider: 'github' })}
                    className="flex items-center justify-center gap-2 rounded-[12px] border border-[rgba(20,20,19,0.12)] bg-white py-2.5 text-[13px] font-medium hover:bg-[#FAF8F5]"
                  >
                    <Github className="h-4 w-4" /> Continue with GitHub
                  </button>
                  <button
                    type="button"
                    onClick={() => void invokeIpc('start_oauth_login', { provider: 'google' })}
                    className="flex items-center justify-center gap-2 rounded-[12px] border border-[rgba(20,20,19,0.12)] bg-white py-2.5 text-[13px] font-medium hover:bg-[#FAF8F5]"
                  >
                    <span className="font-mono font-semibold text-[#1D4ED8]">G</span> Continue with
                    Google
                  </button>
                </div>

                <form
                  onSubmit={(e) => void handleLocalSignIn(e)}
                  className="space-y-3 rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4"
                >
                  <div className="text-[13px] font-medium">Local Profile Sign-In</div>
                  <div className="grid grid-cols-2 gap-2.5">
                    <input
                      data-testid="cc-local-name"
                      type="text"
                      value={localName}
                      onChange={(e) => setLocalName(e.target.value)}
                      placeholder="Full name"
                      className="rounded-[8px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1.5 text-[13px]"
                    />
                    <input
                      type="email"
                      value={localEmail}
                      onChange={(e) => setLocalEmail(e.target.value)}
                      placeholder="Email (optional)"
                      className="rounded-[8px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1.5 text-[13px]"
                    />
                  </div>
                  <button
                    type="submit"
                    data-testid="cc-local-signin-btn"
                    className="rounded-full bg-[#141413] px-4 py-1.5 text-[12.5px] font-medium text-[#FAF8F5]"
                  >
                    Sign In
                  </button>
                </form>

                {authNotice && <p className="text-[12px] text-[#1D4ED8]">{authNotice}</p>}
              </div>
            )}
          </section>
        )}
      </main>
    </div>
  )
}
