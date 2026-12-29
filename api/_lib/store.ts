import crypto from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import {
  getSupabaseConfig,
  sbDeleteAll,
  sbInsert,
  sbPatchFeedback,
  sbSelectAll,
} from './supabase.js'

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
  exitAction:
    | 'drag'
    | 'copy'
    | 'copy_text'
    | 'ide_at_path'
    | 'auto_paste'
    | 'dialog_inject'
    | 'esc_abandon'
    | 'no_results'
    | 'na'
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

interface InternalStoreData {
  telemetry: TelemetryEventRecord[]
  complaints: FeedbackComplaint[]
  benchmarks: CommunityBenchmarkRecord[]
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
    complianceBlockedCount: data.complianceBlockedCount,
    sampleSeeded: data.sampleSeeded,
  }
  try {
    fs.writeFileSync(STORE_PATH, JSON.stringify(trimmed, null, 2), 'utf8')
  } catch {
    // Non-fatal in read-only or ephemeral sandbox edge cases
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

// Ephemeral in-memory rate limiter keyed by one-way SHA-256 digest (never persisted or logged).
const rateLimitBuckets = new Map<string, { count: number; resetAtMs: number }>()

function isRateLimited(bucket: string, req: NodeReq, maxPerWindow: number, windowMs = 60_000): boolean {
  const rawForwarded = getHeader(req, 'x-forwarded-for').split(',')[0]?.trim() || getHeader(req, 'x-real-ip').trim() || 'anon'
  const digest = crypto.createHash('sha256').update(`${bucket}:${rawForwarded}`).digest('hex').slice(0, 16)
  const key = `${bucket}:${digest}`
  const now = Date.now()
  if (rateLimitBuckets.size > 2000) {
    for (const [k, v] of rateLimitBuckets.entries()) {
      if (v.resetAtMs <= now) rateLimitBuckets.delete(k)
    }
  }
  const existing = rateLimitBuckets.get(key)
  if (!existing || existing.resetAtMs <= now) {
    rateLimitBuckets.set(key, { count: 1, resetAtMs: now + windowMs })
    return false
  }
  existing.count += 1
  return existing.count > maxPerWindow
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
      email: envEmail || 'duskiflake@gmail.com',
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
      email: envEmail || 'duskiflake@gmail.com',
      password: '',
      secret: envSecret || crypto.randomBytes(32).toString('hex'),
      isLocalDevDefault: false,
      configured: false,
    }
  }

  // Local development convenience fallback (never used in production builds)
  return {
    email: envEmail || 'duskiflake@gmail.com',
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
  if (isRateLimited('telemetry', req, 120)) {
    sendJson(res, 429, { ok: false, error: 'Too many telemetry batches. Slow down.' })
    return
  }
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
        : '0.5.0'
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
          [
            'drag',
            'copy',
            'copy_text',
            'ide_at_path',
            'auto_paste',
            'dialog_inject',
            'esc_abandon',
            'no_results',
            'na',
          ],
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

    if (getSupabaseConfig()) {
      const sbRes = await sbInsert('filo_telemetry_events', accepted)
      if (!sbRes.ok) {
        sendJson(res, 502, { ok: false, error: sbRes.error || 'Telemetry storage error' })
        return
      }
    } else {
      const store = readStore()
      store.telemetry.push(...accepted)
      writeStore(store)
    }

    sendJson(res, 200, { ok: true, accepted: accepted.length })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export async function handleFeedbackPost(req: NodeReq, res: NodeRes): Promise<void> {
  if (isRateLimited('feedback', req, 15)) {
    sendJson(res, 429, { ok: false, error: 'Too many feedback submissions. Please wait a minute.' })
    return
  }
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

    if (getSupabaseConfig()) {
      const sbRes = await sbInsert('filo_feedback_items', item)
      if (!sbRes.ok) {
        sendJson(res, 502, { ok: false, error: sbRes.error || 'Feedback storage error' })
        return
      }
    } else {
      const store = readStore()
      store.complaints.unshift(item)
      writeStore(store)
    }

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
  if (isRateLimited('benchmarks', req, 20)) {
    sendJson(res, 429, { ok: false, error: 'Too many benchmark uploads. Please wait a minute.' })
    return
  }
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
    if (getSupabaseConfig()) {
      const sbRes = await sbInsert('filo_benchmark_runs', run)
      if (!sbRes.ok) {
        sendJson(res, 502, { ok: false, error: sbRes.error || 'Benchmark storage error' })
        return
      }
    } else {
      const store = readStore()
      store.benchmarks.unshift(run)
      writeStore(store)
    }
    sendJson(res, 200, { ok: true, id: run.id })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}

export async function handleBenchmarksGet(_req: NodeReq, res: NodeRes): Promise<void> {
  if (getSupabaseConfig()) {
    const sbRes = await sbSelectAll<CommunityBenchmarkRecord>('filo_benchmark_runs', 'createdAtUtc', 50)
    if (!sbRes.ok) {
      sendJson(res, 502, { ok: false, error: sbRes.error || 'Benchmark query failed', runs: [] })
      return
    }
    sendJson(res, 200, { runs: (sbRes.data ?? []).slice(0, 30) })
    return
  }
  const store = readStore()
  sendJson(res, 200, { runs: store.benchmarks.slice(0, 30) })
}

export async function handleAdminLogin(req: NodeReq, res: NodeRes): Promise<void> {
  if (isRateLimited('admin_login', req, 12)) {
    sendJson(res, 429, { ok: false, error: 'Too many sign-in attempts. Please wait a minute.' })
    return
  }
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
    { id: 'rot-m1-alpha01', os: 'macos', arch: 'aarch64', ver: '0.5.0' },
    { id: 'rot-m2-beta02', os: 'macos', arch: 'aarch64', ver: '0.5.0' },
    { id: 'rot-win-gamma03', os: 'windows', arch: 'x86_64', ver: '0.5.0' },
    { id: 'rot-lin-delta04', os: 'linux', arch: 'x86_64', ver: '0.5.0' },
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
      id: '00000000-0000-4000-8000-000000000001',
      referenceId: 'FILO-SAMPLE1',
      createdAtUtc: hourIso(3),
      source: 'desktop_app',
      symptomId: 'voice',
      categoryLabel: 'Voice heard the wrong words or cut off',
      note: 'AirPods switched to Bluetooth hands-free mode in a coffee shop and cut off the last two words.',
      platform: 'macos',
      appVersion: '0.5.0',
      page: 'Settings',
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
      id: '00000000-0000-4000-8000-000000000002',
      referenceId: 'FILO-SAMPLE2',
      createdAtUtc: hourIso(14),
      source: 'website',
      symptomId: 'installer',
      categoryLabel: "Installer wouldn't open or finish setup",
      note: 'Checked Windows setup checksum after download and wanted clearer SmartScreen guidance.',
      platform: 'windows',
      appVersion: 'web',
      page: '/help',
      safeDiagnostics: { platform: 'Windows', page: 'help' },
      status: 'new',
      pmNote: '',
    },
    {
      id: '00000000-0000-4000-8000-000000000003',
      referenceId: 'FILO-SAMPLE3',
      createdAtUtc: hourIso(30),
      source: 'desktop_app',
      symptomId: 'search_miss',
      categoryLabel: "Couldn't find a file I know exists",
      note: 'Added Downloads folder cleanly and PDF appeared after hitting Re-index.',
      platform: 'linux',
      appVersion: '0.5.0',
      page: 'Settings',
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
  let store: InternalStoreData = localStore

  if (getSupabaseConfig()) {
    const [sbTelemetry, sbComplaints, sbBenchmarks] = await Promise.all([
      sbSelectAll<TelemetryEventRecord>('filo_telemetry_events', 'receivedAtUtc', 4000),
      sbSelectAll<FeedbackComplaint>('filo_feedback_items', 'createdAtUtc', 300),
      sbSelectAll<CommunityBenchmarkRecord>('filo_benchmark_runs', 'createdAtUtc', 50),
    ])
    if (!sbTelemetry.ok || !sbComplaints.ok || !sbBenchmarks.ok) {
      sendJson(res, 502, {
        ok: false,
        error:
          sbTelemetry.error ||
          sbComplaints.error ||
          sbBenchmarks.error ||
          'Failed to query Supabase admin data.',
      })
      return
    }
    const complaints = sbComplaints.data ?? []
    store = {
      telemetry: sbTelemetry.data ?? [],
      complaints,
      benchmarks: sbBenchmarks.data ?? [],
      complianceBlockedCount: localStore.complianceBlockedCount,
      sampleSeeded:
        complaints.some((c) => c.id === '00000000-0000-4000-8000-000000000001') ||
        localStore.sampleSeeded,
    }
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
    ['drag', 'copy', 'copy_text', 'ide_at_path', 'auto_paste', 'dialog_inject'].includes(
      e.exitAction,
    ),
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
    copy_text: drops.filter((e) => e.exitAction === 'copy_text').length,
    ide_at_path: drops.filter((e) => e.exitAction === 'ide_at_path').length,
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
  let body: { action?: string }
  try {
    body = await readJsonBody<{ action?: string }>(req)
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
    return
  }
  const store = readStore()
  const useSupabase = Boolean(getSupabaseConfig())

  if (body.action === 'seed_sample') {
    const sample = buildSampleData()
    if (useSupabase) {
      const telRes = await sbInsert('filo_telemetry_events', sample.telemetry)
      if (!telRes.ok) {
        sendJson(res, 502, { ok: false, error: telRes.error || 'Failed to seed Supabase telemetry' })
        return
      }
      const fbRes = await sbInsert('filo_feedback_items', sample.complaints, {
        upsertOnConflict: 'id',
      })
      if (!fbRes.ok) {
        sendJson(res, 502, { ok: false, error: fbRes.error || 'Failed to seed Supabase complaints' })
        return
      }
    }
    store.telemetry = [
      ...sample.telemetry,
      ...store.telemetry.filter(
        (t) =>
          !t.installId.startsWith('rot-m') &&
          !t.installId.startsWith('rot-win-') &&
          !t.installId.startsWith('rot-lin-'),
      ),
    ]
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
    if (useSupabase) {
      const [rTel, rFb, rBench] = await Promise.all([
        sbDeleteAll('filo_telemetry_events'),
        sbDeleteAll('filo_feedback_items'),
        sbDeleteAll('filo_benchmark_runs'),
      ])
      if (!rTel.ok || !rFb.ok || !rBench.ok) {
        sendJson(res, 502, {
          ok: false,
          error: rTel.error || rFb.error || rBench.error || 'Failed to clear Supabase tables',
        })
        return
      }
    }
    writeStore({
      telemetry: [],
      complaints: [],
      benchmarks: [],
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
    const patch: { status?: ComplaintStatus; pmNote?: string } = {}
    if (body.status && ['new', 'investigating', 'resolved', 'wont_fix'].includes(body.status)) {
      patch.status = body.status as ComplaintStatus
    }
    if (typeof body.pmNote === 'string') {
      patch.pmNote = body.pmNote.slice(0, 600)
    }

    if (getSupabaseConfig()) {
      const sbRes = await sbPatchFeedback(id, patch)
      if (!sbRes.ok) {
        sendJson(res, 502, { ok: false, error: sbRes.error || 'Failed to update Supabase complaint' })
        return
      }
      if (!sbRes.data?.found) {
        sendJson(res, 404, { ok: false, error: 'Complaint not found' })
        return
      }
      const store = readStore()
      const cached = store.complaints.find((c) => c.id === id)
      if (cached) {
        if (patch.status) cached.status = patch.status
        if (patch.pmNote !== undefined) cached.pmNote = patch.pmNote
        writeStore(store)
      }
      sendJson(res, 200, { ok: true, id, ...patch })
      return
    }

    const store = readStore()
    const target = store.complaints.find((c) => c.id === id)
    if (!target) {
      sendJson(res, 404, { ok: false, error: 'Complaint not found' })
      return
    }
    if (patch.status) target.status = patch.status
    if (patch.pmNote !== undefined) target.pmNote = patch.pmNote
    writeStore(store)
    sendJson(res, 200, { ok: true, item: target })
  } catch (err) {
    sendJson(res, 400, { ok: false, error: err instanceof Error ? err.message : 'Bad request' })
  }
}


