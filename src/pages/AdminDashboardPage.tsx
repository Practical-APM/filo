import { useCallback, useEffect, useState } from 'react'
import {
  Activity,
  AlertCircle,
  CheckCircle2,
  Database,
  Gauge,
  Laptop,
  Lock,
  LogOut,
  MessageSquareWarning,
  Mic,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
} from 'lucide-react'
import { Wordmark } from '../components/Wordmark'

type ComplaintStatus = 'new' | 'investigating' | 'resolved' | 'wont_fix'

interface ComplaintItem {
  id: string
  referenceId: string
  createdAtUtc: string
  source: 'desktop_app' | 'website'
  symptomId: string
  categoryLabel: string
  note: string
  platform: 'macos' | 'windows' | 'linux' | 'other'
  appVersion: string
  page: string
  safeDiagnostics: Record<string, string | number | boolean>
  status: ComplaintStatus
  pmNote: string
}

interface AdminOverviewData {
  windowDays: number
  sampleSeeded: boolean
  lastUpdatedUtc: string
  summary: {
    overallHealthLabel: string
    activeInstalls: number
    totalSearchAndVoiceSessions: number
    successfulDrops: number
    abandonsAndMisses: number
    sub3sDropRatePct: number
    openComplaintsCount: number
    resolvedComplaintsCount: number
    complianceBlockedCount: number
  }
  speedHealth: {
    fastWakeUnder30msPct: number
    fastSearchUnder10msPct: number
    fastVoiceUnder500msPct: number
  }
  qualityHealth: {
    voiceFirstTrySuccessPct: number
    voiceTotalSessions: number
    zeroResultRatePct: number
    rank1HitSharePct: number
    voiceByMic: Array<{
      micKind: string
      label: string
      total: number
      successPct: number
      misses: number
    }>
    exitCounts: {
      drag: number
      copy: number
      copy_text?: number
      ide_at_path?: number
      auto_paste: number
      dialog_inject: number
      esc_abandon: number
      no_results: number
    }
  }
  featureAdoption: {
    voiceSharePct: number
    multiFileBatchPct: number
    directHandoffPct: number
    ocrHitSharePct: number
    cellHitSharePct: number
    mcpActiveInstalls: number
    mcpTotalCalls: number
  }
  platforms: Array<{
    os: string
    label: string
    installs: number
    events: number
    fastWakePct: number
  }>
  complaints: ComplaintItem[]
  benchmarkRunsCount: number
}

const STATUS_BADGE: Record<ComplaintStatus, { label: string; cls: string }> = {
  new: { label: 'New', cls: 'bg-[#FEF6E8] text-[#B45309] border-[#B45309]/25' },
  investigating: { label: 'Looking Into It', cls: 'bg-[#EFF6FF] text-[#1D4ED8] border-[#1D4ED8]/25' },
  resolved: { label: 'Fixed', cls: 'bg-[#EEF5F0] text-[#15803D] border-[#15803D]/25' },
  wont_fix: { label: 'Closed', cls: 'bg-[#F2EFE9] text-[#57534E] border-[rgba(20,20,19,0.14)]' },
}

