import { useEffect, useState } from 'react'
import {
  ArrowDownToLine,
  Check,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  FolderPlus,
  Github,
  Keyboard,
  LogOut,
  Mail,
  MessageSquarePlus,
  Mic,
  Pencil,
  Play,
  RefreshCw,
  Search,
  ShieldCheck,
  Tag,
  Terminal,
  Trash2,
  User,
  UserCheck,
  X,
} from 'lucide-react'
import { HotkeyRecorder } from './components/HotkeyRecorder'
import { SliderToggle } from './components/SliderToggle'
import { invokeIpc, listenIpc } from './ipcClient'
import { platformCopy } from './types/ipc'
import type {
  AppSettings,
  AudioInputDeviceInfo,
  DeviceCodePrompt,
  DiagnosticPacket,
  FileAliasRecord,
  HandsFreeStatusPayload,
  ImpactSummary,
  IndexStatus,
  LearnedQueryAliasRecord,
  LocalReflexStats,
  McpAuditEntry,
  McpBridgeInfo,
  McpClientStatus,
  ModelsStatus,
  McpTestResult,
  OAuthCapabilities,
  PermissionStatus,
  QuotaStatus,
  ReflexMetrics,
  SearchResult,
  TeamAliasImportReport,
  UpdateCheckPayload,
  UserIdentity,
  VoiceCorrectionRecord,
  WatchedFoldersPayload,
} from './types/ipc'

type TabId = 'shortcuts' | 'folders' | 'voice' | 'safety' | 'mcp' | 'updates' | 'account' | 'feedback'

