import { handleAdminSessionGet, sendJson, type NodeReq, type NodeRes } from '../_lib/store.js'

export default function handler(req: NodeReq, res: NodeRes): void {
  if ((req.method ?? '').toUpperCase() !== 'GET') {
    sendJson(res, 405, { ok: false, error: 'Method not allowed' })
    return
  }
  handleAdminSessionGet(req, res)
}
