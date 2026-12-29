const statusEl = document.getElementById('status')
const tokenInput = document.getElementById('token')

chrome.storage.local.get(['filoToken'], (data) => {
  if (data.filoToken) {
    tokenInput.value = data.filoToken
  }
})

function checkHealth() {
  chrome.runtime.sendMessage({ type: 'FILO_HEALTH' }, (res) => {
    if (res?.ok) {
      statusEl.textContent = `Connected to Fi/o MCP (${res.body?.toolsCount ?? 7} tools ready)`
      statusEl.style.color = '#15803D'
    } else {
      statusEl.textContent = 'Enable Localhost Bridge in Fi/o Settings → Advanced & Help → AI Tools (MCP).'
      statusEl.style.color = '#B45309'
    }
  })
}

document.getElementById('save').addEventListener('click', () => {
  const token = tokenInput.value.trim()
  chrome.storage.local.set({ filoToken: token }, () => {
    checkHealth()
  })
})

document.getElementById('attach').addEventListener('click', () => {
  statusEl.textContent = 'Injecting staged files…'
  chrome.runtime.sendMessage({ type: 'FILO_ATTACH_TO_ACTIVE_TAB' }, (res) => {
    if (res?.ok) {
      statusEl.textContent = `Attached ${res.count} file(s) via ${res.method}!`
      statusEl.style.color = '#15803D'
    } else {
      statusEl.textContent = res?.error || 'Could not inject files into this tab.'
      statusEl.style.color = '#B45309'
    }
  })
})

checkHealth()