export default function AdminDashboardPage() {
  const [sessionLoading, setSessionLoading] = useState(true)
  const [authenticated, setAuthenticated] = useState(false)
  const [sessionEmail, setSessionEmail] = useState<string | null>(null)
  const [isLocalDevDefault, setIsLocalDevDefault] = useState(false)
  const [authConfigured, setAuthConfigured] = useState(true)

  const [loginEmail, setLoginEmail] = useState('duskiflake@gmail.com')
  const [loginPasscode, setLoginPasscode] = useState('')
  const [loginError, setLoginError] = useState<string | null>(null)
  const [loggingIn, setLoggingIn] = useState(false)

  const [days, setDays] = useState<7 | 30 | 365>(7)
  const [overview, setOverview] = useState<AdminOverviewData | null>(null)
  const [loadingData, setLoadingData] = useState(false)
  const [actionError, setActionError] = useState<string | null>(null)
  const [complaintFilter, setComplaintFilter] = useState<'all' | ComplaintStatus>('all')
  const [expandedComplaint, setExpandedComplaint] = useState<string | null>(null)
  const [pmNoteDrafts, setPmNoteDrafts] = useState<Record<string, string>>({})
  const [savingId, setSavingId] = useState<string | null>(null)

  // Keep /admin hidden from search engines
  useEffect(() => {
    const meta = document.createElement('meta')
    meta.name = 'robots'
    meta.content = 'noindex, nofollow'
    document.head.appendChild(meta)
    return () => {
      document.head.removeChild(meta)
    }
  }, [])

  const fetchOverview = useCallback(async (windowDays: number) => {
    setLoadingData(true)
    setActionError(null)
    try {
      const resp = await fetch(`/api/admin/overview?days=${windowDays}`)
      if (resp.status === 401) {
        setAuthenticated(false)
        setOverview(null)
        return
      }
      if (resp.ok) {
        const json = (await resp.json()) as AdminOverviewData
        setOverview(json)
        setPmNoteDrafts((prev) => {
          const next = { ...prev }
          for (const c of json.complaints) {
            if (next[c.id] === undefined) next[c.id] = c.pmNote ?? ''
          }
          return next
        })
      } else {
        const errJson = (await resp.json().catch(() => ({}))) as { error?: string }
        setActionError(errJson.error || `Unable to load metrics (${resp.status}).`)
      }
    } catch {
      setActionError('Network error while loading metrics.')
    } finally {
      setLoadingData(false)
    }
  }, [])

  useEffect(() => {
    const init = async () => {
      try {
        const resp = await fetch('/api/admin/session')
        const data = (await resp.json()) as {
          authenticated: boolean
          email: string | null
          isLocalDevDefault: boolean
          configured: boolean
        }
        setAuthenticated(Boolean(data.authenticated))
        setSessionEmail(data.email ?? null)
        setIsLocalDevDefault(Boolean(data.isLocalDevDefault))
        setAuthConfigured(data.configured !== false)
        if (data.authenticated) {
          void fetchOverview(days)
        }
      } finally {
        setSessionLoading(false)
      }
    }
    void init()
  }, [days, fetchOverview])

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault()
    setLoggingIn(true)
    setLoginError(null)
    try {
      const resp = await fetch('/api/admin/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ email: loginEmail, password: loginPasscode }),
      })
      const rawText = await resp.text()
      let data: { ok?: boolean; email?: string; error?: string } = {}
      try {
        data = JSON.parse(rawText) as { ok?: boolean; email?: string; error?: string }
      } catch {
        setLoginError(`Server returned ${resp.status} instead of JSON. Check Vercel /api logs or FILO_ADMIN_PASSWORD env var.`)
        return
      }
      if (!resp.ok || !data.ok) {
        setLoginError(data.error || 'Unable to sign in.')
        return
      }
      setAuthenticated(true)
      setSessionEmail(data.email ?? loginEmail)
      setLoginPasscode('')
      await fetchOverview(days)
    } catch {
      setLoginError('Network error while checking credentials.')
    } finally {
      setLoggingIn(false)
    }
  }

  const handleLogout = async () => {
    await fetch('/api/admin/logout', { method: 'POST' })
    setAuthenticated(false)
    setSessionEmail(null)
    setOverview(null)
  }

  const handleOverviewAction = async (action: 'seed_sample' | 'clear_all') => {
    setActionError(null)
    const resp = await fetch('/api/admin/overview', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action }),
    })
    if (!resp.ok) {
      const errJson = (await resp.json().catch(() => ({}))) as { error?: string }
      setActionError(errJson.error || `Action failed (${resp.status}).`)
      return
    }
    await fetchOverview(days)
  }

  const updateComplaint = async (id: string, status: ComplaintStatus, pmNote?: string) => {
    setSavingId(id)
    setActionError(null)
    try {
      const resp = await fetch('/api/admin/feedback', {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ id, status, pmNote }),
      })
      if (resp.ok) {
        await fetchOverview(days)
      } else {
        const errJson = (await resp.json().catch(() => ({}))) as { error?: string }
        setActionError(errJson.error || `Could not save update (${resp.status}).`)
      }
    } catch {
      setActionError('Network error while saving complaint note.')
    } finally {
      setSavingId(null)
    }
  }

  if (sessionLoading) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-[#FAF8F5] text-[14px] text-[#57534E]">
        Checking internal session…
      </div>
    )
  }

  if (!authenticated) {
    return (
      <main
        data-testid="admin-login-page"
        className="flex min-h-screen items-center justify-center bg-[#FAF8F5] px-4 py-12 text-[#141413]"
      >
        <div className="w-full max-w-[420px] rounded-[22px] border border-[rgba(20,20,19,0.09)] bg-white p-7 shadow-[0_24px_60px_rgba(20,20,19,0.07)] sm:p-8">
          <div className="flex items-center justify-between">
            <Wordmark size="md" />
            <span className="inline-flex items-center gap-1 rounded-full bg-[#F2EFE9] px-2.5 py-0.5 text-[11px] font-medium text-[#57534E]">
              <Lock className="h-3 w-3" /> Internal Only
            </span>
          </div>

          <h1 className="font-editorial mt-5 text-[32px] leading-[1.08] font-normal text-[#141413]">
            Product Pulse &amp;{' '}
            <em className="italic text-[#1D4ED8]">User Complaints</em>
          </h1>
          <p className="mt-2 text-[13.5px] leading-[1.55] text-[#57534E]">
            Sign in with your team passcode to check real-world Fi/o speed, voice health, and open
            user feedback.
          </p>

          {!authConfigured && (
            <div className="mt-4 rounded-[10px] border border-[#B45309]/25 bg-[#FEF6E8] px-3.5 py-2.5 text-[12px] text-[#B45309]">
              Set <code className="font-mono">FILO_ADMIN_PASSWORD</code> in your hosting
              environment variables to enable sign-in on production.
            </div>
          )}

          {isLocalDevDefault && (
            <div
              data-testid="admin-local-hint"
              className="mt-4 rounded-[10px] border border-[#1D4ED8]/20 bg-[#EFF6FF] px-3.5 py-2 text-[12px] text-[#1D4ED8]"
            >
              Local preview credentials: <code className="font-mono">duskiflake@gmail.com</code> /{' '}
              <code className="font-mono">filo-dev-admin</code>
            </div>
          )}

          <form onSubmit={(e) => void handleLogin(e)} className="mt-5 space-y-3.5">
            <div>
              <label htmlFor="admin-email" className="block text-[12px] font-medium text-[#57534E]">
                Team Email
              </label>
              <input
                id="admin-email"
                data-testid="admin-login-email"
                type="email"
                required
                value={loginEmail}
                onChange={(e) => setLoginEmail(e.target.value)}
                className="mt-1 w-full rounded-[10px] border border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] px-3.5 py-2 text-[13.5px] text-[#141413] focus:border-[#1D4ED8] focus:outline-none"
              />
            </div>

            <div>
              <label
                htmlFor="admin-passcode"
                className="block text-[12px] font-medium text-[#57534E]"
              >
                Passcode
              </label>
              <input
                id="admin-passcode"
                data-testid="admin-login-password"
                type="password"
                required
                value={loginPasscode}
                onChange={(e) => setLoginPasscode(e.target.value)}
                placeholder="Enter internal passcode"
                className="mt-1 w-full rounded-[10px] border border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] px-3.5 py-2 text-[13.5px] text-[#141413] focus:border-[#1D4ED8] focus:outline-none"
              />
            </div>

            {loginError && (
              <div
                data-testid="admin-login-error"
                className="rounded-[9px] bg-[#FEF2F2] px-3 py-2 text-[12px] text-[#B91C1C]"
              >
                {loginError}
              </div>
            )}

            <button
              type="submit"
              disabled={loggingIn || !authConfigured}
              data-testid="admin-login-submit"
              className="w-full rounded-full bg-[#141413] py-2.5 text-[13.5px] font-medium text-[#FAF8F5] transition hover:bg-[#141413]/90 disabled:opacity-50"
            >
              {loggingIn ? 'Signing in…' : 'Open Internal Dashboard'}
            </button>
          </form>
        </div>
      </main>
    )
  }

  const visibleComplaints = (overview?.complaints ?? []).filter((c) =>
    complaintFilter === 'all' ? true : c.status === complaintFilter,
  )

  const exitEntries = overview
    ? [
        { label: 'Dragged into app', count: overview.qualityHealth.exitCounts.drag, good: true },
        {
          label: 'Auto-pasted (⌘↵ / Ctrl+↵)',
          count: overview.qualityHealth.exitCounts.auto_paste,
          good: true,
        },
        {
          label: 'Inserted into upload popup',
          count: overview.qualityHealth.exitCounts.dialog_inject,
          good: true,
        },
        { label: 'Copied with Enter', count: overview.qualityHealth.exitCounts.copy, good: true },
        {
          label: 'Copied IDE @filepath',
          count: overview.qualityHealth.exitCounts.ide_at_path ?? 0,
          good: true,
        },
        {
          label: 'Copied extracted text',
          count: overview.qualityHealth.exitCounts.copy_text ?? 0,
          good: true,
        },
        {
          label: 'Closed without picking (Esc)',
          count: overview.qualityHealth.exitCounts.esc_abandon,
          good: false,
        },
        {
          label: 'Saw "No results found"',
          count: overview.qualityHealth.exitCounts.no_results,
          good: false,
        },
      ]
    : []
  const maxExitCount = Math.max(1, ...exitEntries.map((e) => e.count))

  return (
    <div data-testid="admin-dashboard-page" className="min-h-screen bg-[#FAF8F5] text-[#141413]">
      {/* Internal Top Bar */}
      <header className="border-b border-[rgba(20,20,19,0.08)] bg-white/85 backdrop-blur-sm">
        <div className="mx-auto flex max-w-[1280px] flex-wrap items-center justify-between gap-4 px-4 py-4 sm:px-8">
          <div className="flex items-center gap-3">
            <Wordmark size="md" />
            <span className="rounded-full bg-[#141413] px-2.5 py-0.5 text-[11px] font-medium text-[#FAF8F5]">
              Internal PM Pulse
            </span>
            <span className="hidden text-[12px] text-[#8C877E] sm:inline">
              Signed in as {sessionEmail}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex rounded-full border border-[rgba(20,20,19,0.1)] bg-[#FAF8F5] p-0.5 text-[12px]">
              {([7, 30, 365] as const).map((w) => (
                <button
                  key={w}
                  type="button"
                  onClick={() => setDays(w)}
                  className={`rounded-full px-3 py-1 font-medium transition ${
                    days === w ? 'bg-[#141413] text-[#FAF8F5]' : 'text-[#57534E] hover:text-[#141413]'
                  }`}
                >
                  {w === 365 ? 'All time' : `${w} days`}
                </button>
              ))}
            </div>

            <button
              type="button"
              data-testid="admin-seed-sample"
              onClick={() => void handleOverviewAction('seed_sample')}
              className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1.5 text-[12px] font-medium text-[#141413] hover:bg-[#F2EFE9]"
            >
              <Sparkles className="h-3.5 w-3.5 text-[#1D4ED8]" /> Load Preview Data
            </button>

            <button
              type="button"
              data-testid="admin-clear-data"
              onClick={() => void handleOverviewAction('clear_all')}
              className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1.5 text-[12px] text-[#57534E] hover:text-[#B91C1C]"
            >
              <Trash2 className="h-3.5 w-3.5" /> Reset
            </button>

            <button
              type="button"
              onClick={() => void fetchOverview(days)}
              className="inline-flex items-center gap-1 rounded-full border border-[rgba(20,20,19,0.14)] bg-white px-3 py-1.5 text-[12px] text-[#141413] hover:bg-[#F2EFE9]"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loadingData ? 'animate-spin' : ''}`} /> Refresh
            </button>

            <button
              type="button"
              data-testid="admin-logout-btn"
              onClick={() => void handleLogout()}
              className="inline-flex items-center gap-1 rounded-full bg-[#F2EFE9] px-3 py-1.5 text-[12px] font-medium text-[#141413] hover:bg-[#E7E3DA]"
            >
              <LogOut className="h-3.5 w-3.5" /> Sign Out
            </button>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-[1280px] space-y-8 px-4 py-8 sm:px-8">
        {actionError && (
          <div
            data-testid="admin-action-error"
            className="rounded-[12px] border border-[#B91C1C]/25 bg-[#FEF2F2] px-4 py-3 text-[13px] text-[#B91C1C]"
          >
            {actionError}
          </div>
        )}
        {overview && (
          <>
            {/* Top Plain-English Health Check */}
            <section className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-6 shadow-[0_14px_40px_rgba(20,20,19,0.04)]">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="text-[12px] font-semibold uppercase tracking-[0.08em] text-[#8C877E]">
                    Overall Health Right Now
                  </div>
                  <h1 className="font-editorial mt-1 text-[28px] leading-[1.1] font-normal text-[#141413]">
                    {overview.summary.overallHealthLabel}
                  </h1>
                </div>
                <div className="flex items-center gap-2 rounded-full bg-[#EEF5F0] px-3.5 py-1.5 text-[12px] font-medium text-[#15803D]">
                  <ShieldCheck className="h-4 w-4" />
                  <span>
                    Compliance Shield: 0 filenames or queries stored ·{' '}
                    {overview.summary.complianceBlockedCount} invalid payload(s) blocked
                  </span>
                </div>
              </div>

              <div className="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <MetricTile
                  title="Active Computers"
                  value={String(overview.summary.activeInstalls)}
                  helper="Opted-in installs checking in anonymously"
                  icon={<Laptop className="h-4 w-4 text-[#1D4ED8]" />}
                />
                <MetricTile
                  title="Successful File Drops"
                  value={String(overview.summary.successfulDrops)}
                  helper={`Out of ${overview.summary.totalSearchAndVoiceSessions} searches & voice runs`}
                  icon={<CheckCircle2 className="h-4 w-4 text-[#15803D]" />}
                />
                <MetricTile
                  title="Delivered Under 3 Seconds"
                  value={`${overview.summary.sub3sDropRatePct}%`}
                  helper="Core speed promise: hotkey press to file handoff"
                  icon={<Gauge className="h-4 w-4 text-[#1D4ED8]" />}
                />
                <MetricTile
                  title="Open User Complaints"
                  value={String(overview.summary.openComplaintsCount)}
                  helper={`${overview.summary.resolvedComplaintsCount} already marked fixed/closed`}
                  icon={<MessageSquareWarning className="h-4 w-4 text-[#B45309]" />}
                />
              </div>
            </section>

            {/* Speed & Voice Accuracy Plain-English Cards */}
            <section className="grid gap-6 lg:grid-cols-12">
              <div className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-6 lg:col-span-6">
                <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.08em] text-[#1D4ED8]">
                  <Activity className="h-4 w-4" />
                  <span>How Fast It Feels to Users</span>
                </div>
                <div className="mt-4 space-y-4">
                  <PlainBarRow
                    label="Search bar opens under 30 milliseconds"
                    valuePct={overview.speedHealth.fastWakeUnder30msPct}
                    targetNote="Goal: 95%+"
                  />
                  <PlainBarRow
                    label="Files & spreadsheet cells appear under 10 ms"
                    valuePct={overview.speedHealth.fastSearchUnder10msPct}
                    targetNote="Goal: 95%+"
                  />
                  <PlainBarRow
                    label="Spoken voice search finishes under 0.5 seconds"
                    valuePct={overview.speedHealth.fastVoiceUnder500msPct}
                    targetNote="Goal: 90%+"
                  />
                  <PlainBarRow
                    label="Correct file was Result #1 at the top"
                    valuePct={overview.qualityHealth.rank1HitSharePct}
                    targetNote="Goal: 70%+"
                  />
                </div>
              </div>

              <div className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-6 lg:col-span-6">
                <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.08em] text-[#1D4ED8]">
                  <Mic className="h-4 w-4" />
                  <span>Voice Accuracy by Microphone Type</span>
                </div>
                <p className="mt-1 text-[13px] text-[#57534E]">
                  Spots right away if Bluetooth headsets or external mics are causing empty catches (
                  <strong>{overview.qualityHealth.voiceFirstTrySuccessPct}%</strong> worked cleanly
                  across {overview.qualityHealth.voiceTotalSessions} voice runs).
                </p>

                {overview.qualityHealth.voiceByMic.length === 0 ? (
                  <p className="mt-6 text-[13px] text-[#8C877E]">
                    No voice sessions recorded in this timeframe yet.
                  </p>
                ) : (
                  <div className="mt-4 divide-y divide-[rgba(20,20,19,0.07)]">
                    {overview.qualityHealth.voiceByMic.map((row) => (
                      <div
                        key={row.micKind}
                        className="flex items-center justify-between py-3 text-[13px]"
                      >
                        <div>
                          <div className="font-medium text-[#141413]">{row.label}</div>
                          <div className="text-[11.5px] text-[#8C877E]">
                            {row.total} voice attempt(s) · {row.misses} missed/cancelled
                          </div>
                        </div>
                        <span
                          className={`rounded-full px-2.5 py-0.5 font-mono text-[12px] font-semibold ${
                            row.successPct >= 85
                              ? 'bg-[#EEF5F0] text-[#15803D]'
                              : 'bg-[#FEF6E8] text-[#B45309]'
                          }`}
                        >
                          {row.successPct}% worked
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </section>

            {/* Where Files Go + Feature & Platform Breakdown */}
            <section className="grid gap-6 lg:grid-cols-12">
              <div className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-6 lg:col-span-6">
                <h2 className="text-[16px] font-semibold text-[#141413]">
                  Where Users Deliver Files (Outcomes)
                </h2>
                <p className="mt-1 text-[13px] text-[#57534E]">
                  Shows which handoff style people prefer—and how often they walk away empty-handed
                  (Zero-result misses: <strong>{overview.qualityHealth.zeroResultRatePct}%</strong>).
                </p>
                <div className="mt-4 space-y-2.5">
                  {exitEntries.map((item) => (
                    <div key={item.label} className="space-y-1">
                      <div className="flex justify-between text-[12.5px]">
                        <span className="text-[#141413]">{item.label}</span>
                        <span className="font-mono font-medium text-[#57534E]">{item.count}</span>
                      </div>
                      <div className="h-2 w-full overflow-hidden rounded-full bg-[#F2EFE9]">
                        <div
                          className={`h-full rounded-full ${
                            item.good ? 'bg-[#1D4ED8]' : 'bg-[#B45309]'
                          }`}
                          style={{ width: `${Math.round((item.count / maxExitCount) * 100)}%` }}
                        />
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-6 lg:col-span-6">
                <h2 className="text-[16px] font-semibold text-[#141413]">
                  Feature &amp; Platform Breakdown
                </h2>
                <div className="mt-4 grid grid-cols-2 gap-3 text-[13px] sm:grid-cols-3">
                  <div className="rounded-[12px] bg-[#FAF8F5] p-3">
                    <div className="text-[11.5px] text-[#8C877E]">Voice Searches</div>
                    <div className="mt-1 font-mono text-[18px] font-semibold">
                      {overview.featureAdoption.voiceSharePct}%
                    </div>
                  </div>
                  <div className="rounded-[12px] bg-[#FAF8F5] p-3">
                    <div className="text-[11.5px] text-[#8C877E]">Multi-File Drops</div>
                    <div className="mt-1 font-mono text-[18px] font-semibold">
                      {overview.featureAdoption.multiFileBatchPct}%
                    </div>
                  </div>
                  <div className="rounded-[12px] bg-[#FAF8F5] p-3">
                    <div className="text-[11.5px] text-[#8C877E]">Direct Paste/Inject</div>
                    <div className="mt-1 font-mono text-[18px] font-semibold">
                      {overview.featureAdoption.directHandoffPct}%
                    </div>
                  </div>
                  <div className="rounded-[12px] bg-[#FAF8F5] p-3">
                    <div className="text-[11.5px] text-[#8C877E]">Receipt/Image OCR</div>
                    <div className="mt-1 font-mono text-[18px] font-semibold">
                      {overview.featureAdoption.ocrHitSharePct}%
                    </div>
                  </div>
                  <div className="rounded-[12px] bg-[#FAF8F5] p-3">
                    <div className="text-[11.5px] text-[#8C877E]">Excel Cell Hits</div>
                    <div className="mt-1 font-mono text-[18px] font-semibold">
                      {overview.featureAdoption.cellHitSharePct}%
                    </div>
                  </div>
                  <div className="rounded-[12px] bg-[#FAF8F5] p-3">
                    <div className="text-[11.5px] text-[#8C877E]">AI MCP Active</div>
                    <div className="mt-1 font-mono text-[18px] font-semibold">
                      {overview.featureAdoption.mcpActiveInstalls} ({overview.featureAdoption.mcpTotalCalls} calls)
                    </div>
                  </div>
                </div>

                <div className="mt-4 divide-y divide-[rgba(20,20,19,0.07)] border-t border-[rgba(20,20,19,0.07)]">
                  {overview.platforms.map((p) => (
                    <div key={p.os} className="flex items-center justify-between py-2.5 text-[13px]">
                      <span className="font-medium text-[#141413]">{p.label}</span>
                      <span className="text-[#57534E]">
                        {p.installs} computer(s) · {p.events} ping(s) ·{' '}
                        <strong className="font-mono text-[#15803D]">{p.fastWakePct}%</strong> under
                        30ms wake
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </section>

            {/* User Complaints & Feedback Triage Inbox */}
            <section
              data-testid="admin-complaints-section"
              className="rounded-[20px] border border-[rgba(20,20,19,0.09)] bg-white p-6"
            >
              <div className="flex flex-wrap items-center justify-between gap-4 border-b border-[rgba(20,20,19,0.08)] pb-4">
                <div>
                  <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-[0.08em] text-[#B45309]">
                    <AlertCircle className="h-4 w-4" />
                    <span>User Complaints &amp; Issue Tracker</span>
                  </div>
                  <h2 className="font-editorial mt-1 text-[26px] leading-[1.1] font-normal text-[#141413]">
                    Submitted directly from the app &amp; website
                  </h2>
                </div>

                <div className="flex flex-wrap gap-1.5">
                  {(['all', 'new', 'investigating', 'resolved', 'wont_fix'] as const).map((st) => (
                    <button
                      key={st}
                      type="button"
                      data-testid={`admin-filter-${st}`}
                      onClick={() => setComplaintFilter(st)}
                      className={`rounded-full px-3 py-1 text-[12px] font-medium transition ${
                        complaintFilter === st
                          ? 'bg-[#141413] text-[#FAF8F5]'
                          : 'border border-[rgba(20,20,19,0.12)] bg-[#FAF8F5] text-[#57534E]'
                      }`}
                    >
                      {st === 'all'
                        ? `All (${overview.complaints.length})`
                        : STATUS_BADGE[st].label}
                    </button>
                  ))}
                </div>
              </div>

              {visibleComplaints.length === 0 ? (
                <div className="py-10 text-center text-[13.5px] text-[#8C877E]">
                  No complaints in this view yet. Issues sent from Fi/o Settings or the Help
                  page appear here automatically.
                </div>
              ) : (
                <div className="mt-4 space-y-3">
                  {visibleComplaints.map((c) => {
                    const badge = STATUS_BADGE[c.status]
                    const expanded = expandedComplaint === c.id
                    return (
                      <article
                        key={c.id}
                        data-testid={`admin-complaint-${c.id}`}
                        className="rounded-[14px] border border-[rgba(20,20,19,0.09)] bg-[#FAF8F5]/75 p-4"
                      >
                        <div className="flex flex-wrap items-start justify-between gap-3">
                          <div className="min-w-0 flex-1">
                            <div className="flex flex-wrap items-center gap-2">
                              <span
                                className={`rounded-full border px-2.5 py-0.5 text-[11px] font-semibold ${badge.cls}`}
                              >
                                {badge.label}
                              </span>
                              <span className="font-mono text-[11.5px] text-[#8C877E]">
                                {c.referenceId}
                              </span>
                              <span className="rounded-full bg-white px-2 py-0.5 text-[11px] font-medium text-[#57534E]">
                                {c.source === 'desktop_app' ? 'Desktop App' : 'Website'} · {c.platform}
                              </span>
                              <span className="text-[11.5px] text-[#8C877E]">v{c.appVersion}</span>
                            </div>
                            <h3 className="mt-2 text-[14.5px] font-semibold text-[#141413]">
                              {c.categoryLabel}
                            </h3>
                            <p className="mt-1 text-[13.5px] leading-[1.5] text-[#57534E]">
                              {c.note}
                            </p>
                          </div>

                          <div className="flex shrink-0 items-center gap-2">
                            <select
                              aria-label="Complaint status"
                              data-testid={`admin-complaint-status-${c.id}`}
                              value={c.status}
                              disabled={savingId === c.id}
                              onChange={(e) =>
                                void updateComplaint(
                                  c.id,
                                  e.target.value as ComplaintStatus,
                                  pmNoteDrafts[c.id],
                                )
                              }
                              className="rounded-[9px] border border-[rgba(20,20,19,0.14)] bg-white px-2.5 py-1 text-[12px] font-medium text-[#141413]"
                            >
                              <option value="new">New</option>
                              <option value="investigating">Looking Into It</option>
                              <option value="resolved">Fixed</option>
                              <option value="wont_fix">Closed</option>
                            </select>
                            <button
                              type="button"
                              onClick={() => setExpandedComplaint(expanded ? null : c.id)}
                              className="text-[12px] font-medium text-[#1D4ED8] hover:underline"
                            >
                              {expanded ? 'Hide details' : 'Safe receipt'}
                            </button>
                          </div>
                        </div>

                        {expanded && (
                          <pre className="mt-3 overflow-x-auto rounded-[10px] bg-[#141413] p-3 font-mono text-[11px] text-[#FAF8F5]">
                            {JSON.stringify(c.safeDiagnostics, null, 2)}
                          </pre>
                        )}

                        <div className="mt-3 flex flex-wrap items-center gap-2">
                          <input
                            type="text"
                            data-testid={`admin-complaint-note-${c.id}`}
                            value={pmNoteDrafts[c.id] ?? ''}
                            onChange={(e) =>
                              setPmNoteDrafts((prev) => ({ ...prev, [c.id]: e.target.value }))
                            }
                            placeholder="Add an internal note (e.g., Fixed in v0.3.3 mic hangover update)…"
                            className="min-w-[240px] flex-1 rounded-[9px] border border-[rgba(20,20,19,0.12)] bg-white px-3 py-1.5 text-[12.5px] text-[#141413]"
                          />
                          <button
                            type="button"
                            disabled={savingId === c.id}
                            data-testid={`admin-complaint-save-${c.id}`}
                            onClick={() =>
                              void updateComplaint(c.id, c.status, pmNoteDrafts[c.id] ?? '')
                            }
                            className="rounded-full bg-[#141413] px-3.5 py-1.5 text-[12px] font-medium text-[#FAF8F5] hover:bg-[#292826]"
                          >
                            {savingId === c.id ? 'Saving…' : 'Save Note'}
                          </button>
                        </div>
                      </article>
                    )
                  })}
                </div>
              )}
            </section>

            {/* Community Rig Benchmark Submissions */}
            <section className="flex items-center justify-between rounded-[16px] border border-[rgba(20,20,19,0.08)] bg-white px-5 py-4 text-[13px] text-[#57534E]">
              <div className="flex items-center gap-2.5">
                <Database className="h-4 w-4 text-[#1D4ED8]" />
                <span>
                  Community Speed Proof Reports Uploaded:{' '}
                  <strong className="text-[#141413]">{overview.benchmarkRunsCount}</strong>
                </span>
              </div>
              <span className="text-[12px] text-[#8C877E]">
                Updated {new Date(overview.lastUpdatedUtc).toLocaleTimeString()}
              </span>
            </section>
          </>
        )}
      </main>
    </div>
  )
}

function MetricTile({
  title,
  value,
  helper,
  icon,
}: {
  title: string
  value: string
  helper: string
  icon: React.ReactNode
}) {
  return (
    <div className="rounded-[14px] border border-[rgba(20,20,19,0.08)] bg-[#FAF8F5] p-4">
      <div className="flex items-center justify-between text-[12px] font-medium text-[#57534E]">
        <span>{title}</span>
        {icon}
      </div>
      <div className="mt-2 font-mono text-[26px] font-semibold tracking-tight text-[#141413]">
        {value}
      </div>
      <div className="mt-1 text-[11.5px] text-[#8C877E]">{helper}</div>
    </div>
  )
}

function PlainBarRow({
  label,
  valuePct,
  targetNote,
}: {
  label: string
  valuePct: number
  targetNote: string
}) {
  return (
    <div>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[13px]">
        <span className="font-medium text-[#141413]">{label}</span>
        <span className="font-mono text-[12.5px] text-[#57534E]">
          <strong className="text-[#141413]">{valuePct}%</strong> · {targetNote}
        </span>
      </div>
      <div className="mt-1.5 h-2 w-full overflow-hidden rounded-full bg-[#F2EFE9]">
        <div
          className={`h-full rounded-full transition-all ${
            valuePct >= 85 || valuePct === 0 ? 'bg-[#15803D]' : 'bg-[#1D4ED8]'
          }`}
          style={{ width: `${Math.min(100, Math.max(0, valuePct))}%` }}
        />
      </div>
    </div>
  )
}
