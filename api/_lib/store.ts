import crypto from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

export interface NodeReq {
  method?: string
  url?: string
  body?: unknown
  readableEnded?: boolean
  headers: Record<string, string | string[] | undefined>
  on(event: string, cb: (chunk?: Buffer) => void): void
}

export interface NodeRes {
  statusCode: number
  setHeader(name: string, value: string | string[]): void
  end(body?: string): void
}

export interface TelemetryEventRecord {
  tsHour: string
  installId: string
  appVersion: string
  os: 'macos' | 'windows' | 'linux'
  osMajor: string
  arch: 'aarch64' | 'x86_64'
  kind: 'search_session' | 'voice_session' | 'onboarding_step' | 'mcp_summary' | 'app_heartbeat'
  trigger: 'hotkey_search' | 'hotkey_voice' | 'tab_voice' | 'tray' | 'unknown'
  micKind: 'builtin' | 'usb' | 'bluetooth_hfp' | 'unknown'
  noiseMode: 'auto' | 'always' | 'off' | 'unknown'
  wakeBucket: 'lt_15ms' | '15_30ms' | '30_60ms' | 'gt_60ms' | 'na'
  searchBucket: 'lt_2ms' | '2_10ms' | '10_30ms' | 'gt_30ms' | 'na'
  voiceBucket: 'lt_200ms' | '200_500ms' | '500_1200ms' | 'gt_1200ms' | 'na'
  durationBucket: 'lt_1s' | '1_to_3s' | 'gt_3s' | 'na'
  resultBucket: '0' | '1' | '2_3' | '4_plus' | 'na'
  selectedRank: number
  exitAction: 'drag' | 'copy' | 'auto_paste' | 'dialog_inject' | 'esc_abandon' | 'no_results' | 'na'
  stagedCount: number
  hadOcrHit: boolean
  hadCellHit: boolean
  voiceOutcome: 'success' | 'empty_silence' | 'error' | 'cancelled' | 'na'
  mcpConnectedCount: number
  mcpCallsCount: number
  receivedAtUtc: string
}

export type ComplaintStatus = 'new' | 'investigating' | 'resolved' | 'wont_fix'

