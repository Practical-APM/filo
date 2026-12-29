import { sendJson, type NodeReq, type NodeRes } from './_lib/store.js'

export default function handler(_req: NodeReq, res: NodeRes): void {
  sendJson(res, 410, {
    ok: false,
    error: 'Fi/o v0.5 preview includes all local features unlocked — referral rewards are paused.',
  })
}