const SYMPTOM_CARDS: Array<{ id: string; title: string; subtitle: string }> = [
  {
    id: 'voice',
    title: 'Voice heard the wrong words or cut off',
    subtitle: 'Wrong transcription, stopped mid-sentence, or mic felt slow',
  },
  {
    id: 'search_miss',
    title: "Couldn't find a file I know exists",
    subtitle: 'Missing PDF, spreadsheet cell, screenshot text, or folder',
  },
  {
    id: 'speed',
    title: 'Felt slow, lagged, or froze',
    subtitle: 'Delay waking overlay, typing lag, or high memory use',
  },
  {
    id: 'handoff',
    title: "Paste or drag didn't insert into my app",
    subtitle: 'File picker, browser upload box, Gmail, or Slack handoff issue',
  },
  {
    id: 'idea',
    title: 'Something else or a feature idea',
    subtitle: 'Share what would make Fi/o work better in your daily flow',
  },
]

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
      { id: 'safety', label: 'Safety & Aliases', icon: ShieldCheck },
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
    title: 'ACCOUNT & SUPPORT',
    items: [
      { id: 'account', label: 'Account & Privacy', icon: User },
      { id: 'feedback', label: 'Report Issue', icon: MessageSquarePlus },
    ],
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
  const [appVersion, setAppVersion] = useState('0.4.4')
  const [showAdvancedEngines, setShowAdvancedEngines] = useState(false)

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
  const [oauthCaps, setOauthCaps] = useState<OAuthCapabilities>({
    githubConfigured: false,
    googleConfigured: false,
  })
  const [deviceCode, setDeviceCode] = useState<DeviceCodePrompt | null>(null)
  const [reflexStats, setReflexStats] = useState<LocalReflexStats | null>(null)

  const [updateCheck, setUpdateCheck] = useState<UpdateCheckPayload | null>(null)
  const [checkingUpdates, setCheckingUpdates] = useState(false)
  const [installingUpdate, setInstallingUpdate] = useState(false)
  const [updateProgress, setUpdateProgress] = useState<{
    downloaded: number
    total: number | null
  } | null>(null)
  const [audioDevices, setAudioDevices] = useState<AudioInputDeviceInfo[]>([])

  const [selectedSymptom, setSelectedSymptom] = useState(SYMPTOM_CARDS[0].id)
  const [feedbackNote, setFeedbackNote] = useState('')
  const [diagnosticPacket, setDiagnosticPacket] = useState<DiagnosticPacket | null>(null)
  const [showReceipt, setShowReceipt] = useState(false)
  const [copiedFeedback, setCopiedFeedback] = useState(false)
  const [sendingFeedback, setSendingFeedback] = useState(false)
  const [feedbackBanner, setFeedbackBanner] = useState<{ ok: boolean; text: string } | null>(null)
  const [fileAliases, setFileAliases] = useState<FileAliasRecord[]>([])
  const [aliasSearchQuery, setAliasSearchQuery] = useState('')
  const [aliasFileHits, setAliasFileHits] = useState<SearchResult[]>([])
  const [selectedAliasFile, setSelectedAliasFile] = useState<SearchResult | null>(null)
  const [aliasPhraseDraft, setAliasPhraseDraft] = useState('')
  const [aliasFormError, setAliasFormError] = useState<string | null>(null)
  const [savingAlias, setSavingAlias] = useState(false)
  const [editingAliasId, setEditingAliasId] = useState<string | null>(null)
  const [editingAliasDraft, setEditingAliasDraft] = useState('')
  const [learnedAliases, setLearnedAliases] = useState<LearnedQueryAliasRecord[]>([])
  const [voiceCorrections, setVoiceCorrections] = useState<VoiceCorrectionRecord[]>([])
  const [reflexMetrics, setReflexMetrics] = useState<ReflexMetrics | null>(null)
  const [teamPackNotice, setTeamPackNotice] = useState<string | null>(null)
  const [quotaStatus, setQuotaStatus] = useState<QuotaStatus | null>(null)
  const [impactSummary, setImpactSummary] = useState<ImpactSummary | null>(null)
  const [proKeyDraft, setProKeyDraft] = useState('')
  const [licenseNotice, setLicenseNotice] = useState<string | null>(null)
  const [blockedTermDraft, setBlockedTermDraft] = useState('')
  const [handsFreeStatus, setHandsFreeStatus] = useState<HandsFreeStatusPayload | null>(null)
  const [calibratingWake, setCalibratingWake] = useState(false)
  const [calibrationNotice, setCalibrationNotice] = useState<string | null>(null)
  const pCopy = platformCopy()

  useEffect(() => {
    if (tab !== 'safety') return
    let active = true
    const timer = window.setTimeout(() => {
      void invokeIpc<SearchResult[]>('search_files_for_alias', {
        query: aliasSearchQuery.trim(),
        limit: 5,
      })
        .then((rows) => {
          if (active && Array.isArray(rows)) setAliasFileHits(rows)
        })
        .catch(() => {})
    }, 90)
    return () => {
      active = false
      window.clearTimeout(timer)
    }
  }, [tab, aliasSearchQuery])

  const handleBrowseAliasFile = async () => {
    setAliasFormError(null)
    try {
      const picked = await invokeIpc<SearchResult | null>('pick_alias_file')
      if (picked) {
        setSelectedAliasFile(picked)
        setAliasSearchQuery('')
      }
    } catch (err) {
      setAliasFormError(String(err))
    }
  }

  const handleCreateAlias = async () => {
    const target = selectedAliasFile
    const clean = aliasPhraseDraft.trim()
    if (!target) {
      setAliasFormError('Pick a file or browse from your computer first.')
      return
    }
    if (clean.length < 2) {
      setAliasFormError('Enter at least 2 characters for the voice nickname.')
      return
    }
    setSavingAlias(true)
    setAliasFormError(null)
    try {
      const rec = await invokeIpc<FileAliasRecord>('set_file_alias', {
        fileId: target.fileId,
        alias: clean,
      })
      setFileAliases((prev) => [rec, ...prev.filter((item) => item.id !== rec.id)])
      setSelectedAliasFile(null)
      setAliasPhraseDraft('')
      setAliasSearchQuery('')
    } catch (err) {
      setAliasFormError(String(err))
    } finally {
      setSavingAlias(false)
    }
  }

  const handleSaveEditedAlias = async (row: FileAliasRecord) => {
    const clean = editingAliasDraft.trim()
    if (clean.length < 2) return
    try {
      const updated = await invokeIpc<FileAliasRecord>('rename_file_alias', {
        fileId: row.fileId,
        oldAlias: row.alias,
        newAlias: clean,
      })
      setFileAliases((prev) => [updated, ...prev.filter((item) => item.id !== row.id && item.id !== updated.id)])
      setEditingAliasId(null)
      setEditingAliasDraft('')
    } catch (err) {
      setAliasFormError(String(err))
    }
  }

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
      void invokeIpc<OAuthCapabilities>('get_oauth_capabilities')
        .then((caps) => {
          if (caps) setOauthCaps(caps)
        })
        .catch(() => {})
      void invokeIpc<LocalReflexStats>('get_local_reflex_stats')
        .then(setReflexStats)
        .catch(() => {})
      void invokeIpc<ReflexMetrics>('get_reflex_metrics')
        .then(setReflexMetrics)
        .catch(() => {})
      void invokeIpc<DiagnosticPacket>('get_diagnostic_packet')
        .then(setDiagnosticPacket)
        .catch(() => {})
      void invokeIpc<FileAliasRecord[]>('list_file_aliases')
        .then((rows) => {
          if (Array.isArray(rows)) setFileAliases(rows)
        })
        .catch(() => {})
      void invokeIpc<LearnedQueryAliasRecord[]>('list_learned_aliases')
        .then((rows) => {
          if (Array.isArray(rows)) setLearnedAliases(rows)
        })
        .catch(() => {})
      void invokeIpc<VoiceCorrectionRecord[]>('list_voice_corrections')
        .then((rows) => {
          if (Array.isArray(rows)) setVoiceCorrections(rows)
        })
        .catch(() => {})
      void invokeIpc<QuotaStatus>('get_quota_status')
        .then(setQuotaStatus)
        .catch(() => {})
      void invokeIpc<ImpactSummary>('get_impact_summary')
        .then(setImpactSummary)
        .catch(() => {})
      void invokeIpc<HandsFreeStatusPayload>('get_hands_free_status')
        .then(setHandsFreeStatus)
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
      setDeviceCode(null)
      setSettings((prev) => (prev ? { ...prev, account: e.payload } : prev))
    })
    const unAuthErr = listenIpc<string>('auth:error', (e) => {
      setDeviceCode(null)
      setAuthNotice(e.payload)
    })
    const unDeviceCode = listenIpc<DeviceCodePrompt>('auth:device-code', (e) => {
      setDeviceCode(e.payload)
    })
    const unSwitchTab = listenIpc<string>('preferences:switch-tab', (e) => {
      const next = e.payload as TabId
      if (
        ['shortcuts', 'folders', 'voice', 'safety', 'mcp', 'updates', 'account', 'feedback'].includes(
          next,
        )
      ) {
        setTab(next)
      }
    })
    const unUpdateProgress = listenIpc<{ downloaded: number; total?: number | null }>(
      'updater:progress',
      (e) => {
        setUpdateProgress({
          downloaded: Number(e.payload?.downloaded ?? 0),
          total: e.payload?.total ?? null,
        })
      },
    )
    const unHfStatus = listenIpc<HandsFreeStatusPayload>('hands-free:status', (e) => {
      if (e.payload) setHandsFreeStatus(e.payload)
    })
    const unCalUpdated = listenIpc<HandsFreeStatusPayload>('wake-calibration:updated', (e) => {
      setCalibratingWake(false)
      if (e.payload) {
        setHandsFreeStatus(e.payload)
        setCalibrationNotice(
          e.payload.calibrated
            ? 'Calibrated (3/3) — your voiceprint is locked locally'
            : `Saved sample ${e.payload.sampleCount}/3 — record ${3 - e.payload.sampleCount} more`,
        )
      }
    })
    const unCalErr = listenIpc<string>('wake-calibration:error', (e) => {
      setCalibratingWake(false)
      setCalibrationNotice(e.payload || 'Speak slightly louder and try again')
    })

    return () => {
      window.clearInterval(timer)
      void unAuth.then((fn) => fn())
      void unAuthErr.then((fn) => fn())
      void unDeviceCode.then((fn) => fn())
      void unSwitchTab.then((fn) => fn())
      void unUpdateProgress.then((fn) => fn())
      void unHfStatus.then((fn) => fn())
      void unCalUpdated.then((fn) => fn())
      void unCalErr.then((fn) => fn())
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

  const handleToggleMcpFolder = async (folder: string) => {
    if (!settings) return
    const current = settings.mcpAllowedFolders ?? []
    const next = current.includes(folder)
      ? current.filter((item) => item !== folder)
      : [...current, folder]
    try {
      const updated = await invokeIpc<string[]>('set_mcp_allowed_folders', { folders: next })
      setSettings((prev) => (prev ? { ...prev, mcpAllowedFolders: updated } : prev))
      setMcpBridgeInfo((prev) => (prev ? { ...prev, allowedFolders: updated } : prev))
    } catch (err) {
      setSaveError(String(err))
    }
  }

  const activeSymptomObj =
    SYMPTOM_CARDS.find((c) => c.id === selectedSymptom) ?? SYMPTOM_CARDS[0]

  const buildPlainFeedbackText = () => {
    const diagLines = diagnosticPacket
      ? [
          `App: Fi/o v${diagnosticPacket.appVersion} (${diagnosticPacket.os} / ${diagnosticPacket.arch})`,
          `Voice Engine: ${diagnosticPacket.voiceEngine} · Noise cleanup: ${diagnosticPacket.noiseCancellationMode}`,
          `Modules: Semantic=${diagnosticPacket.semanticEnabled ? 'on' : 'off'}, OCR=${diagnosticPacket.ocrEnabled ? 'on' : 'off'}, DeepRead=${diagnosticPacket.deepDocReading ? 'on' : 'off'}`,
          `Models Ready: Embeddings=${diagnosticPacket.embeddingsReady}, Voice=${diagnosticPacket.asrReady}`,
          `Permissions: Mic=${diagnosticPacket.microphoneStatus}, FullDisk=${diagnosticPacket.fullDiskAccess}, AutoPaste=${diagnosticPacket.accessibilityGranted}`,
          `Index Scope: ${diagnosticPacket.folderAccessMode} (${diagnosticPacket.indexedFiles} indexed files)`,
          `Speed: lastWake=${(diagnosticPacket.lastWakeUs / 1000).toFixed(2)}ms, lastDrop=${diagnosticPacket.lastSearchToDropMs}ms`,
        ]
      : [`App: Fi/o v${appVersion} (${pCopy.osLabel})`]

    return [
      `## What Happened`,
      `Category: ${activeSymptomObj.title}`,
      ``,
      `## What I Was Trying to Do`,
      feedbackNote.trim() || '(No extra note entered)',
      ``,
      `## Privacy-Safe Technical Receipt (Zero filenames or search words included)`,
      ...diagLines.map((line) => `- ${line}`),
    ].join('\n')
  }

  const handleCopyFeedback = async () => {
    await navigator.clipboard.writeText(buildPlainFeedbackText())
    setCopiedFeedback(true)
    window.setTimeout(() => setCopiedFeedback(false), 1800)
  }

  const handleOpenFeedbackIssue = () => {
    const title = encodeURIComponent(`[Feedback] ${activeSymptomObj.title}`)
    const body = encodeURIComponent(buildPlainFeedbackText())
    const url = `https://github.com/Practical-APM/filo/issues/new?title=${title}&body=${body}`
    void invokeIpc('open_external_link', { url })
  }

  const handleEmailFeedback = () => {
    const subject = encodeURIComponent(`Fi/o v${appVersion} Feedback — ${activeSymptomObj.title}`)
    const body = encodeURIComponent(buildPlainFeedbackText())
    void invokeIpc('open_external_link', {
      url: `mailto:support@filo.app?subject=${subject}&body=${body}`,
    })
  }

  const handleDownloadReceiptJson = () => {
    const payload = {
      generatedAtUtc: new Date().toISOString(),
      symptom: activeSymptomObj.title,
      note: feedbackNote.trim(),
      privacyGuarantee: 'Zero file paths, file names, search queries, or audio bytes included.',
      diagnostics: diagnosticPacket,
    }
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `filo-feedback-receipt-${Date.now()}.json`
    a.click()
    URL.revokeObjectURL(url)
  }

  const handleSendDirectFeedback = async () => {
    setSendingFeedback(true)
    setFeedbackBanner(null)
    try {
      const res = await invokeIpc<{ ok: boolean; referenceId: string; message: string }>(
        'submit_feedback_direct',
        {
          symptomId: selectedSymptom,
          categoryLabel: activeSymptomObj.title,
          note: feedbackNote.trim(),
        },
      )
      setFeedbackBanner({ ok: true, text: res.message })
      setFeedbackNote('')
    } catch (err) {
      setFeedbackBanner({ ok: false, text: String(err) })
    } finally {
      setSendingFeedback(false)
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

              <div className="px-4 py-3.5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2 text-[13.5px] font-medium">
                      <span>Single-Key Reflex Trigger</span>
                      {pCopy.os === 'linux' ? (
                        <span
                          data-testid="cc-single-key-chord-status"
                          className="rounded-full bg-[#F5F2EC] px-2 py-0.5 text-[10.5px] font-medium text-[#57534E]"
                        >
                          Mac &amp; Windows only
                        </span>
                      ) : (
                        reflexMetrics &&
                        (settings.singleKeyTrigger ?? 'right_option') !== 'disabled' &&
                        (reflexMetrics.singleKeyChordSafe !== false ? (
                          <span
                            data-testid="cc-single-key-chord-status"
                            className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]"
                          >
                            Chord-safe hook active
                          </span>
                        ) : (
                          <button
                            type="button"
                            data-testid="cc-single-key-chord-status"
                            onClick={() => void invokeIpc('open_privacy_settings', { pane: 'accessibility' })}
                            className="rounded-full bg-[#FEF3C7] px-2 py-0.5 text-[10.5px] font-medium text-[#B45309] hover:underline"
                          >
                            Grant Accessibility for chord safety
                          </button>
                        ))
                      )}
                    </div>
                    <div className="text-[12px] text-[#8C877E]">
                      {pCopy.os === 'linux'
                        ? 'Single-key modifier wake is not yet supported on Linux Wayland/X11 — use Alt+Space.'
                        : `Hold one modifier key to speak, or tap quickly for text search — keeps ${pCopy.os === 'macos' ? '⌥+Space' : 'Alt+Space'} working too.`}
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5" data-testid="cc-single-key-picker">
                    {[
                      { id: 'right_option', label: pCopy.os === 'macos' ? 'Right ⌥' : 'Right Alt' },
                      { id: 'left_option', label: pCopy.os === 'macos' ? 'Left ⌥' : 'Left Alt' },
                      { id: 'right_command', label: pCopy.os === 'macos' ? 'Right ⌘' : 'Right Ctrl' },
                      { id: 'disabled', label: 'Off' },
                    ].map((opt) => {
                      const linuxLocked = pCopy.os === 'linux' && opt.id !== 'disabled'
                      const active =
                        (pCopy.os === 'linux'
                          ? 'disabled'
                          : settings.singleKeyTrigger ?? 'right_option') === opt.id
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          disabled={linuxLocked}
                          data-testid={`cc-single-key-${opt.id}`}
                          onClick={() => void saveSettings({ singleKeyTrigger: opt.id })}
                          className={`rounded-full px-3 py-1 text-[11.5px] font-medium transition disabled:opacity-45 ${
                            active
                              ? 'bg-[#1D4ED8] text-white'
                              : 'border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] text-[#57534E] hover:text-[#141413]'
                          }`}
                        >
                          {opt.label}
                        </button>
                      )
                    })}
                  </div>
                </div>
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">3-Second Edge Pill for New Drops</div>
                  <div className="text-[12px] text-[#8C877E]">
                    Shows a quiet corner pill when a screenshot or file lands on Desktop or Downloads
                  </div>
                </div>
                <SliderToggle
                  testId="prefs-toggle-ambient-pill"
                  ariaLabel="3-Second Edge Pill for New Drops"
                  accent="green"
                  checked={settings.ambientPillEnabled !== false}
                  onChange={(ambientPillEnabled) => void saveSettings({ ambientPillEnabled })}
                />
              </div>

              {settings.ambientPillEnabled !== false && (
                <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                  <div>
                    <div className="text-[13.5px] font-medium">
                      Index Copied Clipboard Screenshots (Opt-In)
                    </div>
                    <div className="text-[12px] text-[#8C877E]">
                      Saves copied images briefly (auto-deleted after 24h; skips password managers &amp; private windows)
                    </div>
                  </div>
                  <SliderToggle
                    testId="prefs-toggle-clipboard-ocr"
                    ariaLabel="Index Copied Clipboard Screenshots"
                    accent="green"
                    checked={Boolean(settings.clipboardOcrCapture)}
                    onChange={(clipboardOcrCapture) => void saveSettings({ clipboardOcrCapture })}
                  />
                </div>
              )}

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">Developer @filepath Paste Mode</div>
                  <div className="text-[12px] text-[#8C877E]">
                    Pressing Enter in Cursor, VS Code, Windsurf, Zed, or Terminal copies @filepath ({pCopy.pasteShortcut} still copies the file)
                  </div>
                </div>
                <SliderToggle
                  testId="prefs-toggle-ide-at-path"
                  ariaLabel="Developer at-filepath Paste Mode"
                  accent="green"
                  checked={settings.ideAtPathEnabled !== false}
                  onChange={(ideAtPathEnabled) => void saveSettings({ ideAtPathEnabled })}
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
                    Lets {pCopy.pasteShortcut} auto-paste files into apps and ↵ inject directly into
                    open upload dialogs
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

            <div className="flex flex-wrap items-center justify-between gap-2 rounded-[12px] border border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/55 px-4 py-2.5 text-[11.5px] text-[#57534E]">
              <span className="font-medium text-[#141413]">Inside search overlay:</span>
              <div className="flex flex-wrap items-center gap-3 font-mono text-[11px]">
                <span>↵ Copy</span>
                <span>{pCopy.pasteShortcut} Paste / Fill popup</span>
                <span>{pCopy.osLabel === 'macOS' ? '⌘K' : 'Ctrl+K'} Actions &amp; Convert</span>
                <span>{pCopy.osLabel === 'macOS' ? '⌘⇧↵' : 'Ctrl+Shift+↵'} Run &amp; Copy</span>
                <span>{pCopy.snippetShortcut} Copy snippet</span>
                <span>{pCopy.revealShortcut} Show in {pCopy.fileManagerLabel}</span>
              </div>
            </div>

            <button
              type="button"
              onClick={() =>
                void saveSettings({
                  hotkey: pCopy.defaultSearchHotkey,
                  voiceHotkey: pCopy.defaultVoiceHotkey,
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
                    to search every folder across your {pCopy.deviceLabel} without per-folder prompts.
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
                    {perms?.fullDiskAccess
                      ? pCopy.os === 'macos'
                        ? 'Full Mac (skips Library & caches)'
                        : pCopy.os === 'windows'
                          ? 'Full PC (skips AppData & caches)'
                          : 'Full Home (skips .cache)'
                      : 'Default'}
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
                Runs 100% offline on your {pCopy.deviceLabel}. Everyday voice controls up front, advanced engines below.
              </p>
            </div>

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium">
                    <span>Offline Voice Search</span>
                    <span className="font-mono text-[11px] text-[#8C877E]">~126 MB</span>
                    {models?.asrReady && (
                      <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] text-[#15803D]">
                        Ready offline
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    {pCopy.os === 'macos'
                      ? 'Fast speech search with zero cloud calls—works even when Siri is off'
                      : 'Fast speech search with zero cloud calls—runs 100% locally on your device'}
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
                  <div className="text-[13.5px] font-medium">Microphone Input</div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Skips low-clarity Bluetooth speakers when your built-in mic is ready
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
                  <option value="system_default">{pCopy.systemDefaultMic}</option>
                  {audioDevices.map((dev) => (
                    <option key={dev.name} value={dev.name}>
                      {dev.name} ({Math.round(dev.sampleRate / 1000)} kHz{dev.isBluetoothHfp ? ' · BT' : ''})
                    </option>
                  ))}
                </select>
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">Room Noise Cleanup</div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Adapts automatically in quiet rooms and filters background chatter in busy spaces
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

              <div className="px-4 py-3.5 space-y-3">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="flex items-center gap-2 text-[13.5px] font-medium">
                      <span>Screen Context Awareness</span>
                      <span className="rounded-full bg-[#FEF3C7] px-2 py-0.5 text-[10px] font-medium text-[#B45309]">
                        Beta
                      </span>
                      <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] text-[#15803D]">
                        0 MB Idle
                      </span>
                    </div>
                    <div className="mt-0.5 text-[12px] text-[#8C877E]">
                      Checks the active window title in RAM (plus Accessibility text when granted) so phrases like &ldquo;this email&rdquo; rank relevant files higher
                    </div>
                  </div>
                  <SliderToggle
                    testId="cc-toggle-screen-context"
                    ariaLabel="Screen Context Awareness"
                    accent="green"
                    checked={settings.screenContextEnabled !== false}
                    onChange={(screenContextEnabled) => void saveSettings({ screenContextEnabled })}
                  />
                </div>
                {(settings.screenContextBlockedApps?.length ?? 0) > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                    <span className="text-[#8C877E]">Paused apps:</span>
                    {settings.screenContextBlockedApps?.map((appName) => (
                      <button
                        key={appName}
                        type="button"
                        onClick={() =>
                          void saveSettings({
                            screenContextBlockedApps: (settings.screenContextBlockedApps ?? []).filter(
                              (a) => a !== appName,
                            ),
                          })
                        }
                        className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-2 py-0.5 text-[#57534E] hover:text-[#141413]"
                      >
                        <span>{appName}</span>
                        <X className="h-2.5 w-2.5" />
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="px-4 py-3.5 space-y-3">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <div className="flex items-center gap-2 text-[13.5px] font-medium">
                      <span>Hands-Free Wake (&ldquo;Hey Fi/o&rdquo;)</span>
                      <span className="rounded-full bg-[#FEF3C7] px-2 py-0.5 text-[10px] font-medium text-[#B45309]">
                        Beta
                      </span>
                      {settings.handsFreeEnabled && (
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10.5px] font-medium ${
                            handsFreeStatus?.pauseReason
                              ? 'bg-[#FEF3C7] text-[#B45309]'
                              : handsFreeStatus?.active
                                ? 'bg-[#EEF5F0] text-[#15803D]'
                                : 'bg-[#EFF6FF] text-[#1D4ED8]'
                          }`}
                        >
                          {handsFreeStatus?.pauseReason
                            ? handsFreeStatus.pauseReason
                            : handsFreeStatus?.active
                              ? 'Armed on built-in mic'
                              : 'Starting…'}
                        </span>
                      )}
                    </div>
                    <div className="mt-0.5 text-[12px] text-[#8C877E]">
                      Opt-in wake listener (best for brief queries after calibrating 3 samples), automatic call shield, and verbal &ldquo;paste it&rdquo; confirm
                    </div>
                  </div>
                  <SliderToggle
                    testId="cc-toggle-hands-free"
                    ariaLabel="Hands-Free Wake Mode"
                    accent="terracotta"
                    checked={Boolean(settings.handsFreeEnabled)}
                    onChange={(handsFreeEnabled) => {
                      if (handsFreeEnabled && (handsFreeStatus?.sampleCount ?? 0) === 0) {
                        setCalibrationNotice(
                          'Record at least 1 "Hey Fi/o" sample below before turning Hands-Free Wake on.',
                        )
                        return
                      }
                      void saveSettings({ handsFreeEnabled })
                    }}
                  />
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 rounded-[10px] border border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] px-3 py-2.5">
                  <div>
                    <div className="text-[12px] font-medium text-[#141413]">
                      Voiceprint Calibration ({handsFreeStatus?.sampleCount ?? 0}/3 samples)
                    </div>
                    <div className="text-[11px] text-[#8C877E]">
                      {calibrationNotice || 'Say "Hey Fi/o" 3 times so your pronunciation locks accurately without waking for others'}
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      data-testid="cc-record-wake-sample"
                      disabled={calibratingWake}
                      onClick={() => {
                        setCalibratingWake(true)
                        setCalibrationNotice('Listening… say "Hey Fi/o" now')
                        void invokeIpc('capture_wake_calibration_sample').catch((err) => {
                          setCalibratingWake(false)
                          setCalibrationNotice(String(err))
                        })
                      }}
                      className="rounded-full bg-[#1D4ED8] px-3 py-1 text-[11px] font-medium text-white hover:bg-[#1E40AF] disabled:opacity-55"
                    >
                      {calibratingWake
                        ? 'Listening…'
                        : `Record sample ${(handsFreeStatus?.sampleCount ?? 0) % 3 + 1}/3`}
                    </button>
                    {(handsFreeStatus?.sampleCount ?? 0) > 0 && (
                      <button
                        type="button"
                        onClick={() => {
                          setCalibrationNotice(null)
                          void invokeIpc<HandsFreeStatusPayload>('clear_wake_calibration')
                            .then(setHandsFreeStatus)
                            .catch(() => {})
                        }}
                        className="text-[11px] text-[#8C877E] hover:text-[#141413] hover:underline"
                      >
                        Reset
                      </button>
                    )}
                  </div>
                </div>

                {settings.handsFreeEnabled && (
                  <div className="space-y-2.5 pt-1 text-[12px]">
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-[#57534E]">Auto-pause during live calls &amp; meetings</span>
                      <SliderToggle
                        ariaLabel="Auto-pause during live calls"
                        accent="green"
                        checked={settings.handsFreePauseInCalls !== false}
                        onChange={(handsFreePauseInCalls) =>
                          void saveSettings({ handsFreePauseInCalls })
                        }
                      />
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-[#57534E]">Battery saver pause below 20% unplugged</span>
                      <SliderToggle
                        ariaLabel="Battery saver below 20%"
                        accent="green"
                        checked={settings.handsFreeBatterySaver !== false}
                        onChange={(handsFreeBatterySaver) =>
                          void saveSettings({ handsFreeBatterySaver })
                        }
                      />
                    </div>
                    <div className="flex items-center justify-between gap-3">
                      <span className="text-[#57534E]">Soft 40ms chime on wake &amp; paste</span>
                      <SliderToggle
                        ariaLabel="Soft wake chime"
                        accent="green"
                        checked={settings.handsFreeChimeEnabled !== false}
                        onChange={(handsFreeChimeEnabled) =>
                          void saveSettings({ handsFreeChimeEnabled })
                        }
                      />
                    </div>
                  </div>
                )}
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

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white">
              <button
                type="button"
                data-testid="cc-toggle-advanced-engines"
                onClick={() => setShowAdvancedEngines((prev) => !prev)}
                className="flex w-full items-center justify-between px-4 py-3 text-left text-[13px] font-medium text-[#57534E] hover:bg-[#FAF8F5] hover:text-[#141413]"
              >
                <span>Advanced local search &amp; OCR engines</span>
                <span className="font-mono text-[11px] text-[#8C877E]">
                  {showAdvancedEngines ? 'Hide ▴' : 'Show 4 toggles ▾'}
                </span>
              </button>

              {showAdvancedEngines && (
                <div className="divide-y divide-[rgba(20,20,19,0.06)] border-t border-[rgba(20,20,19,0.06)]">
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
                        Matches plain-English descriptions; turn off for pure keyword &amp; cell lookup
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
                      <div className="text-[13.5px] font-medium">Document &amp; Spreadsheet Reader</div>
                      <div className="mt-0.5 text-[12px] text-[#8C877E]">
                        Read-only indexing for PDF, DOCX, CSV, and Excel sheets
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
                        <span className="font-mono text-[11px] text-[#8C877E]">0 MB · Native</span>
                      </div>
                      <div className="mt-0.5 text-[12px] text-[#8C877E]">
                        Reads printed text inside screenshots, receipts, and scanned PDFs offline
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
                        Prefer {pCopy.osLabel} System Dictation
                      </div>
                      <div className="mt-0.5 text-[12px] text-[#8C877E]">
                        Optional OS speech fallback instead of Fi/o&apos;s built-in offline engine
                      </div>
                    </div>
                    <SliderToggle
                      ariaLabel="Prefer Apple System Dictation"
                      checked={settings.useSystemDictation}
                      onChange={(useSystemDictation) => void saveSettings({ useSystemDictation })}
                    />
                  </div>
                </div>
              )}
            </div>
          </section>
        )}

        {tab === 'safety' && settings && (
          <section className="space-y-5">
            <div>
              <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                Safety &amp; Personal Aliases
              </h2>
              <p className="mt-1 text-[13px] text-[#57534E]">
                Protect credential files automatically, choose whether to preview before pasting, and
                manage your personal voice nicknames.
              </p>
            </div>

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium">
                    <span>Sensitive-File Vault Exclusion</span>
                    <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                      {settings.sensitiveGuardrailEnabled !== false ? 'Protected' : 'Off'}
                    </span>
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Blocks <code className="font-mono">.ssh</code>, <code className="font-mono">Keychain</code>,{' '}
                    <code className="font-mono">Passwords</code>, <code className="font-mono">*credentials*</code>,{' '}
                    <code className="font-mono">*secret*</code>, <code className="font-mono">*seed*</code>, and{' '}
                    <code className="font-mono">.pem/.kdbx</code> files from both search results and AI MCP tools
                  </div>
                </div>
                <SliderToggle
                  testId="cc-toggle-guardrail"
                  ariaLabel="Sensitive-File Vault Exclusion"
                  accent="green"
                  checked={settings.sensitiveGuardrailEnabled !== false}
                  onChange={(sensitiveGuardrailEnabled) =>
                    void saveSettings({ sensitiveGuardrailEnabled })
                  }
                />
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div>
                  <div className="text-[13.5px] font-medium">
                    Confirm Preview Card Before Paste / Insert
                  </div>
                  <div className="mt-0.5 text-[12px] text-[#8C877E]">
                    Shows filename, size, modified date &amp; local transform buttons on Enter before pasting into an app
                  </div>
                </div>
                <SliderToggle
                  testId="cc-toggle-confirm-buffer"
                  ariaLabel="Confirm Preview Card Before Paste"
                  checked={Boolean(settings.confirmBeforeInsert)}
                  onChange={(confirmBeforeInsert) => void saveSettings({ confirmBeforeInsert })}
                />
              </div>

              <div className="px-4 py-3.5">
                <div className="text-[13px] font-medium text-[#141413]">Custom Blocked Keywords</div>
                <div className="mt-0.5 text-[12px] text-[#8C877E]">
                  Any filename or path containing these words stays hidden when the guardrail is active.
                </div>
                <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                  {(settings.customBlockedTerms ?? []).map((term) => (
                    <span
                      key={term}
                      className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-2.5 py-0.5 text-[11.5px] text-[#141413]"
                    >
                      <span>{term}</span>
                      <button
                        type="button"
                        onClick={() =>
                          void saveSettings({
                            customBlockedTerms: (settings.customBlockedTerms ?? []).filter(
                              (t) => t !== term,
                            ),
                          })
                        }
                        className="text-[#8C877E] hover:text-[#141413]"
                      >
                        ×
                      </button>
                    </span>
                  ))}
                  <input
                    data-testid="cc-blocked-term-input"
                    type="text"
                    value={blockedTermDraft}
                    onChange={(e) => setBlockedTermDraft(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault()
                        const clean = blockedTermDraft.trim()
                        if (clean.length < 2) return
                        const next = Array.from(
                          new Set([...(settings.customBlockedTerms ?? []), clean]),
                        )
                        setBlockedTermDraft('')
                        void saveSettings({ customBlockedTerms: next })
                      }
                    }}
                    placeholder="Add keyword (e.g. tax_return)…"
                    className="min-w-[180px] rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1 text-[12px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
                  />
                  <button
                    type="button"
                    data-testid="cc-blocked-term-add"
                    onClick={() => {
                      const clean = blockedTermDraft.trim()
                      if (clean.length < 2) return
                      const next = Array.from(
                        new Set([...(settings.customBlockedTerms ?? []), clean]),
                      )
                      setBlockedTermDraft('')
                      void saveSettings({ customBlockedTerms: next })
                    }}
                    className="rounded-full bg-[#141413] px-3 py-1 text-[11.5px] font-medium text-[#FAF8F5]"
                  >
                    Block
                  </button>
                </div>
              </div>
            </div>

            <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white">
              <div className="flex items-center justify-between border-b border-[rgba(20,20,19,0.06)] bg-[#FAF8F5] px-4 py-2.5">
                <div className="flex items-center gap-1.5 text-[12px] font-medium text-[#141413]">
                  <Tag className="h-3.5 w-3.5 text-[#1D4ED8]" />
                  <span>Personal Voice Dictionary &amp; Pinned Aliases</span>
                </div>
                <span className="font-mono text-[11px] text-[#8C877E]">
                  {fileAliases.length} saved
                </span>
              </div>

              {/* Direct Alias Composer straight inside Command Center */}
              <div className="space-y-2.5 border-b border-[rgba(20,20,19,0.06)] bg-[#FAF8F5]/45 px-4 py-3.5">
                {selectedAliasFile ? (
                  <div className="flex flex-wrap items-center justify-between gap-2 rounded-[10px] border border-[#1D4ED8]/25 bg-[#EFF6FF]/65 px-3 py-2">
                    <div className="min-w-0">
                      <div className="truncate text-[12.5px] font-medium text-[#141413]">
                        {selectedAliasFile.filename}
                      </div>
                      <div className="truncate font-mono text-[10.5px] text-[#57534E]">
                        {selectedAliasFile.uri}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => setSelectedAliasFile(null)}
                      aria-label="Clear selected file"
                      className="rounded-full p-1 text-[#57534E] hover:bg-white hover:text-[#141413]"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ) : (
                  <div className="space-y-1.5">
                    <div className="flex items-center gap-2">
                      <div className="relative flex-1">
                        <Search className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2 text-[#8C877E]" />
                        <input
                          data-testid="cc-alias-search-input"
                          type="text"
                          value={aliasSearchQuery}
                          onChange={(e) => {
                            setAliasSearchQuery(e.target.value)
                            setAliasFormError(null)
                          }}
                          placeholder="Search indexed files (or browse any file)…"
                          className="w-full rounded-full border border-[rgba(20,20,19,0.12)] bg-white py-1.5 pr-3 pl-8 text-[12px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
                        />
                      </div>
                      <button
                        type="button"
                        data-testid="cc-alias-browse-btn"
                        onClick={() => void handleBrowseAliasFile()}
                        className="inline-flex shrink-0 items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1.5 text-[11.5px] font-medium text-[#141413] hover:border-[#1D4ED8] hover:text-[#1D4ED8]"
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                        Browse File…
                      </button>
                    </div>
                    {aliasFileHits.length > 0 && (
                      <div className="flex flex-wrap gap-1.5 pt-0.5">
                        {aliasFileHits.slice(0, 4).map((hit, idx) => (
                          <button
                            key={hit.fileId}
                            type="button"
                            data-testid={`cc-alias-pick-${idx}`}
                            onClick={() => {
                              setSelectedAliasFile(hit)
                              setAliasFormError(null)
                            }}
                            className="inline-flex max-w-[240px] items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.1)] bg-white px-2.5 py-1 text-[11px] text-[#141413] hover:border-[#1D4ED8] hover:bg-[#EFF6FF]/60"
                            title={hit.uri}
                          >
                            <span className="truncate font-medium">{hit.filename}</span>
                            <span className="shrink-0 font-mono text-[10px] text-[#8C877E]">
                              .{hit.extension || 'file'}
                            </span>
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                )}

                <div className="flex items-center gap-2">
                  <input
                    data-testid="cc-alias-phrase-input"
                    type="text"
                    value={aliasPhraseDraft}
                    onChange={(e) => {
                      setAliasPhraseDraft(e.target.value)
                      setAliasFormError(null)
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        e.preventDefault()
                        void handleCreateAlias()
                      }
                    }}
                    placeholder='Voice nickname (e.g. "my PAN card", "Q4 deck")'
                    className="min-w-0 flex-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-3.5 py-1.5 text-[12px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
                  />
                  <button
                    type="button"
                    data-testid="cc-alias-save-btn"
                    disabled={savingAlias}
                    onClick={() => void handleCreateAlias()}
                    className="shrink-0 rounded-full bg-[#141413] px-4 py-1.5 text-[12px] font-medium text-[#FAF8F5] transition hover:bg-[#1D4ED8] disabled:opacity-50"
                  >
                    {savingAlias ? 'Pinning…' : 'Pin Alias'}
                  </button>
                </div>

                {aliasFormError && (
                  <div className="text-[11.5px] text-[#B45309]">{aliasFormError}</div>
                )}
              </div>

              {fileAliases.length === 0 ? (
                <div className="px-4 py-5 text-[12.5px] leading-[1.55] text-[#8C877E]">
                  No pinned aliases yet. Pick or search a file above to teach Fi/o nicknames like
                  &ldquo;my PAN card&rdquo; or &ldquo;Q4 deck&rdquo;, or press{' '}
                  <strong className="font-medium text-[#141413]">
                    {pCopy.osLabel === 'macOS' ? '⌘K' : 'Ctrl+K'}
                  </strong>{' '}
                  inside the search bar anytime.
                </div>
              ) : (
                <div className="divide-y divide-[rgba(20,20,19,0.06)]">
                  {fileAliases.map((row) => (
                    <div
                      key={row.id}
                      data-testid="cc-alias-row"
                      className="flex items-center justify-between gap-3 px-4 py-3 text-[12.5px]"
                    >
                      <div className="min-w-0 flex-1">
                        {editingAliasId === row.id ? (
                          <div className="flex items-center gap-2">
                            <input
                              data-testid="cc-alias-edit-input"
                              type="text"
                              value={editingAliasDraft}
                              onChange={(e) => setEditingAliasDraft(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === 'Enter') {
                                  e.preventDefault()
                                  void handleSaveEditedAlias(row)
                                } else if (e.key === 'Escape') {
                                  setEditingAliasId(null)
                                }
                              }}
                              autoFocus
                              className="w-48 rounded-full border border-[#1D4ED8] bg-white px-2.5 py-0.5 text-[11.5px] text-[#141413] focus:outline-none"
                            />
                            <button
                              type="button"
                              data-testid="cc-alias-edit-save"
                              onClick={() => void handleSaveEditedAlias(row)}
                              className="inline-flex items-center gap-1 rounded-full bg-[#1D4ED8] px-2.5 py-0.5 text-[11px] font-medium text-white"
                            >
                              <Check className="h-3 w-3" /> Save
                            </button>
                            <button
                              type="button"
                              onClick={() => setEditingAliasId(null)}
                              className="text-[11px] text-[#8C877E] hover:text-[#141413]"
                            >
                              Cancel
                            </button>
                          </div>
                        ) : (
                          <div className="flex items-center gap-2">
                            <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[11px] font-medium text-[#1D4ED8]">
                              {row.alias}
                            </span>
                            <span className="truncate font-medium text-[#141413]">
                              {row.filename}
                            </span>
                          </div>
                        )}
                        <div className="mt-0.5 truncate font-mono text-[11px] text-[#8C877E]">
                          {row.uri}
                        </div>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        <button
                          type="button"
                          data-testid="cc-alias-edit-btn"
                          title="Rename voice alias"
                          onClick={() => {
                            setEditingAliasId(row.id)
                            setEditingAliasDraft(row.alias)
                          }}
                          className="rounded p-1 text-[#8C877E] hover:bg-[#FAF8F5] hover:text-[#141413]"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Remove alias"
                          onClick={() =>
                            void invokeIpc<boolean>('remove_file_alias', {
                              fileId: row.fileId,
                              alias: row.alias,
                            }).then(() =>
                              setFileAliases((prev) => prev.filter((item) => item.id !== row.id)),
                            )
                          }
                          className="rounded p-1 text-[#8C877E] hover:bg-[#FAF8F5] hover:text-[#1D4ED8]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Silently Learned Aliases & Team Pack Export/Import */}
            <div className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="text-[14px] font-medium text-[#141413]">
                    Silently Learned Nicknames &amp; Team Pack
                  </div>
                  <div className="text-[12px] text-[#8C877E]">
                    When you search and pick the same file twice, Fi/o remembers it locally. Share a
                    portable <span className="font-mono">.filo-aliases.json</span> map with zero raw files.
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    data-testid="cc-export-team-pack"
                    onClick={() => {
                      void invokeIpc<string>('export_team_alias_pack_json', {
                        packName: 'Team Shortcuts',
                      })
                        .then((json) => {
                          void navigator.clipboard?.writeText(json).catch(() => {})
                          const blob = new Blob([json], { type: 'application/json' })
                          const url = URL.createObjectURL(blob)
                          const a = document.createElement('a')
                          a.href = url
                          a.download = 'filo-team.filo-aliases.json'
                          a.click()
                          URL.revokeObjectURL(url)
                          setTeamPackNotice('Exported & copied .filo-aliases.json pack (metadata-only)')
                        })
                        .catch((err) => setTeamPackNotice(String(err)))
                    }}
                    className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1 text-[11.5px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
                  >
                    <Download className="h-3 w-3" /> Export &amp; Copy Pack
                  </button>
                  <label className="inline-flex cursor-pointer items-center gap-1 rounded-full bg-[#141413] px-3 py-1 text-[11.5px] font-medium text-white hover:bg-[#1D4ED8]">
                    <ArrowDownToLine className="h-3 w-3" /> Import Pack
                    <input
                      type="file"
                      accept=".json,.filo-aliases.json"
                      className="hidden"
                      onChange={(e) => {
                        const file = e.target.files?.[0]
                        if (!file) return
                        void file.text().then((jsonText) =>
                          invokeIpc<TeamAliasImportReport>('import_team_alias_pack_json', {
                            jsonText,
                          })
                            .then((rep) => {
                              setTeamPackNotice(
                                `Imported ${rep.imported} team aliases (${rep.unmatched.length} files not on this machine, ${rep.skippedSensitive} sensitive skipped).`,
                              )
                              return invokeIpc<FileAliasRecord[]>('list_file_aliases').then(setFileAliases)
                            })
                            .catch((err) => setTeamPackNotice(String(err))),
                        )
                      }}
                    />
                  </label>
                </div>
              </div>

              {teamPackNotice && (
                <div
                  data-testid="cc-team-pack-notice"
                  className="rounded-[8px] bg-[#EFF6FF] px-3 py-1.5 text-[11.5px] text-[#1D4ED8]"
                >
                  {teamPackNotice}
                </div>
              )}

              {learnedAliases.length === 0 ? (
                <div className="rounded-[10px] bg-[#FAF8F5] px-3 py-2 text-[12px] text-[#8C877E]">
                  No auto-learned shortcuts yet — search a phrase and pick the same file twice to train it.
                </div>
              ) : (
                <div className="divide-y divide-[rgba(20,20,19,0.06)] rounded-[10px] border border-[rgba(20,20,19,0.06)]">
                  {learnedAliases.slice(0, 8).map((row) => (
                    <div
                      key={`${row.queryNorm}:${row.fileId}`}
                      className="flex items-center justify-between gap-2 px-3 py-2 text-[12px]"
                    >
                      <div className="min-w-0">
                        <span className="rounded-full bg-[#F2EFE9] px-2 py-0.5 font-mono text-[11px] text-[#141413]">
                          {row.queryNorm}
                        </span>{' '}
                        <span className="font-medium text-[#141413]">{row.filename}</span>{' '}
                        <span className="text-[11px] text-[#8C877E]">
                          · {row.confirmCount} picks
                        </span>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() =>
                            void invokeIpc<FileAliasRecord[]>('promote_learned_alias', {
                              queryNorm: row.queryNorm,
                              fileId: row.fileId,
                            }).then((aliases) => {
                              setFileAliases(aliases)
                              setLearnedAliases((prev) =>
                                prev.filter(
                                  (x) =>
                                    !(x.queryNorm === row.queryNorm && x.fileId === row.fileId),
                                ),
                              )
                            })
                          }
                          className="rounded-full border border-[rgba(20,20,19,0.12)] px-2.5 py-0.5 text-[11px] font-medium text-[#1D4ED8] hover:bg-[#EFF6FF]"
                        >
                          Promote
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            void invokeIpc<boolean>('remove_learned_alias', {
                              queryNorm: row.queryNorm,
                              fileId: row.fileId,
                            }).then(() =>
                              setLearnedAliases((prev) =>
                                prev.filter(
                                  (x) =>
                                    !(x.queryNorm === row.queryNorm && x.fileId === row.fileId),
                                ),
                              ),
                            )
                          }
                          className="rounded p-1 text-[#8C877E] hover:text-[#141413]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Learned Voice Corrections */}
            <div
              data-testid="cc-voice-corrections-card"
              className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4 space-y-3"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="text-[14px] font-medium text-[#141413]">
                    Auto-Learned Voice Word Fixes
                  </div>
                  <div className="text-[12px] text-[#8C877E]">
                    Activates only after a misheard word resolves cleanly twice. Remove or reset any swap anytime.
                  </div>
                </div>
                {voiceCorrections.length > 0 && (
                  <button
                    type="button"
                    data-testid="cc-clear-voice-corrections"
                    onClick={() =>
                      void invokeIpc<number>('clear_voice_corrections')
                        .then(() => setVoiceCorrections([]))
                        .catch(() => {})
                    }
                    className="rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1 text-[11.5px] font-medium text-[#57534E] hover:text-[#141413]"
                  >
                    Reset all
                  </button>
                )}
              </div>
              {voiceCorrections.length === 0 ? (
                <div className="rounded-[10px] bg-[#FAF8F5] px-3 py-2 text-[12px] text-[#8C877E]">
                  No learned voice swaps yet — requires 2 separate voice confirmations before applying.
                </div>
              ) : (
                <div className="divide-y divide-[rgba(20,20,19,0.06)] rounded-[10px] border border-[rgba(20,20,19,0.06)]">
                  {voiceCorrections.slice(0, 10).map((row) => (
                    <div
                      key={`${row.heardNorm}:${row.targetTerm}`}
                      className="flex items-center justify-between gap-2 px-3 py-2 text-[12px]"
                    >
                      <div className="min-w-0 flex items-center gap-2">
                        <span className="rounded-full bg-[#FEF2F2] px-2 py-0.5 font-mono text-[11px] text-[#B91C1C]">
                          {row.heardNorm}
                        </span>
                        <span className="text-[#8C877E]">→</span>
                        <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 font-mono text-[11px] text-[#15803D]">
                          {row.targetTerm}
                        </span>
                        <span className="text-[11px] text-[#8C877E]">
                          · {row.confirmCount} confirm{row.confirmCount === 1 ? '' : 's'}
                          {row.confirmCount < 2 ? ' (pending 2nd pick)' : ' (active)'}
                        </span>
                      </div>
                      <button
                        type="button"
                        data-testid={`cc-remove-vc-${row.heardNorm}`}
                        title="Remove learned voice fix"
                        onClick={() =>
                          void invokeIpc<boolean>('remove_voice_correction', {
                            heardNorm: row.heardNorm,
                            targetTerm: row.targetTerm,
                          }).then(() =>
                            setVoiceCorrections((prev) =>
                              prev.filter(
                                (x) =>
                                  !(
                                    x.heardNorm === row.heardNorm &&
                                    x.targetTerm === row.targetTerm
                                  ),
                              ),
                            ),
                          )
                        }
                        className="rounded p-1 text-[#8C877E] hover:text-[#141413]"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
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

            {folders && folders.activeRoots.length > 0 && (
              <div
                data-testid="cc-mcp-folder-scope"
                className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4"
              >
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <div className="text-[13.5px] font-medium text-[#141413]">
                      MCP Folder Scope (Least-Privilege)
                    </div>
                    <div className="text-[12px] text-[#8C877E]">
                      {(settings.mcpAllowedFolders?.length ?? 0) === 0
                        ? 'Currently sharing all indexed folders with connected AI tools.'
                        : `Restricted to ${settings.mcpAllowedFolders?.length} selected folder(s).`}
                    </div>
                  </div>
                  {(settings.mcpAllowedFolders?.length ?? 0) > 0 && (
                    <button
                      type="button"
                      onClick={() =>
                        void invokeIpc<string[]>('set_mcp_allowed_folders', { folders: [] }).then(
                          (updated) =>
                            setSettings((prev) =>
                              prev ? { ...prev, mcpAllowedFolders: updated } : prev,
                            ),
                        )
                      }
                      className="text-[12px] font-medium text-[#1D4ED8] hover:underline"
                    >
                      Allow all indexed
                    </button>
                  )}
                </div>
                <div className="mt-3 flex flex-wrap gap-2">
                  {folders.activeRoots.map((root) => {
                    const checked = (settings.mcpAllowedFolders ?? []).includes(root)
                    return (
                      <button
                        key={root}
                        type="button"
                        data-testid={`mcp-scope-pill-${root}`}
                        onClick={() => void handleToggleMcpFolder(root)}
                        className={`rounded-full border px-3 py-1 font-mono text-[11.5px] transition ${
                          checked
                            ? 'border-[#1D4ED8] bg-[#EFF6FF] font-medium text-[#1D4ED8]'
                            : 'border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] text-[#57534E] hover:border-[rgba(20,20,19,0.28)]'
                        }`}
                      >
                        {checked ? '✓ ' : ''}
                        {root}
                      </button>
                    )
                  })}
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
                    Signed app updates fetched cleanly in-app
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
                      Could not fetch update feed ({updateCheck.error}). You are running v
                      {updateCheck.currentVersion}.
                    </div>
                  ) : (
                    <div className="text-[#15803D]">
                      Fi/o v{updateCheck.currentVersion} is up to date.
                    </div>
                  )}
                  {installingUpdate && updateProgress && (
                    <div className="mt-3">
                      <div className="flex justify-between font-mono text-[11px] text-[#57534E]">
                        <span>Downloading release bundle…</span>
                        <span>
                          {(updateProgress.downloaded / (1024 * 1024)).toFixed(1)} MB
                          {updateProgress.total
                            ? ` / ${(updateProgress.total / (1024 * 1024)).toFixed(1)} MB`
                            : ''}
                        </span>
                      </div>
                      <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-[#E5E0D8]">
                        <div
                          className="h-full bg-[#1D4ED8] transition-all"
                          style={{
                            width: `${
                              updateProgress.total
                                ? Math.min(
                                    100,
                                    Math.round(
                                      (updateProgress.downloaded / updateProgress.total) * 100,
                                    ),
                                  )
                                : 40
                            }%`,
                          }}
                        />
                      </div>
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
                Account &amp; Privacy
              </h2>
              <p className="mt-1 text-[13px] text-[#57534E]">
                Optional profile and opt-in anonymous speed health. Files stay 100% local.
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
                {(oauthCaps.githubConfigured || oauthCaps.googleConfigured) ? (
                  <div className="grid grid-cols-2 gap-3">
                    {oauthCaps.githubConfigured && (
                      <button
                        type="button"
                        onClick={() => void invokeIpc('start_oauth_login', { provider: 'github' })}
                        className="flex items-center justify-center gap-2 rounded-[12px] border border-[rgba(20,20,19,0.12)] bg-white py-2.5 text-[13px] font-medium hover:bg-[#FAF8F5]"
                      >
                        <Github className="h-4 w-4" /> Continue with GitHub
                      </button>
                    )}
                    {oauthCaps.googleConfigured && (
                      <button
                        type="button"
                        onClick={() => void invokeIpc('start_oauth_login', { provider: 'google' })}
                        className="flex items-center justify-center gap-2 rounded-[12px] border border-[rgba(20,20,19,0.12)] bg-white py-2.5 text-[13px] font-medium hover:bg-[#FAF8F5]"
                      >
                        <span className="font-mono font-semibold text-[#1D4ED8]">G</span> Continue
                        with Google
                      </button>
                    )}
                  </div>
                ) : (
                  <div
                    data-testid="cc-oauth-offline-note"
                    className="rounded-[12px] border border-[rgba(20,20,19,0.08)] bg-[#F2EFE9]/65 px-4 py-2.5 text-[12px] text-[#57534E]"
                  >
                    Cloud sign-in (GitHub / Google) is off in standalone offline builds. Create a
                    private Local Profile below with zero cloud dependency.
                  </div>
                )}

                {deviceCode && (
                  <div
                    data-testid="cc-device-code-card"
                    className="flex items-center justify-between gap-3 rounded-[12px] border border-[#1D4ED8]/25 bg-[#EFF6FF] px-4 py-3 text-[12.5px]"
                  >
                    <div>
                      <div className="font-medium text-[#141413]">
                        Enter code on {deviceCode.provider}:{' '}
                        <span className="font-mono font-semibold text-[#1D4ED8]">
                          {deviceCode.userCode}
                        </span>
                      </div>
                      <div className="text-[11.5px] text-[#57534E]">
                        {deviceCode.verificationUri}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => void navigator.clipboard.writeText(deviceCode.userCode)}
                      className="rounded-full bg-[#1D4ED8] px-3 py-1 text-[11.5px] font-medium text-white"
                    >
                      Copy Code
                    </button>
                  </div>
                )}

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

            {/* Calm Local Impact & Soft-Metered Weekly Plan */}
            {(impactSummary || quotaStatus) && (
              <div className="space-y-4">
                {impactSummary && (
                  <div
                    data-testid="cc-impact-summary"
                    className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4 space-y-3"
                  >
                    <div className="flex items-center justify-between">
                      <div>
                        <div className="text-[14px] font-medium text-[#141413]">
                          Your Local Impact (100% On-Device)
                        </div>
                        <div className="text-[11.5px] text-[#8C877E]">
                          Always visible to you — calculated strictly from local usage on this device.
                        </div>
                      </div>
                      <span className="rounded-full bg-[#EEF5F0] px-2.5 py-0.5 font-mono text-[11px] font-medium text-[#15803D]">
                        {impactSummary.weeklyGrabs} grabs this week
                      </span>
                    </div>
                    <div className="grid grid-cols-5 gap-2.5 rounded-[10px] bg-[#FAF8F5] p-3 text-[12px]">
                      <div>
                        <div className="text-[#8C877E]">Total Grabs</div>
                        <div className="mt-0.5 font-mono font-semibold text-[#141413]">
                          {impactSummary.totalGrabs}
                        </div>
                      </div>
                      <div>
                        <div className="text-[#8C877E]">Top-1 · Top-2</div>
                        <div className="mt-0.5 font-mono font-semibold text-[#15803D]">
                          {impactSummary.top1RatePct ?? impactSummary.top2RatePct}% · {impactSummary.top2RatePct}%
                        </div>
                      </div>
                      <div>
                        <div className="text-[#8C877E]">Auto-Paste</div>
                        <div className="mt-0.5 font-mono font-semibold text-[#141413]">
                          {impactSummary.pasteAttempts > 0
                            ? `${impactSummary.pasteSuccessRatePct}%`
                            : 'Ready'}
                        </div>
                      </div>
                      <div>
                        <div className="text-[#8C877E]">OCR Finds</div>
                        <div className="mt-0.5 font-mono font-semibold text-[#1D4ED8]">
                          {impactSummary.ocrHitsCount}
                        </div>
                      </div>
                      <div>
                        <div className="text-[#8C877E]">Sheet Opens Saved</div>
                        <div className="mt-0.5 font-mono font-semibold text-[#141413]">
                          {impactSummary.excelSkipsEstimate}
                        </div>
                      </div>
                    </div>
                  </div>
                )}

                {quotaStatus && (
                  <div
                    data-testid="cc-weekly-quota"
                    className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4 space-y-3"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <div className="flex items-center gap-2 text-[14px] font-medium text-[#141413]">
                          <span>Weekly Deep Allowance</span>
                          <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
                            {quotaStatus.tier === 'pro'
                              ? 'Pro Key Active'
                              : quotaStatus.tier === 'referral_pro'
                                ? `Referral Pro (${quotaStatus.bonusProDays}d left)`
                                : 'Early Access Preview'}
                          </span>
                        </div>
                        <div className="text-[11.5px] text-[#8C877E]">
                          Filename search &amp; Just-Landed are unlimited forever. {quotaStatus.weeklyDeepUsed}/
                          {quotaStatus.weeklyDeepLimit} deep voice, OCR &amp; convert actions ({quotaStatus.resetsHint}).
                        </div>
                      </div>
                      <span className="font-mono text-[11.5px] text-[#57534E]">
                        Pro: {quotaStatus.pricingGlobalUsd} · {quotaStatus.pricingIndiaInr}
                      </span>
                    </div>

                    <div className="h-2 w-full overflow-hidden rounded-full bg-[#EFECE5]">
                      <div
                        className="h-full rounded-full bg-[#1D4ED8] transition-all"
                        style={{
                          width: `${Math.min(
                            100,
                            Math.round(
                              (quotaStatus.weeklyDeepUsed / Math.max(1, quotaStatus.weeklyDeepLimit)) *
                                100,
                            ),
                          )}%`,
                        }}
                      />
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-[10px] bg-[#FAF8F5] px-3 py-2 text-[12px]">
                      <div>
                        <span className="font-medium text-[#141413]">
                          Referral Code {quotaStatus.referralCode}
                        </span>{' '}
                        <span className="text-[#8C877E]">
                          · {quotaStatus.referralGrabsProgress}/{quotaStatus.referralGrabsTarget} real grabs to unlock 30 days Pro
                        </span>
                      </div>
                      <button
                        type="button"
                        data-testid="cc-claim-referral"
                        disabled={
                          quotaStatus.referralUnlocked ||
                          quotaStatus.referralGrabsProgress < quotaStatus.referralGrabsTarget
                        }
                        onClick={() =>
                          void invokeIpc<QuotaStatus>('claim_activation_referral', {
                            friendCode: null,
                          })
                            .then((q) => {
                              setQuotaStatus(q)
                              setLicenseNotice('30 days of Pro unlocked via 10 real grabs!')
                            })
                            .catch((err) => setLicenseNotice(String(err)))
                        }
                        className="rounded-full bg-[#141413] px-3 py-1 text-[11px] font-medium text-white disabled:opacity-40"
                      >
                        {quotaStatus.referralUnlocked ? '30d Pro Claimed' : 'Unlock 30d Pro'}
                      </button>
                    </div>

                    <div className="flex items-center gap-2">
                      <input
                        data-testid="cc-offline-pro-key"
                        type="text"
                        value={proKeyDraft}
                        onChange={(e) => setProKeyDraft(e.target.value)}
                        placeholder="Enter offline Pro key (FILO-PRO-...)"
                        className="min-w-0 flex-1 rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3.5 py-1.5 font-mono text-[12px] text-[#141413] focus:border-[#1D4ED8] focus:outline-none"
                      />
                      <button
                        type="button"
                        data-testid="cc-activate-pro-key"
                        onClick={() =>
                          void invokeIpc<QuotaStatus>('activate_offline_pro_key', {
                            key: proKeyDraft,
                          })
                            .then((q) => {
                              setQuotaStatus(q)
                              setProKeyDraft('')
                              setLicenseNotice('Offline Pro license activated.')
                            })
                            .catch((err) => setLicenseNotice(String(err)))
                        }
                        className="shrink-0 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
                      >
                        Activate Key
                      </button>
                    </div>
                    {licenseNotice && (
                      <div className="text-[11.5px] text-[#1D4ED8]">{licenseNotice}</div>
                    )}
                  </div>
                )}
              </div>
            )}

            {settings && (
              <div className="overflow-hidden rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
                <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                  <div>
                    <div className="flex items-center gap-2 text-[13.5px] font-medium text-[#141413]">
                      <ShieldCheck className="h-4 w-4 text-[#15803D]" />
                      <span>Local Speed &amp; Health Counters (Opt-In)</span>
                    </div>
                    <div className="mt-0.5 text-[12px] text-[#8C877E]">
                      Tracks wake speed and successful drops on this device only. Never records
                      filenames, paths, search text, or voice audio.
                    </div>
                  </div>
                  <SliderToggle
                    testId="cc-toggle-telemetry"
                    ariaLabel="Local Speed and Health Counters"
                    accent="green"
                    checked={settings.telemetryOptIn}
                    onChange={(telemetryOptIn) =>
                      void saveSettings({ telemetryOptIn }).then(() =>
                        invokeIpc<LocalReflexStats>('get_local_reflex_stats')
                          .then(setReflexStats)
                          .catch(() => {}),
                      )
                    }
                  />
                </div>

                {settings.telemetryOptIn && reflexStats && (
                  <div
                    data-testid="cc-reflex-stats-panel"
                    className="grid grid-cols-3 gap-3 bg-[#FAF8F5] px-4 py-3 text-[12px]"
                  >
                    <div>
                      <div className="text-[#8C877E]">Wakes / Drops</div>
                      <div className="mt-0.5 font-mono font-semibold text-[#141413]">
                        {reflexStats.hotkeyWakeCount} / {reflexStats.dropCount}
                      </div>
                    </div>
                    <div>
                      <div className="text-[#8C877E]">Avg Wake Speed</div>
                      <div className="mt-0.5 font-mono font-semibold text-[#15803D]">
                        {(reflexStats.avgWakeUs / 1000).toFixed(2)} ms
                      </div>
                    </div>
                    <div>
                      <div className="text-[#8C877E]">Last Search-to-Drop</div>
                      <div className="mt-0.5 font-mono font-semibold text-[#1D4ED8]">
                        {reflexStats.lastSearchToDropMs} ms
                      </div>
                    </div>
                  </div>
                )}
              </div>
            )}
          </section>
        )}

        {tab === 'feedback' && (
          <section data-testid="cc-feedback-section" className="space-y-5">
            <div>
              <h2 className="font-editorial text-[28px] leading-[1.1] tracking-[-0.02em]">
                Tell Fi/o What Happened
              </h2>
              <p className="mt-1 text-[13px] text-[#57534E]">
                No technical jargon needed. Pick what felt off and preview every detail before
                sending.
              </p>
            </div>

            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              {SYMPTOM_CARDS.map((card) => {
                const active = selectedSymptom === card.id
                return (
                  <button
                    key={card.id}
                    type="button"
                    data-testid={`feedback-symptom-${card.id}`}
                    onClick={() => setSelectedSymptom(card.id)}
                    className={`rounded-[12px] border p-3 text-left transition ${
                      active
                        ? 'border-[#1D4ED8] bg-[#EFF6FF]/75'
                        : 'border-[rgba(20,20,19,0.09)] bg-white hover:border-[rgba(20,20,19,0.22)]'
                    }`}
                  >
                    <div className="text-[13px] font-medium text-[#141413]">{card.title}</div>
                    <div className="mt-0.5 text-[11.5px] text-[#8C877E]">{card.subtitle}</div>
                  </button>
                )
              })}
            </div>

            <div className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-white p-4">
              <label
                htmlFor="cc-feedback-note"
                className="block text-[12.5px] font-medium text-[#141413]"
              >
                What were you trying to do? (1 sentence is plenty)
              </label>
              <textarea
                id="cc-feedback-note"
                data-testid="cc-feedback-note"
                rows={3}
                value={feedbackNote}
                onChange={(e) => setFeedbackNote(e.target.value)}
                placeholder="Example: I asked for my tax receipt screenshot while writing an email, and nothing showed up."
                className="mt-2 w-full rounded-[10px] border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-2 text-[13px] text-[#141413] placeholder:text-[#8C877E] focus:border-[#1D4ED8] focus:outline-none"
              />

              <div className="mt-3 rounded-[10px] border border-[rgba(20,20,19,0.07)] bg-[#FAF8F5] px-3.5 py-2.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-[12px] font-medium text-[#15803D]">
                    <ShieldCheck className="h-4 w-4 shrink-0" />
                    <span>Privacy-Safe Technical Receipt · Zero filenames or search words</span>
                  </div>
                  <button
                    type="button"
                    data-testid="cc-toggle-receipt"
                    onClick={() => setShowReceipt((prev) => !prev)}
                    className="text-[11.5px] font-medium text-[#1D4ED8] hover:underline"
                  >
                    {showReceipt ? 'Hide details' : 'Preview what is included'}
                  </button>
                </div>

                {showReceipt && (
                  <pre
                    data-testid="cc-diagnostic-preview"
                    className="mt-2.5 overflow-x-auto rounded-[8px] bg-[#141413] p-3 font-mono text-[11px] leading-[1.55] text-[#FAF8F5]"
                  >
                    {buildPlainFeedbackText()}
                  </pre>
                )}
              </div>

              <div className="mt-4 flex flex-wrap items-center gap-2.5">
                <button
                  type="button"
                  data-testid="cc-feedback-direct"
                  disabled={sendingFeedback}
                  onClick={() => void handleSendDirectFeedback()}
                  className="inline-flex items-center gap-1.5 rounded-full bg-[#1D4ED8] px-4 py-1.5 text-[12.5px] font-medium text-white hover:bg-[#1E40AF] disabled:opacity-55"
                >
                  <MessageSquarePlus className="h-3.5 w-3.5" />
                  {sendingFeedback ? 'Sending…' : 'Send Feedback Directly'}
                </button>
                <button
                  type="button"
                  data-testid="cc-feedback-github"
                  onClick={handleOpenFeedbackIssue}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 text-[12.5px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
                >
                  <ExternalLink className="h-3.5 w-3.5" /> Open Pre-Filled Report
                </button>
                <button
                  type="button"
                  data-testid="cc-feedback-email"
                  onClick={handleEmailFeedback}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 text-[12.5px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
                >
                  <Mail className="h-3.5 w-3.5" /> Email Support
                </button>
                <button
                  type="button"
                  data-testid="cc-feedback-copy"
                  onClick={() => void handleCopyFeedback()}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 text-[12.5px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
                >
                  {copiedFeedback ? (
                    <Check className="h-3.5 w-3.5 text-[#15803D]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {copiedFeedback ? 'Copied Report' : 'Copy Report'}
                </button>
                <button
                  type="button"
                  data-testid="cc-feedback-download"
                  onClick={handleDownloadReceiptJson}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3.5 py-1.5 text-[12.5px] font-medium text-[#141413] hover:bg-[#FAF8F5]"
                >
                  <Download className="h-3.5 w-3.5" /> Save .json Receipt
                </button>
              </div>
              {feedbackBanner && (
                <div
                  data-testid="cc-feedback-banner"
                  className={`mt-3 rounded-[10px] border px-3.5 py-2 text-[12.5px] ${
                    feedbackBanner.ok
                      ? 'border-[#15803D]/25 bg-[#EEF5F0] text-[#15803D]'
                      : 'border-[#B45309]/25 bg-[#FEF6E8] text-[#B45309]'
                  }`}
                >
                  {feedbackBanner.text}
                </div>
              )}
            </div>
          </section>
        )}
      </main>
    </div>
  )
}
