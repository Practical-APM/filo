import { handleTelemetryPost, sendJson, type NodeReq, type NodeRes } from './_lib/store.js'

export default async function handler(req: NodeReq, res: NodeRes): Promise<void> {
  if ((req.method ?? '').toUpperCase() !== 'POST') {
    sendJson(res, 405, { ok: false, error: 'Method not allowed' })
    return
  }
  await handleTelemetryPost(req, res)
}
