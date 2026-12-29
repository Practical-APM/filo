import { useEffect, useRef, useState } from 'react'
import {
  ArrowLeft,
  ArrowRight,
  Check,
  Copy,
  Download,
  FolderCheck,
  FolderPlus,
  Keyboard,
  Mic,
  Radio,
  RotateCcw,
  SlidersHorizontal,
  Sparkles,
  Tag,
} from 'lucide-react'
import { SliderToggle } from './components/SliderToggle'
import { invokeIpc, listenIpc } from './ipcClient'
import { formatShortcutDisplay, platformCopy } from './types/ipc'
import type {
  AppSettings,
  HandsFreeStatusPayload,
  IndexStatus,
  ModelsStatus,
  PermissionStatus,
  SearchResult,
  WatchedFoldersPayload,
} from './types/ipc'

interface DownloadProgress {
  downloadedBytes: number
  totalBytes: number | null
  fileIndex: number
  totalFiles: number
}

const STEP_META = [
  { id: 1, label: 'Folders' },
  { id: 2, label: 'Voice & Engine' },
  { id: 3, label: 'Trigger & Paste' },
  { id: 4, label: 'Try Live' },
] as const

type WizardStep = 1 | 2 | 3 | 4

export function Onboarding() {
  const [step, setStep] = useState<WizardStep>(1)
  const [settings, setSettings] = useState<AppSettings | null>(null)
  const [perms, setPerms] = useState<PermissionStatus | null>(null)
  const [models, setModels] = useState<ModelsStatus | null>(null)
  const [indexStatus, setIndexStatus] = useState<IndexStatus | null>(null)
  const [folders, setFolders] = useState<WatchedFoldersPayload | null>(null)

  const [permBusy, setPermBusy] = useState(false)
  const [downloading, setDownloading] = useState(false)
  const [progress, setProgress] = useState<DownloadProgress | null>(null)
  const [downloadError, setDownloadError] = useState<string | null>(null)

  const [voicePhase, setVoicePhase] = useState<'idle' | 'listening' | 'processing'>('idle')
  const [liveTranscript, setLiveTranscript] = useState('')
  const [voiceError, setVoiceError] = useState<string | null>(null)
  const [rehearsalFile, setRehearsalFile] = useState<SearchResult | null>(null)
  const [rep1Done, setRep1Done] = useState(false)
  const [rep2Done, setRep2Done] = useState(false)
  const [rep3Done, setRep3Done] = useState(false)
  const [liveWakeDone, setLiveWakeDone] = useState(false)
  const [repAliasDraft, setRepAliasDraft] = useState('latest drop')
  const [handsFreeStatus, setHandsFreeStatus] = useState<HandsFreeStatusPayload | null>(null)
  const [calibratingWake, setCalibratingWake] = useState(false)
  const [handsFreeNotice, setHandsFreeNotice] = useState<string | null>(null)
  const [confirmSkipNoFolders, setConfirmSkipNoFolders] = useState(false)
  const micDownAtRef = useRef<number | null>(null)

  useEffect(() => {
    void invokeIpc('set_onboarding_live_test', { enabled: step === 4 }).catch(() => {})
    return () => {
      void invokeIpc('set_onboarding_live_test', { enabled: false }).catch(() => {})
    }
  }, [step])

  useEffect(() => {
    const refresh = () => {
      void invokeIpc<PermissionStatus>('check_permissions').then(setPerms).catch(() => {})
      void invokeIpc<ModelsStatus>('get_models_status').then(setModels).catch(() => {})
      void invokeIpc<IndexStatus>('get_index_status').then(setIndexStatus).catch(() => {})
      void invokeIpc<AppSettings>('get_settings').then(setSettings).catch(() => {})
      void invokeIpc<WatchedFoldersPayload>('get_watched_folders').then(setFolders).catch(() => {})
      void invokeIpc<HandsFreeStatusPayload>('get_hands_free_status')
        .then(setHandsFreeStatus)
        .catch(() => {})
      void invokeIpc<SearchResult[]>('get_just_landed_files', { limit: 1 })
        .then((rows) => {
          if (Array.isArray(rows) && rows[0]) setRehearsalFile(rows[0])
        })
        .catch(() => {})
    }
    refresh()
    const timer = window.setInterval(() => {
      if (!document.hidden) refresh()
    }, 1800)

    const unlistenProgress = listenIpc<DownloadProgress>('onboarding:download-progress', (e) => {
      setProgress(e.payload)
    })
    const unlistenComplete = listenIpc<ModelsStatus>('onboarding:download-complete', (e) => {
      setDownloading(false)
      setProgress(null)
      setModels(e.payload)
    })
    const unlistenErr = listenIpc<string>('onboarding:download-error', (e) => {
      setDownloading(false)
      setDownloadError(e.payload)
    })
    const unlistenPartial = listenIpc<{ transcript: string }>('voice:partial', (e) => {
      if (e.payload.transcript.trim()) {
        setLiveTranscript(e.payload.transcript)
      }
    })
    const unlistenProcessing = listenIpc('voice:processing', () => {
      setVoicePhase('processing')
    })
    const unlistenFinal = listenIpc<{ transcript: string }>('voice:final', (e) => {
      setVoicePhase('idle')
      setVoiceError(null)
      if (e.payload.transcript.trim()) {
        setLiveTranscript(e.payload.transcript)
        setRep2Done(true)
      }
    })
    const unlistenVoiceErr = listenIpc<{ message: string }>('voice:error', (e) => {
      setVoicePhase('idle')
      setVoiceError(e.payload.message || 'Voice capture heard only silence — try speaking closer')
    })
    const unlistenLiveRep = listenIpc<{ kind: string; mode: string }>('onboarding:live-rep', (e) => {
      const kind = e.payload?.kind
      if (kind === 'wake' || kind === 'voice') {
        setLiveWakeDone(true)
      }
      if (kind === 'drop') {
        setLiveWakeDone(true)
        setRep1Done(true)
      }
    })
    const unlistenCalUpdated = listenIpc<HandsFreeStatusPayload>(
      'wake-calibration:updated',
      (e) => {
        setCalibratingWake(false)
        setHandsFreeStatus(e.payload)
        setHandsFreeNotice('Voice sample saved — you can enable Hands-Free Beta now.')
      },
    )
    const unlistenCalErr = listenIpc<string>('wake-calibration:error', (e) => {
      setCalibratingWake(false)
      setHandsFreeNotice(e.payload || 'Could not capture wake sample — try again')
    })

    return () => {
      window.clearInterval(timer)
      void unlistenProgress.then((fn) => fn())
      void unlistenComplete.then((fn) => fn())
      void unlistenErr.then((fn) => fn())
      void unlistenPartial.then((fn) => fn())
      void unlistenProcessing.then((fn) => fn())
      void unlistenFinal.then((fn) => fn())
      void unlistenVoiceErr.then((fn) => fn())
      void unlistenLiveRep.then((fn) => fn())
      void unlistenCalUpdated.then((fn) => fn())
      void unlistenCalErr.then((fn) => fn())
    }
  }, [])

  const updateToggle = async (patch: Partial<AppSettings>) => {
    if (!settings) return
    const next = { ...settings, ...patch }
    setSettings(next)
    await invokeIpc<AppSettings>('update_settings', { next }).then(setSettings).catch(() => {})
  }

  const handleToggleFolders = async (enabled: boolean) => {
    if (!enabled) {
      await updateToggle({ foldersAuthorized: false, folderAccessMode: 'manual' })
      return
    }
    setPermBusy(true)
    setSettings((prev) =>
      prev ? { ...prev, foldersAuthorized: true, folderAccessMode: 'full_system' } : prev,
    )
    try {
      const updated = await invokeIpc<PermissionStatus>('request_full_disk_access')
      setPerms(updated)
    } finally {
      setPermBusy(false)
    }
  }

  const handleAddStandardFolder = async (folder: 'desktop' | 'documents' | 'downloads') => {
    setPermBusy(true)
    try {
      const payload = await invokeIpc<WatchedFoldersPayload>('add_standard_folder', { folder })
      setFolders(payload)
      await updateToggle({ folderAccessMode: 'manual' })
      void invokeIpc<PermissionStatus>('check_permissions').then(setPerms)
    } finally {
      setPermBusy(false)
    }
  }

  const handleUseDefaultFoldersFallback = async () => {
    setPermBusy(true)
    try {
      const updated = await invokeIpc<PermissionStatus>('allow_and_scan_folders')
      setPerms(updated)
      setSettings((prev) =>
        prev ? { ...prev, foldersAuthorized: true, folderAccessMode: 'manual' } : prev,
      )
    } finally {
      setPermBusy(false)
    }
  }

  const handleToggleMic = async (enabled: boolean) => {
    if (!enabled) {
      if (perms?.microphoneStatus === 'granted') {
        void invokeIpc('open_privacy_settings', { pane: 'microphone' })
      }
      return
    }
    setPermBusy(true)
    try {
      const updated = await invokeIpc<PermissionStatus>('request_microphone_permission')
      setPerms(updated)
    } finally {
      setPermBusy(false)
    }
  }

  const handleAddFolder = async () => {
    const updated = await invokeIpc<WatchedFoldersPayload>('pick_watched_folder')
    setFolders(updated)
  }

  const startDownload = async () => {
    setDownloadError(null)
    setDownloading(true)
    try {
      await invokeIpc('download_offline_models')
    } catch (err) {
      setDownloading(false)
      setDownloadError(String(err))
    }
  }

  const toggleVoiceTest = async (autoStop = true) => {
    setVoiceError(null)
    if (voicePhase === 'listening') {
      setVoicePhase('processing')
      await invokeIpc('stop_voice_capture').catch(() => {
        setVoicePhase('idle')
      })
      return
    }
    if (voicePhase === 'processing') return
    setLiveTranscript('')
    setVoicePhase('listening')
    try {
      await invokeIpc('start_voice_capture', { autoStop })
    } catch (err) {
      setVoicePhase('idle')
      setVoiceError(String(err))
    }
  }

  const pCopy = platformCopy()
  const allModelsReady = Boolean(models?.embeddingsReady && models?.asrReady)
  const pct =
    progress && progress.totalBytes
      ? Math.min(100, Math.round((progress.downloadedBytes / progress.totalBytes) * 100))
      : null
  const singleKeyName = pCopy.os === 'macos' ? 'Right ⌥' : pCopy.os === 'windows' ? 'Right Alt' : 'Hotkey'
  const activeSingleKey = settings?.singleKeyTrigger ?? 'right_option'

  const triggerChoices =
    pCopy.os === 'linux'
      ? [{ id: 'disabled', label: `${formatShortcutDisplay(settings?.hotkey ?? pCopy.defaultSearchHotkey)} (X11)` }]
      : [
          {
            id: 'right_option',
            label: pCopy.os === 'macos' ? 'Right ⌥ (Default)' : 'Right Alt (Default)',
          },
          {
            id: 'left_option',
            label: pCopy.os === 'macos' ? 'Left ⌥' : 'Left Alt',
          },
          { id: 'disabled', label: 'Hotkey Only' },
        ]

  return (
    <div
      data-testid="filo-onboarding"
      className="flex min-h-screen flex-col justify-between bg-[#FAF8F5] px-8 py-6 text-[#141413] select-none"
    >
      {/* Top Bar */}
      <div className="mx-auto flex w-full max-w-[740px] items-center justify-between">
        <div className="flex items-center gap-2.5">
          <img
            src="/filo-logo.png"
            alt="Fi/o"
            draggable={false}
            className="h-7 w-7 select-none object-contain"
          />
          <span className="text-[12px] font-medium text-[#57534E]">
            Setup{pCopy.os === 'linux' ? ' · Linux Beta (X11)' : ''}
          </span>
        </div>

        <div className="flex items-center gap-3">
          <span className="text-[11.5px] font-medium text-[#8C877E]">
            Step {step} of 4 · {STEP_META[step - 1].label}
          </span>
          <div className="flex items-center gap-1.5">
            {STEP_META.map((item) => (
              <button
                key={item.id}
                type="button"
                aria-label={`Jump to step ${item.id}: ${item.label}`}
                onClick={() => setStep(item.id)}
                className={`h-1.5 rounded-full transition-all duration-200 ${
                  step === item.id
                    ? 'w-7 bg-[#1D4ED8]'
                    : item.id < step
                      ? 'w-3.5 bg-[#15803D]'
                      : 'w-2.5 bg-[rgba(20,20,19,0.14)]'
                }`}
              />
            ))}
          </div>
        </div>
      </div>

      {/* Main Content */}
      <div className="mx-auto w-full max-w-[740px] py-4">
        {/* Step 1: Folders */}
        {step === 1 && (
          <div data-testid="onboarding-step-1" className="space-y-5">
            <div>
              <h1 className="font-editorial text-[36px] leading-[1.08] tracking-[-0.02em] text-[#141413]">
                Pick the folders <em className="italic text-[#1D4ED8]">Fi/o can read.</em>
              </h1>
              <p className="mt-1.5 text-[13.5px] text-[#57534E]">
                Read-only indexing on your {pCopy.deviceLabel}. Fi/o never moves, edits, or uploads your files.
              </p>
            </div>

            <div className="overflow-hidden rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)] shadow-[0_1px_2px_rgba(20,20,19,0.03)]">
              <div className="p-5">
                <div className="flex items-center justify-between gap-4">
                  <div className="min-w-0">
                    <div className="text-[14px] font-medium text-[#141413]">
                      Add specific folders (Recommended)
                    </div>
                    <p className="mt-0.5 text-[12px] text-[#8C877E]">
                      Start with Desktop, Documents, or Downloads — only index what you choose.
                    </p>
                  </div>
                  {indexStatus && indexStatus.indexedFiles > 0 && (
                    <span className="shrink-0 rounded-full bg-[#EEF5F0] px-2.5 py-0.5 font-mono text-[11px] font-medium text-[#15803D]">
                      {indexStatus.indexedFiles} indexed
                    </span>
                  )}
                </div>

                <div className="mt-3.5 flex flex-wrap items-center gap-2">
                  {(['desktop', 'documents', 'downloads'] as const).map((std) => (
                    <button
                      key={std}
                      type="button"
                      data-testid={`onboarding-add-${std}`}
                      disabled={permBusy}
                      onClick={() => void handleAddStandardFolder(std)}
                      className="rounded-full border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] px-3 py-1.5 text-[12px] font-medium capitalize text-[#141413] transition hover:bg-[#F2EFE9] disabled:opacity-50"
                    >
                      + {std}
                    </button>
                  ))}
                  <button
                    type="button"
                    data-testid="onboarding-add-folder"
                    onClick={() => void handleAddFolder()}
                    className="inline-flex items-center gap-1.5 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1.5 text-[12px] font-medium text-[#57534E] transition hover:text-[#141413]"
                  >
                    <FolderPlus className="h-3.5 w-3.5" /> Choose Folder…
                  </button>
                </div>

                {folders && (folders.customRoots.length > 0 || folders.activeRoots.length > 0) && (
                  <div className="mt-3 flex flex-wrap items-center gap-1.5">
                    {(folders.customRoots.length > 0 ? folders.customRoots : folders.activeRoots).map((root) => (
                      <span
                        key={root}
                        className="max-w-[260px] truncate rounded-full bg-[#FAF8F5] px-2.5 py-1 font-mono text-[11px] text-[#57534E] border border-[rgba(20,20,19,0.06)]"
                      >
                        {root}
                      </span>
                    ))}
                  </div>
                )}
              </div>

              <div className="p-5">
                <div className="flex items-center justify-between gap-4">
                  <div className="flex min-w-0 items-start gap-2.5">
                    <FolderCheck className="mt-0.5 h-4 w-4 shrink-0 text-[#15803D]" />
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 text-[14px] font-medium">
                        <span>Full System Access (Optional)</span>
                        {perms?.fullDiskAccess ? (
                          <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                            Full Access
                          </span>
                        ) : settings?.foldersAuthorized && perms?.foldersGranted ? (
                          <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                            Allowed
                          </span>
                        ) : settings?.foldersAuthorized ? (
                          <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
                            Awaiting Settings
                          </span>
                        ) : null}
                      </div>
                      <p className="mt-0.5 text-[12px] text-[#8C877E]">
                        {perms?.fullDiskAccess
                          ? `Searching across ${folders?.activeRoots[0] ?? '~/'} (${
                              pCopy.os === 'macos'
                                ? 'skips Library & caches'
                                : pCopy.os === 'windows'
                                  ? 'skips AppData & system caches'
                                  : 'skips .cache & system folders'
                            }).`
                          : 'Off by default. Turn on only if you want whole-device file coverage.'}
                      </p>
                    </div>
                  </div>
                  <SliderToggle
                    testId="toggle-folders-permission"
                    ariaLabel={`Full System Access — search every folder on ${pCopy.deviceLabel}`}
                    accent="green"
                    disabled={permBusy}
                    checked={Boolean(
                      settings?.folderAccessMode === 'full_system' &&
                        (perms?.fullDiskAccess || settings?.foldersAuthorized || perms?.foldersGranted),
                    )}
                    onChange={(next) => void handleToggleFolders(next)}
                  />
                </div>

                {settings?.foldersAuthorized && !perms?.fullDiskAccess && !perms?.foldersGranted && (
                  <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-[10px] bg-[#FAF8F5] px-3 py-2 text-[12px] text-[#57534E]">
                    <span>
                      {pCopy.os === 'macos'
                        ? 'Turn on Fi/o under Privacy → Full Disk Access.'
                        : 'Allow Fi/o folder access in Privacy Settings.'}
                    </span>
                    <div className="flex items-center gap-3">
                      <button
                        type="button"
                        onClick={() => void invokeIpc('relaunch_app')}
                        className="font-medium text-[#141413] hover:underline"
                      >
                        Relaunch
                      </button>
                      <button
                        type="button"
                        data-testid="fallback-default-folders"
                        onClick={() => void handleUseDefaultFoldersFallback()}
                        className="text-[#8C877E] hover:text-[#141413] hover:underline"
                      >
                        Use default folders
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* Step 2: Models & Voice */}
        {step === 2 && (
          <div data-testid="onboarding-step-2" className="space-y-5">
            <div>
              <h1 className="font-editorial text-[36px] leading-[1.08] tracking-[-0.02em] text-[#141413]">
                Everything stays <em className="italic text-[#1D4ED8]">on your {pCopy.deviceLabel}.</em>
              </h1>
              <p className="mt-1.5 text-[13.5px] text-[#57534E]">
                Turn on your microphone for voice queries and keep the offline search engine ready.
              </p>
            </div>

            <div className="overflow-hidden rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)] shadow-[0_1px_2px_rgba(20,20,19,0.03)]">
              <div className="flex items-center justify-between gap-4 p-5">
                <div className="flex items-start gap-3">
                  <Mic className="mt-0.5 h-4 w-4 shrink-0 text-[#1D4ED8]" />
                  <div>
                    <div className="flex items-center gap-2 text-[14px] font-medium">
                      <span>Microphone for Voice Search</span>
                      {perms?.microphoneStatus === 'granted' ? (
                        <span className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                          {pCopy.os === 'linux' ? 'Ready (Beta)' : 'Allowed'}
                        </span>
                      ) : perms?.microphoneStatus === 'denied' ? (
                        <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8]">
                          Blocked in Settings
                        </span>
                      ) : null}
                    </div>
                    <p className="mt-0.5 text-[12px] text-[#8C877E]">
                      {pCopy.os === 'linux'
                        ? 'Beta (X11): listens only while triggered using offline ALSA/PulseAudio capture.'
                        : 'Only listens while you hold your key — zero 24/7 background recording or cloud audio.'}
                    </p>
                  </div>
                </div>
                <SliderToggle
                  testId="toggle-mic-permission"
                  ariaLabel="Microphone permission"
                  accent="terracotta"
                  disabled={permBusy}
                  checked={perms?.microphoneStatus === 'granted'}
                  onChange={(next) => void handleToggleMic(next)}
                />
              </div>

              <div className="p-5">
                <div className="flex items-center justify-between gap-4">
                  <div className="flex items-start gap-3">
                    <Sparkles className="mt-0.5 h-4 w-4 shrink-0 text-[#57534E]" />
                    <div>
                      <div className="flex items-center gap-2 text-[14px] font-medium">
                        <span>Offline Meaning &amp; Voice Engine</span>
                        {allModelsReady ? (
                          <span className="inline-flex items-center gap-1 rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]">
                            <Check className="h-2.5 w-2.5" /> Ready offline
                          </span>
                        ) : (
                          <span className="font-mono text-[10.5px] text-[#8C877E]">~171 MB</span>
                        )}
                      </div>
                      <p className="mt-0.5 text-[12px] text-[#8C877E]">
                        Parakeet voice + local semantic file search verified via SHA-256 on download.
                      </p>
                    </div>
                  </div>

                  {allModelsReady ? (
                    <SliderToggle
                      testId="toggle-semantic-enabled"
                      ariaLabel="Semantic Meaning & Topic Index"
                      checked={settings?.semanticEnabled ?? true}
                      onChange={(checked) => void updateToggle({ semanticEnabled: checked })}
                    />
                  ) : (
                    <button
                      type="button"
                      data-testid="onboarding-install-models"
                      disabled={downloading}
                      onClick={() => void startDownload()}
                      className="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-[#141413] px-3.5 py-1.5 text-[12px] font-medium text-[#FAF8F5] disabled:opacity-50"
                    >
                      <Download className="h-3.5 w-3.5" />
                      {downloading ? 'Downloading…' : 'Install Offline Pack'}
                    </button>
                  )}
                </div>

                {progress && (
                  <div className="mt-3 rounded-[10px] bg-[#FAF8F5] p-3">
                    <div className="flex justify-between font-mono text-[11px] text-[#57534E]">
                      <span>
                        File {progress.fileIndex}/{progress.totalFiles}
                      </span>
                      <span>
                        {(progress.downloadedBytes / (1024 * 1024)).toFixed(1)} MB
                        {pct !== null ? ` · ${pct}%` : ''}
                      </span>
                    </div>
                    <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[#E5E0D8]">
                      <div
                        className="h-full bg-[#1D4ED8] transition-all"
                        style={{ width: `${pct ?? 35}%` }}
                      />
                    </div>
                  </div>
                )}

                {downloadError && (
                  <p className="mt-2.5 text-[12px] text-[#B91C1C]">{downloadError}</p>
                )}
              </div>
            </div>
          </div>
        )}

        {/* Step 3: Trigger & Paste */}
        {step === 3 && (
          <div data-testid="onboarding-step-3" className="space-y-4">
            <div>
              <h1 className="font-editorial text-[36px] leading-[1.08] tracking-[-0.02em] text-[#141413]">
                One key wakes <em className="italic text-[#1D4ED8]">Fi/o.</em>
              </h1>
              <p className="mt-1.5 text-[13.5px] text-[#57534E]">
                {pCopy.os === 'linux'
                  ? 'Press your global shortcut anywhere on X11, or tune how Fi/o pastes files.'
                  : `Tap ${singleKeyName} to type, hold ${singleKeyName} to speak — zero background mic indicator.`}
              </p>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-[16px] border border-[rgba(20,20,19,0.08)] bg-white p-4">
                <div className="text-[11.5px] text-[#8C877E]">Type Search</div>
                <div className="mt-1 font-mono text-[15px] font-medium text-[#141413]">
                  {formatShortcutDisplay(settings?.hotkey ?? pCopy.defaultSearchHotkey)}
                </div>
                {(pCopy.os === 'macos' || pCopy.os === 'windows') && (
                  <div className="mt-0.5 text-[11.5px] text-[#8C877E]">
                    Or quick-tap {singleKeyName} anytime
                  </div>
                )}
              </div>

              <div className="rounded-[16px] border border-[rgba(20,20,19,0.08)] bg-white p-4">
                <div className="text-[11.5px] text-[#8C877E]">Voice Search</div>
                <div className="mt-1 font-mono text-[15px] font-medium text-[#1D4ED8]">
                  {formatShortcutDisplay(settings?.voiceHotkey ?? pCopy.defaultVoiceHotkey)}
                </div>
                {(pCopy.os === 'macos' || pCopy.os === 'windows') && (
                  <div className="mt-0.5 text-[11.5px] text-[#8C877E]">
                    Or hold {singleKeyName} while speaking
                  </div>
                )}
              </div>
            </div>

            <div className="overflow-hidden rounded-[16px] border border-[rgba(20,20,19,0.08)] bg-white divide-y divide-[rgba(20,20,19,0.06)]">
              <div className="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5">
                <div className="flex items-center gap-2.5">
                  <Keyboard className="h-4 w-4 shrink-0 text-[#57534E]" />
                  <div>
                    <div className="text-[13px] font-medium text-[#141413]">Single-Key Trigger</div>
                    <div className="text-[11.5px] text-[#8C877E]">
                      {pCopy.os === 'linux'
                        ? 'Global hotkeys active on X11'
                        : 'Tap for search, hold to speak'}
                    </div>
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                  {triggerChoices.map((choice) => (
                    <button
                      key={choice.id}
                      type="button"
                      onClick={() => void updateToggle({ singleKeyTrigger: choice.id })}
                      className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                        activeSingleKey === choice.id
                          ? 'border-[#1D4ED8] bg-[#EFF6FF] text-[#1D4ED8]'
                          : 'border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] text-[#57534E] hover:text-[#141413]'
                      }`}
                    >
                      {choice.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex items-center justify-between gap-4 px-4 py-3.5">
                <div className="min-w-0">
                  <div className="flex items-center gap-2 text-[13px] font-medium text-[#141413]">
                    <span>Auto-Paste into Active Apps</span>
                    {settings?.directHandoffEnabled && perms?.accessibilityGranted ? (
                      <span
                        data-testid="onboarding-autopaste-ready"
                        className="rounded-full bg-[#EEF5F0] px-2 py-0.5 text-[10.5px] font-medium text-[#15803D]"
                      >
                        Ready
                      </span>
                    ) : settings?.directHandoffEnabled && pCopy.os === 'macos' ? (
                      <button
                        type="button"
                        data-testid="onboarding-open-ax"
                        onClick={() => void invokeIpc('open_privacy_settings', { pane: 'accessibility' })}
                        className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10.5px] font-medium text-[#1D4ED8] hover:underline"
                      >
                        Allow Accessibility
                      </button>
                    ) : null}
                  </div>
                  <div className="text-[11.5px] text-[#8C877E]">
                    Press {pCopy.os === 'macos' ? '⌘↵' : 'Ctrl+↵'} to paste files directly into chats, drafts, or file pickers.
                  </div>
                </div>
                <SliderToggle
                  testId="onboarding-toggle-direct-handoff"
                  ariaLabel="Auto-Paste into Active Apps"
                  accent="green"
                  disabled={permBusy}
                  checked={Boolean(settings?.directHandoffEnabled)}
                  onChange={(enabled) => {
                    if (!enabled) {
                      void updateToggle({ directHandoffEnabled: false })
                    } else {
                      setPermBusy(true)
                      void updateToggle({ directHandoffEnabled: true })
                        .then(() => invokeIpc<PermissionStatus>('request_accessibility_permission'))
                        .then((updated) => {
                          if (updated) setPerms(updated)
                        })
                        .finally(() => setPermBusy(false))
                    }
                  }}
                />
              </div>

              <div className="px-4 py-3.5">
                <div className="flex items-center justify-between gap-4">
                  <div className="flex items-start gap-2.5">
                    <Radio className="mt-0.5 h-4 w-4 shrink-0 text-[#57534E]" />
                    <div>
                      <div className="flex items-center gap-2 text-[13px] font-medium text-[#141413]">
                        <span>Hands-Free &ldquo;Hey Fi/o&rdquo;</span>
                        <span className="rounded-full bg-[#FAF8F5] px-2 py-0.5 text-[10.5px] font-medium text-[#57534E] border border-[rgba(20,20,19,0.08)]">
                          Opt-in Beta
                        </span>
                      </div>
                      <div className="text-[11.5px] text-[#8C877E]">
                        Off by default. Turn on only when you want wake-word listening without pressing a key.
                      </div>
                    </div>
                  </div>
                  <SliderToggle
                    testId="onboarding-toggle-hands-free"
                    ariaLabel="Hands-Free Hey Filo Beta"
                    checked={Boolean(settings?.handsFreeEnabled)}
                    onChange={(enabled) => {
                      if (enabled && (handsFreeStatus?.sampleCount ?? 0) < 1) {
                        setHandsFreeNotice(
                          'Record 1 "Hey Fi/o" voice sample below first so wake listening matches your voice.',
                        )
                        return
                      }
                      setHandsFreeNotice(null)
                      void updateToggle({ handsFreeEnabled: enabled })
                    }}
                  />
                </div>
                <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 rounded-[10px] border border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] px-3 py-2 text-[11.5px]">
                  <span className="text-[#57534E]">
                    {handsFreeNotice ||
                      ((handsFreeStatus?.sampleCount ?? 0) >= 1
                        ? `${handsFreeStatus?.sampleCount ?? 0}/3 voiceprint samples saved`
                        : 'Calibration required before enabling: say "Hey Fi/o" once')}
                  </span>
                  <button
                    type="button"
                    data-testid="onboarding-record-wake-sample"
                    disabled={calibratingWake}
                    onClick={() => {
                      setCalibratingWake(true)
                      setHandsFreeNotice('Listening… say "Hey Fi/o" now')
                      void invokeIpc('capture_wake_calibration_sample').catch((err) => {
                        setCalibratingWake(false)
                        setHandsFreeNotice(String(err))
                      })
                    }}
                    className="rounded-full bg-[#1D4ED8] px-3 py-1 text-[11px] font-medium text-white hover:bg-[#1E40AF] disabled:opacity-55"
                  >
                    {calibratingWake ? 'Listening…' : 'Record Sample'}
                  </button>
                </div>
                {settings?.handsFreeEnabled && (
                  <div
                    data-testid="onboarding-hands-free-disclosure"
                    className="mt-2.5 rounded-[10px] border border-[#F59E0B]/30 bg-[#FFFBEB] px-3 py-2 text-[11.5px] text-[#92400E]"
                  >
                    Heads up: keeping hands-free wake active keeps your OS microphone stream open, so your status bar will show the orange mic indicator.
                  </div>
                )}
              </div>
            </div>
          </div>
        )}

        {/* Step 4: Live Check */}
        {step === 4 && (
          <div data-testid="onboarding-step-4" className="space-y-4">
            <div>
              <h1 className="font-editorial text-[36px] leading-[1.08] tracking-[-0.02em] text-[#141413]">
                Press, speak, <em className="italic text-[#1D4ED8]">drop anywhere.</em>
              </h1>
              <p className="mt-1.5 text-[13.5px] text-[#57534E]">
                Try all three quick checks right here, or jump straight in.
              </p>
            </div>

            <div
              data-testid="onboarding-3rep-rehearsal"
              className="rounded-[18px] border border-[rgba(20,20,19,0.08)] bg-white p-5 space-y-3 shadow-[0_1px_2px_rgba(20,20,19,0.03)]"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-[12.5px] font-medium text-[#141413]">
                  30-second live muscle-memory rehearsal
                </span>
                <div className="flex items-center gap-2">
                  <span
                    data-testid="onboarding-live-wake-badge"
                    className={`rounded-full px-2.5 py-0.5 text-[10.5px] font-medium ${
                      liveWakeDone
                        ? 'bg-[#EEF5F0] text-[#15803D]'
                        : 'bg-[#EFF6FF] text-[#1D4ED8]'
                    }`}
                  >
                    {liveWakeDone
                      ? '✓ Real hotkey verified'
                      : `Try ${singleKeyName} live now`}
                  </span>
                  <span className="font-mono text-[11px] text-[#15803D]">
                    {[rep1Done, rep2Done, rep3Done].filter(Boolean).length}/3 complete
                  </span>
                </div>
              </div>

              {/* Rep 1 */}
              <div className="flex items-center justify-between gap-3 rounded-[12px] bg-[#FAF8F5] px-3.5 py-2.5">
                <div className="flex min-w-0 items-center gap-2.5">
                  <span
                    className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold ${
                      rep1Done ? 'bg-[#15803D] text-white' : 'bg-[#E7E3DC] text-[#57534E]'
                    }`}
                  >
                    {rep1Done ? <Check className="h-3 w-3" /> : '1'}
                  </span>
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium text-[#141413]">
                      Grab your latest Desktop or Downloads file
                    </div>
                    <div className="truncate text-[11.5px] text-[#8C877E]">
                      {rehearsalFile ? rehearsalFile.filename : 'Ready as soon as first scan finishes'}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  data-testid="onboarding-rep1-grab"
                  disabled={!rehearsalFile}
                  onClick={() => {
                    if (!rehearsalFile) return
                    void invokeIpc('copy_file_to_clipboard', { fileId: rehearsalFile.fileId })
                      .then(() => setRep1Done(true))
                      .catch(() => setRep1Done(true))
                  }}
                  className="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-[#141413] px-3.5 py-1.5 text-[11.5px] font-medium text-white disabled:opacity-45"
                >
                  <Copy className="h-3 w-3" />
                  {rep1Done ? 'Grabbed' : 'Copy Latest'}
                </button>
              </div>

              {/* Rep 2 */}
              <div className="rounded-[12px] bg-[#FAF8F5] px-3.5 py-2.5">
                <div className="flex items-center justify-between gap-3">
                  <div className="flex min-w-0 flex-1 items-center gap-2.5">
                    <span
                      className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold ${
                        rep2Done ? 'bg-[#15803D] text-white' : 'bg-[#E7E3DC] text-[#57534E]'
                      }`}
                    >
                      {rep2Done ? <Check className="h-3 w-3" /> : '2'}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="text-[11.5px] text-[#8C877E]">Offline Mic Check</div>
                      <div
                        data-testid="onboarding-voice-transcript"
                        className="mt-0.5 truncate text-[13.5px] font-medium text-[#141413]"
                      >
                        {liveTranscript ||
                          (voicePhase === 'listening'
                            ? 'Listening — speak a filename and pause…'
                            : voicePhase === 'processing'
                              ? 'Polishing offline speech…'
                              : 'Tap Test Mic (or hold to talk)')}
                      </div>
                    </div>
                  </div>

                  <button
                    type="button"
                    data-testid="onboarding-test-mic"
                    onMouseDown={() => {
                      if (voicePhase === 'processing') return
                      if (voicePhase === 'listening') {
                        micDownAtRef.current = null
                        void toggleVoiceTest(false)
                        return
                      }
                      micDownAtRef.current = performance.now()
                      void toggleVoiceTest(true)
                    }}
                    onMouseUp={() => {
                      if (micDownAtRef.current === null) return
                      const heldMs = performance.now() - micDownAtRef.current
                      micDownAtRef.current = null
                      if (heldMs >= 350 && voicePhase === 'listening') {
                        void toggleVoiceTest(false)
                      }
                    }}
                    className={`flex h-8 shrink-0 items-center gap-1.5 rounded-full border px-3.5 text-[12px] font-medium transition ${
                      voicePhase === 'listening'
                        ? 'border-[#1D4ED8]/40 bg-[#1D4ED8]/10 text-[#1D4ED8]'
                        : voicePhase === 'processing'
                          ? 'border-[#1D4ED8]/25 bg-[#F2EFE9] text-[#57534E]'
                          : 'border-[rgba(20,20,19,0.12)] bg-white text-[#141413]'
                    }`}
                  >
                    <Mic className="h-3.5 w-3.5" />
                    {voicePhase === 'listening'
                      ? 'Stop'
                      : voicePhase === 'processing'
                        ? 'Polishing…'
                        : 'Test Mic'}
                  </button>
                </div>

                {voiceError && (
                  <div className="mt-2 flex items-center justify-between rounded-[8px] bg-[#EFF6FF] px-3 py-1.5 text-[12px] text-[#1D4ED8]">
                    <span>{voiceError}</span>
                    <button
                      type="button"
                      data-testid="onboarding-voice-retry"
                      onClick={() => void toggleVoiceTest(true)}
                      className="inline-flex items-center gap-1 font-medium text-[#141413]"
                    >
                      <RotateCcw className="h-3 w-3" /> Retry
                    </button>
                  </div>
                )}
              </div>

              {/* Rep 3 */}
              <div className="flex items-center justify-between gap-3 rounded-[12px] bg-[#FAF8F5] px-3.5 py-2.5">
                <div className="flex min-w-0 items-center gap-2.5">
                  <span
                    className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold ${
                      rep3Done ? 'bg-[#15803D] text-white' : 'bg-[#E7E3DC] text-[#57534E]'
                    }`}
                  >
                    {rep3Done ? <Check className="h-3 w-3" /> : '3'}
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="text-[12.5px] font-medium text-[#141413]">
                      Pin a voice shortcut nickname
                    </div>
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  <input
                    type="text"
                    value={repAliasDraft}
                    onChange={(e) => setRepAliasDraft(e.target.value)}
                    className="w-28 rounded-full border border-[rgba(20,20,19,0.12)] bg-white px-2.5 py-1 text-[11.5px] text-[#141413] focus:outline-none"
                  />
                  <button
                    type="button"
                    data-testid="onboarding-rep3-pin"
                    disabled={!rehearsalFile || repAliasDraft.trim().length < 2}
                    onClick={() => {
                      if (!rehearsalFile) return
                      void invokeIpc('set_file_alias', {
                        fileId: rehearsalFile.fileId,
                        alias: repAliasDraft.trim(),
                      })
                        .then(() => setRep3Done(true))
                        .catch(() => {})
                    }}
                    className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1 text-[11.5px] font-medium text-[#141413] disabled:opacity-45"
                  >
                    <Tag className="h-3 w-3 text-[#1D4ED8]" />
                    {rep3Done ? 'Pinned' : 'Pin'}
                  </button>
                </div>
              </div>
            </div>

            <div className="flex items-center justify-between rounded-[12px] bg-[#F2EFE9]/75 px-4 py-2.5 text-[12.5px] text-[#57534E]">
              <span className="flex items-center gap-2">
                <SlidersHorizontal className="h-3.5 w-3.5 text-[#57534E]" />
                Customize folders, voice aliases &amp; MCP anytime.
              </span>
              <button
                type="button"
                onClick={() => void invokeIpc('open_preferences_window')}
                className="shrink-0 whitespace-nowrap font-medium text-[#141413] hover:underline"
              >
                Open Fi/o Settings
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Footer Navigation */}
      <div className="mx-auto flex w-full max-w-[740px] items-center justify-between border-t border-[rgba(20,20,19,0.08)] pt-4">
        <div className="flex items-center gap-4">
          {step > 1 && (
            <button
              type="button"
              data-testid="onboarding-back"
              onClick={() => setStep((s) => (s > 1 ? ((s - 1) as WizardStep) : s))}
              className="inline-flex items-center gap-1 text-[13px] font-medium text-[#57534E] hover:text-[#141413]"
            >
              <ArrowLeft className="h-3.5 w-3.5" /> Back
            </button>
          )}
          <button
            type="button"
            data-testid="onboarding-skip"
            onClick={() => {
              const hasFolders =
                (folders?.customRoots?.length ?? 0) > 0 ||
                Boolean(settings?.foldersAuthorized) ||
                settings?.folderAccessMode === 'full_system'
              if (!hasFolders && !confirmSkipNoFolders) {
                setConfirmSkipNoFolders(true)
                return
              }
              void invokeIpc('complete_onboarding')
            }}
            className={`text-[12px] ${
              confirmSkipNoFolders
                ? 'font-medium text-[#B45309] underline'
                : 'text-[#8C877E] hover:text-[#57534E]'
            }`}
          >
            {confirmSkipNoFolders
              ? 'No folders picked yet — click again to skip anyway'
              : 'Skip setup for now'}
          </button>
        </div>

        {step < 4 ? (
          <button
            type="button"
            data-testid="onboarding-next"
            onClick={() => setStep((s) => (s < 4 ? ((s + 1) as WizardStep) : s))}
            className="inline-flex items-center gap-1.5 rounded-full bg-[#141413] px-5 py-2 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#141413]/90"
          >
            Continue <ArrowRight className="h-3.5 w-3.5" />
          </button>
        ) : (
          <button
            type="button"
            data-testid="onboarding-finish"
            onClick={() => void invokeIpc('complete_onboarding')}
            className="rounded-full bg-[#141413] px-5 py-2 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#141413]/90"
          >
            Start Using Fi/o
          </button>
        )}
      </div>
    </div>
  )
}
