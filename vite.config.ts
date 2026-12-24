import type { Plugin } from 'vite'
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import {
  handleAdminFeedbackPatch,
  handleAdminLogin,
  handleAdminLogout,
  handleAdminOverviewAction,
  handleAdminOverviewGet,
  handleAdminSessionGet,
  handleBenchmarksGet,
  handleBenchmarksPost,
  handleFeedbackPost,
  handleLicensesPost,
  handleReferralsGet,
  handleReferralsPost,
  handleTelemetryPost,
  type NodeReq,
  type NodeRes,
} from './api/_lib/store'

function filoLocalApiPlugin(): Plugin {
  return {
    name: 'filo-local-api',
    configureServer(server) {
      server.middlewares.use(async (req, res, next) => {
        const rawUrl = req.url ?? ''
        const pathname = rawUrl.split('?')[0]
        if (!pathname.startsWith('/api/')) {
          next()
          return
        }

        const nReq = req as unknown as NodeReq
        const nRes = res as unknown as NodeRes
        const method = (req.method ?? 'GET').toUpperCase()

        if (pathname === '/api/telemetry' && method === 'POST') {
          await handleTelemetryPost(nReq, nRes)
          return
        }
        if (pathname === '/api/feedback' && method === 'POST') {
          await handleFeedbackPost(nReq, nRes)
          return
        }
        if (pathname === '/api/benchmarks' && method === 'GET') {
          handleBenchmarksGet(nReq, nRes)
          return
        }
        if (pathname === '/api/benchmarks' && method === 'POST') {
          await handleBenchmarksPost(nReq, nRes)
          return
        }
        if (pathname === '/api/admin/login' && method === 'POST') {
          await handleAdminLogin(nReq, nRes)
          return
        }
        if (pathname === '/api/admin/logout' && method === 'POST') {
          handleAdminLogout(nReq, nRes)
          return
        }
        if (pathname === '/api/admin/session' && method === 'GET') {
          handleAdminSessionGet(nReq, nRes)
          return
        }
        if (pathname === '/api/admin/overview' && method === 'GET') {
          await handleAdminOverviewGet(nReq, nRes)
          return
        }
        if (pathname === '/api/admin/overview' && method === 'POST') {
          await handleAdminOverviewAction(nReq, nRes)
          return
        }
        if (pathname === '/api/admin/feedback' && method === 'PATCH') {
          await handleAdminFeedbackPatch(nReq, nRes)
          return
        }
        if (pathname === '/api/referrals' && method === 'GET') {
          await handleReferralsGet(nReq, nRes)
          return
        }
        if (pathname === '/api/referrals' && method === 'POST') {
          await handleReferralsPost(nReq, nRes)
          return
        }
        if (pathname === '/api/licenses' && method === 'POST') {
          await handleLicensesPost(nReq, nRes)
          return
        }

        nRes.statusCode = 404
        nRes.setHeader('Content-Type', 'application/json')
        nRes.end(JSON.stringify({ ok: false, error: 'Not found' }))
      })
    },
  }
}

export default defineConfig({
  plugins: [react(), tailwindcss(), filoLocalApiPlugin()],
})
