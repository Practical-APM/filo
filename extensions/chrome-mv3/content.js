if (!globalThis.__filoContentLoaded) {
  globalThis.__filoContentLoaded = true
  let lastFileInput = null

  document.addEventListener(
    'click',
    (ev) => {
      const target = ev.target
      if (target instanceof HTMLInputElement && target.type === 'file') {
        lastFileInput = target
      }
    },
    true,
  )

  function decodeBase64ToFile(item) {
    const binary = atob(item.base64)
    const len = binary.length
    const bytes = new Uint8Array(len)
    for (let i = 0; i < len; i += 1) {
      bytes[i] = binary.charCodeAt(i)
    }
    return new File([bytes], item.filename, {
      type: item.mimeType || 'application/octet-stream',
      lastModified: Date.now(),
    })
  }

  function findVisibleFileInput() {
    if (lastFileInput && document.contains(lastFileInput) && !lastFileInput.disabled) {
      return lastFileInput
    }
    const active = document.activeElement
    if (active instanceof HTMLInputElement && active.type === 'file' && !active.disabled) {
      return active
    }
    const candidates = Array.from(document.querySelectorAll('input[type="file"]'))
    return (
      candidates.find((el) => !el.disabled && el.offsetParent !== null) ||
      candidates.find((el) => !el.disabled) ||
      null
    )
  }

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (msg?.type !== 'FILO_INJECT_FILES' || !Array.isArray(msg.files)) {
      return false
    }

    try {
      const dt = new DataTransfer()
      for (const item of msg.files) {
        if (typeof item?.base64 !== 'string' || !item.base64) continue
        dt.items.add(decodeBase64ToFile(item))
      }
      if (dt.files.length === 0) {
        sendResponse({ ok: false, error: 'Selected files exceeded 25 MB browser transfer limit or could not be read.' })
        return true
      }

      const input = findVisibleFileInput()
      if (input) {
        const targetFiles =
          !input.multiple && dt.files.length > 1
            ? (() => {
                const single = new DataTransfer()
                single.items.add(dt.files[0])
                return single.files
              })()
            : dt.files
        input.files = targetFiles
        input.dispatchEvent(new Event('input', { bubbles: true }))
        input.dispatchEvent(new Event('change', { bubbles: true }))
        sendResponse({
          ok: true,
          method: 'file_input',
          count: targetFiles.length,
        })
        return true
      }

      const dropTarget =
        document.querySelector('[data-testid*="dropzone" i], [role="textbox"], [contenteditable="true"]') ||
        document.activeElement ||
        document.body

      dropTarget.dispatchEvent(
        new DragEvent('drop', {
          bubbles: true,
          cancelable: true,
          dataTransfer: dt,
        }),
      )
      sendResponse({
        ok: true,
        method: 'drop_event',
        count: dt.files.length,
      })
    } catch (err) {
      sendResponse({ ok: false, error: String(err) })
    }
    return true
  })
}
