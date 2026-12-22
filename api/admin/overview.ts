import {
  handleAdminOverviewAction,
  handleAdminOverviewGet,
  sendJson,
  type NodeReq,
  type NodeRes,
} from '../_lib/store.js'

export default async function handler(req: NodeReq, res: NodeRes): Promise<void> {
  const m = (req.method ?? '').toUpperCase()
  if (m === 'GET') {
    await handleAdminOverviewGet(req, res)
    return
  }
  if (m === 'POST') {
    await handleAdminOverviewAction(req, res)
    return
  }
  sendJson(res, 405, { ok: false, error: 'Method not allowed' })
}
