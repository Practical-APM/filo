export interface SupabaseResult<T = unknown> {
  ok: boolean
  data?: T
  error?: string
  status?: number
}

export function getSupabaseConfig(): { url: string; serviceKey: string } | null {
  const url = (process.env.SUPABASE_URL ?? process.env.NEXT_PUBLIC_SUPABASE_URL ?? '').trim()
  const serviceKey = (process.env.SUPABASE_SERVICE_ROLE_KEY ?? '').trim()
  if (!url || !serviceKey) return null
  return { url: url.replace(/\/+$/, ''), serviceKey }
}

function authHeaders(serviceKey: string, extra?: Record<string, string>): Record<string, string> {
  return {
    apikey: serviceKey,
    Authorization: `Bearer ${serviceKey}`,
    'Content-Type': 'application/json',
    ...extra,
  }
}

export async function sbInsert(
  table: string,
  row: unknown,
  opts?: { upsertOnConflict?: string },
): Promise<SupabaseResult> {
  const cfg = getSupabaseConfig()
  if (!cfg) return { ok: false, error: 'Supabase not configured' }
  const query = opts?.upsertOnConflict
    ? `?on_conflict=${encodeURIComponent(opts.upsertOnConflict)}`
    : ''
  const prefer = opts?.upsertOnConflict
    ? 'resolution=merge-duplicates,return=minimal'
    : 'return=minimal'
  try {
    const resp = await fetch(`${cfg.url}/rest/v1/${table}${query}`, {
      method: 'POST',
      headers: authHeaders(cfg.serviceKey, { Prefer: prefer }),
      body: JSON.stringify(row),
    })
    if (!resp.ok) {
      const detail = await resp.text().catch(() => '')
      return {
        ok: false,
        status: resp.status,
        error: `Supabase insert into ${table} failed (${resp.status}): ${detail.slice(0, 180)}`,
      }
    }
    return { ok: true, status: resp.status }
  } catch (err) {
    return { ok: false, error: `Supabase network error (${table}): ${String(err)}` }
  }
}

export async function sbSelectAll<T>(
  table: string,
  orderCol: string,
  limit = 1000,
): Promise<SupabaseResult<T[]>> {
  const cfg = getSupabaseConfig()
  if (!cfg) return { ok: false, error: 'Supabase not configured' }
  try {
    const url = `${cfg.url}/rest/v1/${table}?select=*&order=${encodeURIComponent(orderCol)}.desc&limit=${limit}`
    const resp = await fetch(url, {
      headers: authHeaders(cfg.serviceKey),
    })
    if (!resp.ok) {
      const detail = await resp.text().catch(() => '')
      return {
        ok: false,
        status: resp.status,
        error: `Supabase select on ${table} failed (${resp.status}): ${detail.slice(0, 180)}`,
      }
    }
    const rows = (await resp.json()) as T[]
    return { ok: true, status: resp.status, data: Array.isArray(rows) ? rows : [] }
  } catch (err) {
    return { ok: false, error: `Supabase select error (${table}): ${String(err)}` }
  }
}

export async function sbPatchFeedback(
  id: string,
  patch: { status?: string; pmNote?: string },
): Promise<SupabaseResult<{ found: boolean }>> {
  const cfg = getSupabaseConfig()
  if (!cfg) return { ok: false, error: 'Supabase not configured' }
  try {
    const resp = await fetch(
      `${cfg.url}/rest/v1/filo_feedback_items?id=eq.${encodeURIComponent(id)}`,
      {
        method: 'PATCH',
        headers: authHeaders(cfg.serviceKey, { Prefer: 'return=representation' }),
        body: JSON.stringify(patch),
      },
    )
    if (!resp.ok) {
      const detail = await resp.text().catch(() => '')
      return {
        ok: false,
        status: resp.status,
        error: `Supabase update on filo_feedback_items failed (${resp.status}): ${detail.slice(0, 180)}`,
      }
    }
    const updated = (await resp.json()) as unknown[]
    return { ok: true, status: resp.status, data: { found: Array.isArray(updated) && updated.length > 0 } }
  } catch (err) {
    return { ok: false, error: `Supabase update error: ${String(err)}` }
  }
}

export async function sbDeleteAll(table: string): Promise<SupabaseResult> {
  const cfg = getSupabaseConfig()
  if (!cfg) return { ok: false, error: 'Supabase not configured' }
  try {
    const resp = await fetch(`${cfg.url}/rest/v1/${table}?id=not.is.null`, {
      method: 'DELETE',
      headers: authHeaders(cfg.serviceKey, { Prefer: 'return=minimal' }),
    })
    if (!resp.ok) {
      const detail = await resp.text().catch(() => '')
      return {
        ok: false,
        status: resp.status,
        error: `Supabase delete on ${table} failed (${resp.status}): ${detail.slice(0, 180)}`,
      }
    }
    return { ok: true, status: resp.status }
  } catch (err) {
    return { ok: false, error: `Supabase delete error (${table}): ${String(err)}` }
  }
}
