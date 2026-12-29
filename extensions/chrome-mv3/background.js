const DEFAULT_PORT = 3791

async function getBridgeConfig() {
  const data = await chrome.storage.local.get(['filoPort', 'filoToken'])
  return {
    port: Number(data.filoPort) || DEFAULT_PORT,
    token: String(data.filoToken || ''),
  }
}

async function fetchLatestHandoff() {
  const { port, token } = await getBridgeConfig()
  if (!token) {
    throw new Error('Paste your local bridge token from Fi/o Settings → AI Tools (MCP) first.')
  }
  const res = await fetch(`http://127.0.0.1:${port}/v1/handoff/latest`, {
    headers: { 'X-Filo-Token': token },
  })
  if (res.status === 401) {
    throw new Error('Invalid bridge token. Copy the current token from Fi/o Settings → AI Tools (MCP).')
  }
  if (!res.ok) {
    throw new Error(`Fi/o bridge returned HTTP ${res.status}`)
  }
  return res.json()
}

async function consumeHandoff() {
  const { port, token } = await getBridgeConfig()
  await fetch(`http://127.0.0.1:${port}/v1/handoff/consume`, {
    method: 'POST',
    headers: token ? { 'X-Filo-Token': token } : {},
  }).catch(() => {})
}

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.type === 'FILO_HEALTH') {
    getBridgeConfig()
      .then(({ port }) => fetch(`http://127.0.0.1:${port}/health`))
      .then(async (r) => {
        if (!r.ok) {
          throw new Error(`HTTP ${r.status}`)
        }
        return r.json()
      })
      .then((body) => sendResponse({ ok: true, body }))
      .catch((err) => sendResponse({ ok: false, error: String(err) }))
    return true
  }

  if (msg?.type === 'FILO_ATTACH_TO_ACTIVE_TAB') {
    ;(async () => {
      try {
        const batch = await fetchLatestHandoff()
        if (!batch?.pending || !Array.isArray(batch.files) || batch.files.length === 0) {
          sendResponse({ ok: false, error: 'No staged files waiting in Fi/o right now.' })
          return
        }
        const [tab] = await chrome.tabs.query({ active: true, currentWindow: true })
        if (!tab?.id) {
          sendResponse({ ok: false, error: 'No active browser tab found.' })
          return
        }
        let injected
        try {
          injected = await chrome.tabs.sendMessage(tab.id, {
            type: 'FILO_INJECT_FILES',
            files: batch.files,
          })
        } catch {
          // If the tab was open before installing the extension, inject content.js on-demand.
          await chrome.scripting.executeScript({
            target: { tabId: tab.id },
            files: ['content.js'],
          })
          injected = await chrome.tabs.sendMessage(tab.id, {
            type: 'FILO_INJECT_FILES',
            files: batch.files,
          })
        }
        if (injected?.ok) {
          await consumeHandoff()
        }
        sendResponse(injected)
      } catch (err) {
        sendResponse({ ok: false, error: String(err) })
      }
    })()
    return true
  }

  return false
})