export interface FeedbackComplaint {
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

export interface CommunityBenchmarkRecord {
  id: string
  createdAtUtc: string
  platform: string
  os: string
  cpu: string
  ramGb: number
  metrics: Array<{ area: string; measured: string; target: string; status: string }>
}

export interface ReferralRecord {
  id: string
  referralCode: string
  inviterInstallId?: string | null
  inviteeInstallId: string
  grabsProgress: number
  activationTarget: number
  unlocked: boolean
  bonusDays: number
  createdAtUtc: string
  unlockedAtUtc?: string | null
}

export interface LicenseRecord {
  licenseKey: string
  planTier: 'pro_global' | 'pro_india' | 'team_pack' | 'referral_bonus'
  regionCurrency: string
  priceCents: number
  installId?: string | null
  active: boolean
  issuedAtUtc: string
}

interface InternalStoreData {
  telemetry: TelemetryEventRecord[]
  complaints: FeedbackComplaint[]
  benchmarks: CommunityBenchmarkRecord[]
  referrals: ReferralRecord[]
  licenses: LicenseRecord[]
  complianceBlockedCount: number
  sampleSeeded: boolean
}

const STORE_PATH = path.join('/tmp', 'filo-internal-store.json')
const SESSION_COOKIE_NAME = 'filo_admin_session'

const FORBIDDEN_TELEMETRY_KEYS = new Set([
  'filename',
  'file_name',
  'filepath',
  'file_path',
  'path',
  'folderpath',
  'folder_path',
  'query',
  'searchquery',
  'search_query',
  'transcript',
  'voicetext',
  'voice_text',
  'email',
  'username',
  'user_name',
  'audio',
  'snippet',
  'text',
  'devicename',
  'device_name',
  'ip',
  'macaddress',
  'mac_address',
])

function readStore(): InternalStoreData {
  try {
    if (fs.existsSync(STORE_PATH)) {
      const raw = fs.readFileSync(STORE_PATH, 'utf8')
      const parsed = JSON.parse(raw) as Partial<InternalStoreData>
      return {
        telemetry: Array.isArray(parsed.telemetry) ? parsed.telemetry : [],
        complaints: Array.isArray(parsed.complaints) ? parsed.complaints : [],
        benchmarks: Array.isArray(parsed.benchmarks) ? parsed.benchmarks : [],
        referrals: Array.isArray(parsed.referrals) ? parsed.referrals : [],
        licenses: Array.isArray(parsed.licenses) ? parsed.licenses : [],
        complianceBlockedCount: Number(parsed.complianceBlockedCount ?? 0),
        sampleSeeded: Boolean(parsed.sampleSeeded),
      }
    }
  } catch {
    // fallback cleanly to empty store
  }
  return {
    telemetry: [],
    complaints: [],
    benchmarks: [],
    referrals: [],
    licenses: [],
    complianceBlockedCount: 0,
    sampleSeeded: false,
  }
}

function writeStore(data: InternalStoreData): void {
  // Cap local ring-buffer so /tmp stays tiny in long dev sessions
  const trimmed: InternalStoreData = {
    telemetry: data.telemetry.slice(-5000),
    complaints: data.complaints.slice(0, 500),
    benchmarks: data.benchmarks.slice(0, 200),
    referrals: (data.referrals ?? []).slice(0, 1000),
    licenses: (data.licenses ?? []).slice(0, 1000),
    complianceBlockedCount: data.complianceBlockedCount,
    sampleSeeded: data.sampleSeeded,
  }
  try {
    fs.writeFileSync(STORE_PATH, JSON.stringify(trimmed, null, 2), 'utf8')
  } catch {
    // Non-fatal in read-only or ephemeral sandbox edge cases
  }
}

async function supabaseInsert(table: string, row: unknown): Promise<void> {
  const url = process.env.SUPABASE_URL
  const key = process.env.SUPABASE_SERVICE_ROLE_KEY
  if (!url || !key) return
  try {
    await fetch(`${url.replace(/\/+$/, '')}/rest/v1/${table}`, {
      method: 'POST',
      headers: {
        apikey: key,
        Authorization: `Bearer ${key}`,
        'Content-Type': 'application/json',
        Prefer: 'return=minimal',
      },
      body: JSON.stringify(row),
    })
  } catch {
    // Non-fatal mirror
  }
}

async function supabaseSelectAll<T>(
  table: string,
  orderCol: string,
  limit: number,
): Promise<T[] | null> {
  const url = process.env.SUPABASE_URL
  const key = process.env.SUPABASE_SERVICE_ROLE_KEY
  if (!url || !key) return null
  try {
    const resp = await fetch(
      `${url.replace(/\/+$/, '')}/rest/v1/${table}?select=*&order=${orderCol}.desc&limit=${limit}`,
      {
        headers: { apikey: key, Authorization: `Bearer ${key}` },
      },
    )
    if (!resp.ok) return null
    return (await resp.json()) as T[]
  } catch {
    return null
  }
}

async function supabaseUpdateFeedback(
  id: string,
  patch: { status?: ComplaintStatus; pmNote?: string },
): Promise<void> {
  const url = process.env.SUPABASE_URL
  const key = process.env.SUPABASE_SERVICE_ROLE_KEY
  if (!url || !key) return
  try {
    await fetch(`${url.replace(/\/+$/, '')}/rest/v1/filo_feedback_items?id=eq.${encodeURIComponent(id)}`, {
      method: 'PATCH',
      headers: {
        apikey: key,
        Authorization: `Bearer ${key}`,
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(patch),
    })
  } catch {
    // Non-fatal
  }
}

export async function readJsonBody<T = Record<string, unknown>>(req: NodeReq): Promise<T> {
  if ('body' in req && req.body !== undefined) {
    if (typeof req.body === 'string') {
      const trimmed = req.body.trim()
      if (!trimmed) return {} as T
      try {
        return JSON.parse(trimmed) as T
      } catch {
        throw new Error('Invalid JSON body')
      }
    }
    if (Buffer.isBuffer(req.body)) {
      const trimmed = req.body.toString('utf8').trim()
      if (!trimmed) return {} as T
      try {
        return JSON.parse(trimmed) as T
      } catch {
        throw new Error('Invalid JSON body')
      }
    }
    if (typeof req.body === 'object' && req.body !== null) {
      return req.body as T
    }
  }

  if (req.readableEnded) {
    return {} as T
  }

  return await new Promise<T>((resolve, reject) => {
    const chunks: Buffer[] = []
    let total = 0
    req.on('data', (chunk?: Buffer) => {
      if (!chunk) return
      total += chunk.length
      if (total > 512 * 1024) {
        reject(new Error('Payload too large'))
        return
      }
      chunks.push(chunk)
    })
    req.on('end', () => {
      const raw = Buffer.concat(chunks).toString('utf8').trim()
      if (!raw) {
        resolve({} as T)
        return
      }
      try {
        resolve(JSON.parse(raw) as T)
      } catch {
        reject(new Error('Invalid JSON body'))
      }
    })
    req.on('error', () => reject(new Error('Request read error')))
  })
}

export function sendJson(res: NodeRes, status: number, body: unknown, extraCookie?: string): void {
  res.statusCode = status
  res.setHeader('Content-Type', 'application/json; charset=utf-8')
  res.setHeader('Cache-Control', 'no-store')
  if (extraCookie) {
    res.setHeader('Set-Cookie', extraCookie)
  }
  res.end(JSON.stringify(body))
}

function getHeader(req: NodeReq, name: string): string {
  const val = req.headers[name.toLowerCase()]
  if (Array.isArray(val)) return val[0] ?? ''
  return val ?? ''
}

function getAdminCredentials(): {
  email: string
  password: string
  secret: string
  isLocalDevDefault: boolean
  configured: boolean
} {
  const isVercelProd = process.env.VERCEL === '1' || process.env.NODE_ENV === 'production'
  const envEmail = (process.env.FILO_ADMIN_EMAIL ?? '').trim().toLowerCase()
  const envPass = (process.env.FILO_ADMIN_PASSWORD ?? '').trim()
  const envSecret = (process.env.FILO_ADMIN_SESSION_SECRET ?? '').trim()

  if (envPass) {
    return {
      email: envEmail || 'founder@filo.app',
      password: envPass,
      secret:
        envSecret ||
        crypto.createHash('sha256').update(`filo-secret-${envPass}`).digest('hex'),
      isLocalDevDefault: false,
      configured: true,
    }
  }

  if (isVercelProd) {
    return {
      email: envEmail || 'founder@filo.app',
      password: '',
      secret: envSecret || crypto.randomBytes(32).toString('hex'),
      isLocalDevDefault: false,
      configured: false,
    }
  }

  // Local development convenience fallback (never used in production builds)
  return {
    email: envEmail || 'founder@filo.app',
    password: 'filo-dev-admin',
    secret: envSecret || 'filo-local-dev-session-secret-only',
    isLocalDevDefault: true,
    configured: true,
  }
}

function signSessionToken(email: string, secret: string): string {
  const exp = Date.now() + 24 * 60 * 60 * 1000
  const payload = Buffer.from(JSON.stringify({ email, exp }), 'utf8').toString('base64url')
  const sig = crypto.createHmac('sha256', secret).update(payload).digest('base64url')
  return `${payload}.${sig}`
}

function verifySessionToken(token: string, secret: string): { email: string } | null {
  const parts = token.split('.')
  if (parts.length !== 2) return null
  const [payload, sig] = parts
  const expectedSig = crypto.createHmac('sha256', secret).update(payload).digest('base64url')
  const a = Buffer.from(sig)
  const b = Buffer.from(expectedSig)
  if (a.length !== b.length || !crypto.timingSafeEqual(a, b)) return null
  try {
    const decoded = JSON.parse(Buffer.from(payload, 'base64url').toString('utf8')) as {
      email?: string
      exp?: number
    }
    if (!decoded.email || !decoded.exp || decoded.exp < Date.now()) return null
    return { email: decoded.email }
  } catch {
    return null
  }
}

function parseCookies(req: NodeReq): Record<string, string> {
  const raw = getHeader(req, 'cookie')
  const out: Record<string, string> = {}
  for (const part of raw.split(';')) {
    const eq = part.indexOf('=')
    if (eq <= 0) continue
    out[part.slice(0, eq).trim()] = decodeURIComponent(part.slice(eq + 1).trim())
  }
  return out
}

export function checkAdminSession(req: NodeReq): {
  authenticated: boolean
  email: string | null
  isLocalDevDefault: boolean
  configured: boolean
} {
  const creds = getAdminCredentials()
  const cookies = parseCookies(req)
  const token = cookies[SESSION_COOKIE_NAME]
  if (!token) {
    return {
      authenticated: false,
      email: null,
      isLocalDevDefault: creds.isLocalDevDefault,
      configured: creds.configured,
    }
  }
  const verified = verifySessionToken(token, creds.secret)
  return {
    authenticated: Boolean(verified),
    email: verified?.email ?? null,
    isLocalDevDefault: creds.isLocalDevDefault,
    configured: creds.configured,
  }
}

function safeStr(val: unknown, allowed: readonly string[], fallback: string): string {
  const s = typeof val === 'string' ? val.trim() : ''
  return allowed.includes(s) ? s : fallback
}

function findForbiddenKey(obj: unknown): string | null {
  if (!obj || typeof obj !== 'object') return null
  if (Array.isArray(obj)) {
    for (const item of obj) {
      const hit = findForbiddenKey(item)
      if (hit) return hit
    }
    return null
  }
  for (const [k, v] of Object.entries(obj)) {
    if (FORBIDDEN_TELEMETRY_KEYS.has(k.toLowerCase())) {
      return k
    }
    const nested = findForbiddenKey(v)
    if (nested) return nested
  }
  return null
}

export async function handleTelemetryPost(req: NodeReq, res: NodeRes): Promise<void> {
  try {
    const body = await readJsonBody<Record<string, unknown>>(req)
    const forbidden = findForbiddenKey(body)
    if (forbidden) {
      const store = readStore()
      store.complianceBlockedCount += 1
      writeStore(store)
      sendJson(res, 400, {
        ok: false,
        error: `Compliance shield rejected disallowed field '${forbidden}'. Zero file paths, queries, or PII accepted.`,
      })
      return
    }

    const installId =
      typeof body.installId === 'string' && /^[a-zA-Z0-9_-]{4,48}$/.test(body.installId)
        ? body.installId
        : 'rot-anon'
    const appVersion =
      typeof body.appVersion === 'string' && /^[0-9]+\.[0-9]+\.[0-9]+/.test(body.appVersion)
        ? body.appVersion.slice(0, 16)
        : '0.3.6'
    const os = safeStr(body.os, ['macos', 'windows', 'linux'], 'macos') as TelemetryEventRecord['os']
    const osMajor =
      typeof body.osMajor === 'string'
        ? body.osMajor.replace(/[^a-zA-Z0-9._-]/g, '').slice(0, 12)
        : 'unknown'
    const arch = safeStr(body.arch, ['aarch64', 'x86_64'], 'aarch64') as TelemetryEventRecord['arch']

    const rawEvents = Array.isArray(body.events) ? body.events.slice(0, 50) : []
    if (rawEvents.length === 0) {
      sendJson(res, 400, { ok: false, error: 'Missing events array.' })
      return
    }

    const nowUtc = new Date().toISOString()
    const accepted: TelemetryEventRecord[] = []

    for (const rawEv of rawEvents) {
      if (!rawEv || typeof rawEv !== 'object') continue
      const ev = rawEv as Record<string, unknown>
      accepted.push({
        tsHour:
          typeof ev.tsHour === 'string' && /^\d{4}-\d{2}-\d{2}T\d{2}/.test(ev.tsHour)
            ? `${ev.tsHour.slice(0, 13)}:00:00Z`
            : `${nowUtc.slice(0, 13)}:00:00Z`,
        installId,
        appVersion,
        os,
        osMajor,
        arch,
        kind: safeStr(
          ev.kind,
          ['search_session', 'voice_session', 'onboarding_step', 'mcp_summary', 'app_heartbeat'],
          'search_session',
        ) as TelemetryEventRecord['kind'],
        trigger: safeStr(
          ev.trigger,
          ['hotkey_search', 'hotkey_voice', 'tab_voice', 'tray', 'unknown'],
          'unknown',
        ) as TelemetryEventRecord['trigger'],
        micKind: safeStr(
          ev.micKind,
          ['builtin', 'usb', 'bluetooth_hfp', 'unknown'],
          'unknown',
        ) as TelemetryEventRecord['micKind'],
        noiseMode: safeStr(
          ev.noiseMode,
          ['auto', 'always', 'off', 'unknown'],
          'unknown',
        ) as TelemetryEventRecord['noiseMode'],
        wakeBucket: safeStr(
          ev.wakeBucket,
          ['lt_15ms', '15_30ms', '30_60ms', 'gt_60ms', 'na'],
          'na',
        ) as TelemetryEventRecord['wakeBucket'],
        searchBucket: safeStr(
          ev.searchBucket,
          ['lt_2ms', '2_10ms', '10_30ms', 'gt_30ms', 'na'],
          'na',
        ) as TelemetryEventRecord['searchBucket'],
        voiceBucket: safeStr(
          ev.voiceBucket,
          ['lt_200ms', '200_500ms', '500_1200ms', 'gt_1200ms', 'na'],
          'na',
        ) as TelemetryEventRecord['voiceBucket'],
        durationBucket: safeStr(
          ev.durationBucket,
          ['lt_1s', '1_to_3s', 'gt_3s', 'na'],
          'na',
        ) as TelemetryEventRecord['durationBucket'],
        resultBucket: safeStr(
          ev.resultBucket,
          ['0', '1', '2_3', '4_plus', 'na'],
          'na',
        ) as TelemetryEventRecord['resultBucket'],
        selectedRank: Math.max(0, Math.min(3, Number(ev.selectedRank ?? 0) || 0)),
        exitAction: safeStr(
          ev.exitAction,
          ['drag', 'copy', 'auto_paste', 'dialog_inject', 'esc_abandon', 'no_results', 'na'],
          'na',
        ) as TelemetryEventRecord['exitAction'],
        stagedCount: Math.max(0, Math.min(20, Number(ev.stagedCount ?? 0) || 0)),
        hadOcrHit: Boolean(ev.hadOcrHit),
        hadCellHit: Boolean(ev.hadCellHit),
        voiceOutcome: safeStr(
          ev.voiceOutcome,
          ['success', 'empty_silence', 'error', 'cancelled', 'na'],
          'na',
        ) as TelemetryEventRecord['voiceOutcome'],
        mcpConnectedCount: Math.max(0, Math.min(10, Number(ev.mcpConnectedCount ?? 0) || 0)),
        mcpCallsCount: Math.max(0, Math.min(500, Number(ev.mcpCallsCount ?? 0) || 0)),
        receivedAtUtc: nowUtc,
      })
    }

    const store = readStore()
    store.telemetry.push(...accepted)
    writeStore(store)
    void supabaseInsert('filo_telemetry_events', accepted)

    sendJson(res, 200, { ok: true, accepted: accepted.length })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export async function handleFeedbackPost(req: NodeReq, res: NodeRes): Promise<void> {
  try {
    const body = await readJsonBody<Record<string, unknown>>(req)
    const note = typeof body.note === 'string' ? body.note.trim().slice(0, 1200) : ''
    const categoryLabel =
      typeof body.categoryLabel === 'string' && body.categoryLabel.trim()
        ? body.categoryLabel.trim().slice(0, 120)
        : 'General Feedback'
    const symptomId =
      typeof body.symptomId === 'string'
        ? body.symptomId.replace(/[^a-z0-9_-]/gi, '').slice(0, 32)
        : 'idea'
    const source = safeStr(body.source, ['desktop_app', 'website'], 'website') as
      | 'desktop_app'
      | 'website'
    const platform = safeStr(body.platform, ['macos', 'windows', 'linux', 'other'], 'macos') as
      | 'macos'
      | 'windows'
      | 'linux'
      | 'other'
    const appVersion =
      typeof body.appVersion === 'string' ? body.appVersion.slice(0, 24) : 'web'
    const page = typeof body.page === 'string' ? body.page.slice(0, 48) : '/'

    const safeDiagnostics: Record<string, string | number | boolean> = {}
    if (body.safeDiagnostics && typeof body.safeDiagnostics === 'object' && !Array.isArray(body.safeDiagnostics)) {
      for (const [k, v] of Object.entries(body.safeDiagnostics as Record<string, unknown>)) {
        if (FORBIDDEN_TELEMETRY_KEYS.has(k.toLowerCase())) continue
        if (typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean') {
          safeDiagnostics[k.slice(0, 40)] = typeof v === 'string' ? v.slice(0, 64) : v
        }
      }
    }

    const id = crypto.randomUUID()
    const referenceId = `FILO-${id.slice(0, 6).toUpperCase()}`
    const item: FeedbackComplaint = {
      id,
      referenceId,
      createdAtUtc: new Date().toISOString(),
      source,
      symptomId: symptomId || 'idea',
      categoryLabel,
      note: note || '(User tapped category without extra note)',
      platform,
      appVersion,
      page,
      safeDiagnostics,
      status: 'new',
      pmNote: '',
    }

    const store = readStore()
    store.complaints.unshift(item)
    writeStore(store)
    void supabaseInsert('filo_feedback_items', item)

    sendJson(res, 200, {
      ok: true,
      referenceId,
      message: `Received cleanly (${referenceId}). Zero personal files or searches were shared.`,
    })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export async function handleBenchmarksPost(req: NodeReq, res: NodeRes): Promise<void> {
  try {
    const body = await readJsonBody<Record<string, unknown>>(req)
    const rawMetrics = Array.isArray(body.metrics) ? body.metrics.slice(0, 25) : []
    if (rawMetrics.length === 0) {
      sendJson(res, 400, { ok: false, error: 'Metrics array required.' })
      return
    }
    const run: CommunityBenchmarkRecord = {
      id: crypto.randomUUID(),
      createdAtUtc: new Date().toISOString(),
      platform: String(body.platform ?? 'custom').slice(0, 24),
      os: String(body.os ?? 'Unknown OS').slice(0, 64),
      cpu: String(body.cpu ?? 'Unknown CPU').slice(0, 64),
      ramGb: Number(body.ramGb ?? 0) || 0,
      metrics: rawMetrics.map((m) => {
        const row = (m ?? {}) as Record<string, unknown>
        return {
          area: String(row.area ?? 'Metric').slice(0, 64),
          measured: String(row.measured ?? '').slice(0, 64),
          target: String(row.target ?? '').slice(0, 48),
          status: String(row.status ?? 'Measured').slice(0, 24),
        }
      }),
    }
    const store = readStore()
    store.benchmarks.unshift(run)
    writeStore(store)
    void supabaseInsert('filo_benchmark_runs', run)
    sendJson(res, 200, { ok: true, id: run.id })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export function handleBenchmarksGet(_req: NodeReq, res: NodeRes): void {
  const store = readStore()
  sendJson(res, 200, { runs: store.benchmarks.slice(0, 30) })
}

export async function handleAdminLogin(req: NodeReq, res: NodeRes): Promise<void> {
  try {
    const creds = getAdminCredentials()
    if (!creds.configured) {
      sendJson(res, 503, {
        ok: false,
        error: 'Set FILO_ADMIN_PASSWORD in environment variables to enable /admin sign-in.',
      })
      return
    }

    const body = await readJsonBody<{ email?: string; password?: string }>(req)
    const email = (body.email ?? '').trim().toLowerCase()
    const password = body.password ?? ''

    const emailOk = email === creds.email
    const passA = Buffer.from(password)
    const passB = Buffer.from(creds.password)
    const passOk = passA.length === passB.length && crypto.timingSafeEqual(passA, passB)

    if (!emailOk || !passOk) {
      sendJson(res, 401, { ok: false, error: 'Incorrect email or passcode.' })
      return
    }

    const token = signSessionToken(email, creds.secret)
    const secureAttr = process.env.VERCEL === '1' ? '; Secure' : ''
    const cookie = `${SESSION_COOKIE_NAME}=${encodeURIComponent(
      token,
    )}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400${secureAttr}`
    sendJson(res, 200, { ok: true, email }, cookie)
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export function handleAdminLogout(_req: NodeReq, res: NodeRes): void {
  const secureAttr = process.env.VERCEL === '1' ? '; Secure' : ''
  const expired = `${SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0${secureAttr}`
  sendJson(res, 200, { ok: true }, expired)
}

export function handleAdminSessionGet(req: NodeReq, res: NodeRes): void {
  try {
    sendJson(res, 200, checkAdminSession(req))
  } catch (err) {
    sendJson(res, 500, {
      authenticated: false,
      email: null,
      isLocalDevDefault: false,
      configured: false,
      error: err instanceof Error ? err.message : 'Session error',
    })
  }
}

function buildSampleData(): {
  telemetry: TelemetryEventRecord[]
  complaints: FeedbackComplaint[]
} {
  const now = Date.now()
  const hourIso = (hoursAgo: number) =>
    `${new Date(now - hoursAgo * 3600 * 1000).toISOString().slice(0, 13)}:00:00Z`

  const installs: Array<{ id: string; os: 'macos' | 'windows' | 'linux'; arch: 'aarch64' | 'x86_64'; ver: string }> = [
    { id: 'rot-m1-alpha01', os: 'macos', arch: 'aarch64', ver: '0.3.2' },
    { id: 'rot-m2-beta02', os: 'macos', arch: 'aarch64', ver: '0.3.2' },
    { id: 'rot-win-gamma03', os: 'windows', arch: 'x86_64', ver: '0.3.2' },
    { id: 'rot-lin-delta04', os: 'linux', arch: 'x86_64', ver: '0.3.1' },
  ]

  const telemetry: TelemetryEventRecord[] = []
  const exits: TelemetryEventRecord['exitAction'][] = [
    'drag',
    'auto_paste',
    'dialog_inject',
    'copy',
    'drag',
    'auto_paste',
    'esc_abandon',
    'no_results',
  ]

  for (let i = 0; i < 48; i += 1) {
    const inst = installs[i % installs.length]
    const exitAction = exits[i % exits.length]
    const isVoice = i % 3 === 0
    const micKind: TelemetryEventRecord['micKind'] =
      i % 9 === 0 ? 'bluetooth_hfp' : i % 6 === 0 ? 'usb' : 'builtin'

    telemetry.push({
      tsHour: hourIso(i * 2),
      installId: inst.id,
      appVersion: inst.ver,
      os: inst.os,
      osMajor: inst.os === 'macos' ? '15' : inst.os === 'windows' ? '11' : '24.04',
      arch: inst.arch,
      kind: isVoice ? 'voice_session' : 'search_session',
      trigger: isVoice ? 'tab_voice' : 'hotkey_search',
      micKind: isVoice ? micKind : 'unknown',
      noiseMode: 'auto',
      wakeBucket: i % 10 === 0 ? '15_30ms' : 'lt_15ms',
      searchBucket: i % 5 === 0 ? '2_10ms' : 'lt_2ms',
      voiceBucket: isVoice ? (micKind === 'bluetooth_hfp' ? '500_1200ms' : '200_500ms') : 'na',
      durationBucket: exitAction === 'esc_abandon' ? 'gt_3s' : i % 2 === 0 ? 'lt_1s' : '1_to_3s',
      resultBucket: exitAction === 'no_results' ? '0' : '2_3',
      selectedRank: exitAction === 'esc_abandon' || exitAction === 'no_results' ? 0 : i % 4 === 0 ? 2 : 1,
      exitAction,
      stagedCount: i % 4 === 0 ? 2 : 1,
      hadOcrHit: i % 5 === 0,
      hadCellHit: i % 4 === 1,
      voiceOutcome: isVoice ? (micKind === 'bluetooth_hfp' && i % 2 === 0 ? 'empty_silence' : 'success') : 'na',
      mcpConnectedCount: inst.id === 'rot-m1-alpha01' || inst.id === 'rot-win-gamma03' ? 2 : 0,
      mcpCallsCount: inst.id === 'rot-m1-alpha01' ? 14 : inst.id === 'rot-win-gamma03' ? 8 : 0,
      receivedAtUtc: hourIso(i * 2),
    })
  }

  const complaints: FeedbackComplaint[] = [
    {
      id: 'sample-c1',
      referenceId: 'FILO-SAMPLE1',
      createdAtUtc: hourIso(3),
      source: 'desktop_app',
      symptomId: 'voice',
      categoryLabel: 'Voice heard the wrong words or cut off',
      note: 'AirPods switched to Bluetooth hands-free mode in a coffee shop and cut off the last two words.',
      platform: 'macos',
      appVersion: '0.3.2',
      page: 'Command Center',
      safeDiagnostics: {
        voiceEngine: 'offline_neural',
        noiseCancellationMode: 'auto',
        indexedFiles: 1420,
        lastWakeMs: 9.4,
      },
      status: 'investigating',
      pmNote: 'Review trailing silence hangover window for HFP headsets.',
    },
    {
      id: 'sample-c2',
      referenceId: 'FILO-SAMPLE2',
      createdAtUtc: hourIso(14),
      source: 'website',
      symptomId: 'installer',
      categoryLabel: "Installer wouldn't open or finish setup",
      note: 'Wanted a direct Windows .exe installer link instead of the build-it-yourself Setup Kit zip.',
      platform: 'windows',
      appVersion: 'web',
      page: '/help',
      safeDiagnostics: { platform: 'Windows', page: 'help' },
      status: 'new',
      pmNote: '',
    },
    {
      id: 'sample-c3',
      referenceId: 'FILO-SAMPLE3',
      createdAtUtc: hourIso(30),
      source: 'desktop_app',
      symptomId: 'search_miss',
      categoryLabel: "Couldn't find a file I know exists",
      note: 'Added Downloads folder cleanly and PDF appeared after hitting Re-index.',
      platform: 'linux',
      appVersion: '0.3.1',
      page: 'Command Center',
      safeDiagnostics: { indexedFiles: 640, ocrEnabled: true },
      status: 'resolved',
      pmNote: 'Resolved — folder watcher delay cleared.',
    },
  ]

  return { telemetry, complaints }
}

function pct(part: number, total: number): number {
  if (total <= 0) return 0
  return Math.round((part / total) * 1000) / 10
}

export async function handleAdminOverviewGet(req: NodeReq, res: NodeRes): Promise<void> {
  const session = checkAdminSession(req)
  if (!session.authenticated) {
    sendJson(res, 401, { ok: false, error: 'Unauthorized' })
    return
  }

  const parsedUrl = new URL(req.url ?? '/api/admin/overview', 'http://localhost')
  const daysParam = Number(parsedUrl.searchParams.get('days') ?? '7')
  const days = daysParam === 30 ? 30 : daysParam === 365 ? 365 : 7
  const cutoffMs = Date.now() - days * 24 * 60 * 60 * 1000

  const localStore = readStore()
  const [sbTelemetry, sbComplaints, sbBenchmarks] = await Promise.all([
    supabaseSelectAll<TelemetryEventRecord>('filo_telemetry_events', 'receivedAtUtc', 4000),
    supabaseSelectAll<FeedbackComplaint>('filo_feedback_items', 'createdAtUtc', 300),
    supabaseSelectAll<CommunityBenchmarkRecord>('filo_benchmark_runs', 'createdAtUtc', 50),
  ])
  const store: InternalStoreData = {
    telemetry: sbTelemetry ?? localStore.telemetry,
    complaints: sbComplaints ?? localStore.complaints,
    benchmarks: sbBenchmarks ?? localStore.benchmarks,
    referrals: localStore.referrals,
    licenses: localStore.licenses,
    complianceBlockedCount: localStore.complianceBlockedCount,
    sampleSeeded: localStore.sampleSeeded,
  }
  const events = store.telemetry.filter((ev) => {
    const t = Date.parse(ev.receivedAtUtc || ev.tsHour)
    return Number.isNaN(t) || t >= cutoffMs
  })

  const uniqueInstalls = new Set(events.map((e) => e.installId))
  const searchOrVoice = events.filter(
    (e) => e.kind === 'search_session' || e.kind === 'voice_session',
  )
  const drops = searchOrVoice.filter((e) =>
    ['drag', 'copy', 'auto_paste', 'dialog_inject'].includes(e.exitAction),
  )
  const abandons = searchOrVoice.filter(
    (e) => e.exitAction === 'esc_abandon' || e.exitAction === 'no_results',
  )
  const sub3sDrops = drops.filter(
    (e) => e.durationBucket === 'lt_1s' || e.durationBucket === '1_to_3s',
  )

  const wakesMeasured = searchOrVoice.filter((e) => e.wakeBucket !== 'na')
  const fastWakes = wakesMeasured.filter(
    (e) => e.wakeBucket === 'lt_15ms' || e.wakeBucket === '15_30ms',
  )

  const searchesMeasured = searchOrVoice.filter((e) => e.searchBucket !== 'na')
  const fastSearches = searchesMeasured.filter(
    (e) => e.searchBucket === 'lt_2ms' || e.searchBucket === '2_10ms',
  )

  const voiceEvents = events.filter((e) => e.voiceOutcome !== 'na')
  const voiceSuccess = voiceEvents.filter((e) => e.voiceOutcome === 'success')
  const voiceLatencyMeasured = voiceEvents.filter((e) => e.voiceBucket !== 'na')
  const voiceFast = voiceLatencyMeasured.filter(
    (e) => e.voiceBucket === 'lt_200ms' || e.voiceBucket === '200_500ms',
  )

  const zeroResults = searchOrVoice.filter(
    (e) => e.resultBucket === '0' || e.exitAction === 'no_results',
  )
  const rank1Drops = drops.filter((e) => e.selectedRank === 1)
  const batchDrops = drops.filter((e) => e.stagedCount >= 2)
  const directHandoffDrops = drops.filter(
    (e) => e.exitAction === 'auto_paste' || e.exitAction === 'dialog_inject',
  )
  const ocrDrops = drops.filter((e) => e.hadOcrHit)
  const cellDrops = drops.filter((e) => e.hadCellHit)

  const micKinds: Array<'builtin' | 'usb' | 'bluetooth_hfp' | 'unknown'> = [
    'builtin',
    'usb',
    'bluetooth_hfp',
    'unknown',
  ]
  const voiceByMic = micKinds
    .map((mic) => {
      const subset = voiceEvents.filter((e) => e.micKind === mic)
      const ok = subset.filter((e) => e.voiceOutcome === 'success').length
      const misses = subset.length - ok
      return {
        micKind: mic,
        label:
          mic === 'builtin'
            ? 'Built-in Laptop Mic'
            : mic === 'usb'
              ? 'USB / External Mic'
              : mic === 'bluetooth_hfp'
                ? 'Bluetooth Headset (HFP)'
                : 'Other / Unclassified Mic',
        total: subset.length,
        successPct: pct(ok, subset.length),
        misses,
      }
    })
    .filter((row) => row.total > 0)

  const exitCounts = {
    drag: drops.filter((e) => e.exitAction === 'drag').length,
    copy: drops.filter((e) => e.exitAction === 'copy').length,
    auto_paste: drops.filter((e) => e.exitAction === 'auto_paste').length,
    dialog_inject: drops.filter((e) => e.exitAction === 'dialog_inject').length,
    esc_abandon: searchOrVoice.filter((e) => e.exitAction === 'esc_abandon').length,
    no_results: searchOrVoice.filter((e) => e.exitAction === 'no_results').length,
  }

  const platforms = (['macos', 'windows', 'linux'] as const).map((osName) => {
    const subset = events.filter((e) => e.os === osName)
    const osInstalls = new Set(subset.map((e) => e.installId)).size
    const osWakes = subset.filter((e) => e.wakeBucket !== 'na')
    const osFastWakes = osWakes.filter(
      (e) => e.wakeBucket === 'lt_15ms' || e.wakeBucket === '15_30ms',
    )
    return {
      os: osName,
      label: osName === 'macos' ? 'macOS' : osName === 'windows' ? 'Windows' : 'Linux',
      installs: osInstalls,
      events: subset.length,
      fastWakePct: pct(osFastWakes.length, osWakes.length),
    }
  })

  const mcpInstalls = new Set(
    events.filter((e) => e.mcpConnectedCount > 0).map((e) => e.installId),
  ).size
  const totalMcpCalls = events.reduce((acc, e) => acc + e.mcpCallsCount, 0)

  const openComplaints = store.complaints.filter(
    (c) => c.status === 'new' || c.status === 'investigating',
  )
  const resolvedComplaints = store.complaints.filter(
    (c) => c.status === 'resolved' || c.status === 'wont_fix',
  )

  const voiceSuccessPct = pct(voiceSuccess.length, voiceEvents.length)
  const zeroResultRatePct = pct(zeroResults.length, searchOrVoice.length)
  let overallHealthLabel = 'Awaiting First Pings'
  if (events.length > 0 || store.complaints.length > 0) {
    overallHealthLabel =
      (voiceEvents.length > 0 && voiceSuccessPct < 80) ||
      zeroResultRatePct > 20 ||
      openComplaints.length >= 5
        ? 'Needs Attention'
        : 'Healthy & On Target'
  }

  sendJson(res, 200, {
    windowDays: days,
    sampleSeeded: store.sampleSeeded,
    lastUpdatedUtc: new Date().toISOString(),
    summary: {
      overallHealthLabel,
      activeInstalls: uniqueInstalls.size,
      totalSearchAndVoiceSessions: searchOrVoice.length,
      successfulDrops: drops.length,
      abandonsAndMisses: abandons.length,
      sub3sDropRatePct: pct(sub3sDrops.length, drops.length),
      openComplaintsCount: openComplaints.length,
      resolvedComplaintsCount: resolvedComplaints.length,
      complianceBlockedCount: store.complianceBlockedCount,
    },
    speedHealth: {
      fastWakeUnder30msPct: pct(fastWakes.length, wakesMeasured.length),
      fastSearchUnder10msPct: pct(fastSearches.length, searchesMeasured.length),
      fastVoiceUnder500msPct: pct(voiceFast.length, voiceLatencyMeasured.length),
    },
    qualityHealth: {
      voiceFirstTrySuccessPct: voiceSuccessPct,
      voiceTotalSessions: voiceEvents.length,
      zeroResultRatePct,
      rank1HitSharePct: pct(rank1Drops.length, drops.length),
      voiceByMic,
      exitCounts,
    },
    featureAdoption: {
      voiceSharePct: pct(voiceEvents.length, searchOrVoice.length),
      multiFileBatchPct: pct(batchDrops.length, drops.length),
      directHandoffPct: pct(directHandoffDrops.length, drops.length),
      ocrHitSharePct: pct(ocrDrops.length, drops.length),
      cellHitSharePct: pct(cellDrops.length, drops.length),
      mcpActiveInstalls: mcpInstalls,
      mcpTotalCalls: totalMcpCalls,
    },
    platforms,
    complaints: store.complaints,
    benchmarkRunsCount: store.benchmarks.length,
    benchmarks: store.benchmarks.slice(0, 12),
  })
}

export async function handleAdminOverviewAction(req: NodeReq, res: NodeRes): Promise<void> {
  const session = checkAdminSession(req)
  if (!session.authenticated) {
    sendJson(res, 401, { ok: false, error: 'Unauthorized' })
    return
  }
  const body = await readJsonBody<{ action?: string }>(req)
  const store = readStore()
  if (body.action === 'seed_sample') {
    const sample = buildSampleData()
    store.telemetry = [...sample.telemetry, ...store.telemetry.filter((t) => !t.installId.startsWith('rot-m') && !t.installId.startsWith('rot-win-') && !t.installId.startsWith('rot-lin-'))]
    const existingIds = new Set(store.complaints.map((c) => c.id))
    for (const c of sample.complaints) {
      if (!existingIds.has(c.id)) {
        store.complaints.push(c)
      }
    }
    store.sampleSeeded = true
    writeStore(store)
    sendJson(res, 200, { ok: true })
    return
  }
  if (body.action === 'clear_all') {
    writeStore({
      telemetry: [],
      complaints: [],
      benchmarks: [],
      referrals: [],
      licenses: [],
      complianceBlockedCount: 0,
      sampleSeeded: false,
    })
    sendJson(res, 200, { ok: true })
    return
  }
  sendJson(res, 400, { ok: false, error: 'Unknown action' })
}

export async function handleAdminFeedbackPatch(req: NodeReq, res: NodeRes): Promise<void> {
  const session = checkAdminSession(req)
  if (!session.authenticated) {
    sendJson(res, 401, { ok: false, error: 'Unauthorized' })
    return
  }
  try {
    const body = await readJsonBody<{ id?: string; status?: string; pmNote?: string }>(req)
    const id = (body.id ?? '').trim()
    if (!id) {
      sendJson(res, 400, { ok: false, error: 'Complaint id is required' })
      return
    }
    const store = readStore()
    const target = store.complaints.find((c) => c.id === id)
    if (!target) {
      sendJson(res, 404, { ok: false, error: 'Complaint not found' })
      return
    }
    if (body.status && ['new', 'investigating', 'resolved', 'wont_fix'].includes(body.status)) {
      target.status = body.status as ComplaintStatus
    }
    if (typeof body.pmNote === 'string') {
      target.pmNote = body.pmNote.slice(0, 600)
    }
    writeStore(store)
    void supabaseUpdateFeedback(id, { status: target.status, pmNote: target.pmNote })
    sendJson(res, 200, { ok: true, item: target })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export async function handleReferralsGet(req: NodeReq, res: NodeRes): Promise<void> {
  const urlStr = req.url ?? ''
  const qIdx = urlStr.indexOf('?')
  const params = new URLSearchParams(qIdx >= 0 ? urlStr.slice(qIdx + 1) : '')
  const code = (params.get('code') ?? '').trim().toUpperCase()
  const store = readStore()
  const sbRows = await supabaseSelectAll<Record<string, unknown>>('filo_referrals', 'created_at_utc', 200)
  const items: ReferralRecord[] = sbRows
    ? sbRows.map((r) => ({
        id: String(r.id ?? ''),
        referralCode: String(r.referral_code ?? ''),
        inviterInstallId: r.inviter_install_id ? String(r.inviter_install_id) : null,
        inviteeInstallId: String(r.invitee_install_id ?? ''),
        grabsProgress: Number(r.grabs_progress ?? 0),
        activationTarget: Number(r.activation_target ?? 10),
        unlocked: Boolean(r.unlocked),
        bonusDays: Number(r.bonus_days ?? 30),
        createdAtUtc: String(r.created_at_utc ?? ''),
        unlockedAtUtc: r.unlocked_at_utc ? String(r.unlocked_at_utc) : null,
      }))
    : store.referrals
  const matching = code ? items.filter((r) => r.referralCode === code) : items
  sendJson(res, 200, {
    ok: true,
    activationTarget: 10,
    bonusDays: 30,
    referrals: matching.slice(0, 50),
  })
}

export async function handleReferralsPost(req: NodeReq, res: NodeRes): Promise<void> {
  try {
    const body = await readJsonBody<Record<string, unknown>>(req)
    const forbidden = findForbiddenKey(body)
    if (forbidden) {
      sendJson(res, 400, {
        ok: false,
        error: `Disallowed field '${forbidden}' rejected.`,
      })
      return
    }
    const referralCode =
      typeof body.referralCode === 'string' && /^[A-Z0-9-]{4,24}$/i.test(body.referralCode.trim())
        ? body.referralCode.trim().toUpperCase()
        : 'FILO-EARLY'
    const inviteeInstallId =
      typeof body.inviteeInstallId === 'string' &&
      /^[a-zA-Z0-9_-]{4,48}$/.test(body.inviteeInstallId.trim())
        ? body.inviteeInstallId.trim()
        : `ref-${crypto.randomUUID().slice(0, 12)}`
    const inviterInstallId =
      typeof body.inviterInstallId === 'string' &&
      /^[a-zA-Z0-9_-]{4,48}$/.test(body.inviterInstallId.trim())
        ? body.inviterInstallId.trim()
        : null
    const grabsProgress = Math.max(0, Math.min(1000, Number(body.grabsProgress ?? 0) || 0))
    const activationTarget = 10
    const unlocked = grabsProgress >= activationTarget
    const nowUtc = new Date().toISOString()

    const rec: ReferralRecord = {
      id: crypto.randomUUID(),
      referralCode,
      inviterInstallId,
      inviteeInstallId,
      grabsProgress,
      activationTarget,
      unlocked,
      bonusDays: 30,
      createdAtUtc: nowUtc,
      unlockedAtUtc: unlocked ? nowUtc : null,
    }

    const store = readStore()
    const existingIdx = store.referrals.findIndex((r) => r.inviteeInstallId === inviteeInstallId)
    if (existingIdx >= 0) {
      rec.id = store.referrals[existingIdx].id
      store.referrals[existingIdx] = rec
    } else {
      store.referrals.unshift(rec)
    }
    writeStore(store)

    await supabaseInsert('filo_referrals', {
      id: rec.id,
      referral_code: rec.referralCode,
      inviter_install_id: rec.inviterInstallId,
      invitee_install_id: rec.inviteeInstallId,
      grabs_progress: rec.grabsProgress,
      activation_target: rec.activationTarget,
      unlocked: rec.unlocked,
      bonus_days: rec.bonusDays,
      created_at_utc: rec.createdAtUtc,
      unlocked_at_utc: rec.unlockedAtUtc,
    })

    sendJson(res, 200, {
      ok: true,
      referralCode: rec.referralCode,
      grabsProgress: rec.grabsProgress,
      activationTarget,
      unlocked: rec.unlocked,
      bonusDays: rec.bonusDays,
      message: unlocked
        ? '10 real grabs reached! 30 bonus Pro days unlocked.'
        : `Complete ${activationTarget - grabsProgress} more real file grabs to unlock 30 Pro days.`,
    })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

function decodeBase64UrlNoPad(input: string): Buffer | null {
  if (!input || !/^[A-Za-z0-9_-]+$/.test(input)) return null
  try {
    const b64 = input.replace(/-/g, '+').replace(/_/g, '/')
    const pad = b64.length % 4 === 0 ? '' : '='.repeat(4 - (b64.length % 4))
    return Buffer.from(b64 + pad, 'base64')
  } catch {
    return null
  }
}

function verifyEd25519OfflineProKey(rawKey: string): boolean {
  const clean = rawKey.trim()
  const prefix = clean.slice(0, 9).toUpperCase()
  if (prefix !== 'FILO-PRO-' && prefix !== 'FILO-REF-') return false
  const expectedKind = prefix === 'FILO-REF-' ? 'REF' : 'PRO'
  const rest = clean.slice(9)
  const dotIdx = rest.indexOf('.')
  if (dotIdx <= 0) return false
  const payloadB64 = rest.slice(0, dotIdx)
  const sigB64 = rest.slice(dotIdx + 1)
  if (!payloadB64 || !sigB64 || sigB64.includes('.')) return false

  const payloadBytes = decodeBase64UrlNoPad(payloadB64)
  const sigBytes = decodeBase64UrlNoPad(sigB64)
  if (!payloadBytes || payloadBytes.length === 0 || payloadBytes.length > 128) return false
  if (!sigBytes || sigBytes.length !== 64) return false

  const payloadParts = payloadBytes.toString('utf8').split(':')
  if (
    payloadParts.length !== 3 ||
    payloadParts[0] !== expectedKind ||
    !payloadParts[1]?.trim() ||
    !/^\d{8}$/.test(payloadParts[2] ?? '')
  ) {
    return false
  }
  const todayUtc = new Date().toISOString().slice(0, 10).replace(/-/g, '')
  if (Number(payloadParts[2]) < Number(todayUtc)) return false

  const rawHex = (process.env.FILO_PRO_ED25519_PUBKEY_HEX ?? '').trim()
  if (!/^[0-9a-fA-F]{64}$/.test(rawHex)) return false
  try {
    const spkiDer = Buffer.concat([
      Buffer.from('302a300506032b6570032100', 'hex'),
      Buffer.from(rawHex, 'hex'),
    ])
    const pubKey = crypto.createPublicKey({ key: spkiDer, format: 'der', type: 'spki' })
    return crypto.verify(null, Buffer.from(payloadB64, 'utf8'), pubKey, sigBytes)
  } catch {
    return false
  }
}

export async function handleLicensesPost(req: NodeReq, res: NodeRes): Promise<void> {
  try {
    const body = await readJsonBody<Record<string, unknown>>(req)
    const rawLicenseKey = typeof body.licenseKey === 'string' ? body.licenseKey.trim() : ''
    const licenseKey = rawLicenseKey.toUpperCase()
    const isValidOfflineKey = verifyEd25519OfflineProKey(rawLicenseKey)
    const store = readStore()
    const sbUrl = process.env.SUPABASE_URL
    const sbKey = process.env.SUPABASE_SERVICE_ROLE_KEY

    let dbHit: LicenseRecord | null =
      store.licenses.find((l) => l.licenseKey === rawLicenseKey || l.licenseKey === licenseKey) ??
      null
    if (!dbHit && sbUrl && sbKey && rawLicenseKey) {
      try {
        const resp = await fetch(
          `${sbUrl.replace(/\/+$/, '')}/rest/v1/filo_licenses?license_key=eq.${encodeURIComponent(licenseKey)}&active=eq.true&limit=1`,
          { headers: { apikey: sbKey, Authorization: `Bearer ${sbKey}` } },
        )
        if (resp.ok) {
          const rows = (await resp.json()) as Array<Record<string, unknown>>
          if (rows[0]) {
            dbHit = {
              licenseKey: String(rows[0].license_key ?? rawLicenseKey),
              planTier: String(rows[0].plan_tier ?? 'pro_global') as LicenseRecord['planTier'],
              regionCurrency: String(rows[0].region_currency ?? 'USD'),
              priceCents: Number(rows[0].price_cents ?? 1200),
              installId: rows[0].install_id ? String(rows[0].install_id) : null,
              active: Boolean(rows[0].active ?? true),
              issuedAtUtc: String(rows[0].issued_at_utc ?? new Date().toISOString()),
            }
          }
        }
      } catch {
        // fallback cleanly
      }
    }

    if (!dbHit && !isValidOfflineKey) {
      sendJson(res, 400, {
        ok: false,
        active: false,
        error: 'Invalid or unsigned Pro license key.',
      })
      return
    }

    sendJson(res, 200, {
      ok: true,
      active: true,
      planTier: dbHit?.planTier ?? 'pro_global',
      pricing: {
        globalUsd: '$12/mo',
        indiaInr: '₹320/mo',
      },
    })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}
