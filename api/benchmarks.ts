import {
  handleBenchmarksGet,
  handleBenchmarksPost,
  sendJson,
  type NodeReq,
  type NodeRes,
} from './_lib/store.js'

export default async function handler(req: NodeReq, res: NodeRes): Promise<void> {
  const m = (req.method ?? '').toUpperCase()
  if (m === 'GET') {
    await handleBenchmarksGet(req, res)
    return
  }
  if (m === 'POST') {
    await handleBenchmarksPost(req, res)
    return
  }
  sendJson(res, 405, { ok: false, error: 'Method not allowed' })
}
