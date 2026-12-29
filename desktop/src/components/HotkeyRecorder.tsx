import { useEffect, useRef, useState } from 'react'
import { invokeIpc } from '../ipcClient'
import { detectDesktopPlatform, formatShortcutDisplay } from '../types/ipc'

interface HotkeyRecorderProps {
  label: string
  hint?: string
  value: string
  onChange: (nextShortcut: string) => void
  testId?: string
}

const IGNORED_KEYS = new Set(['Meta', 'Alt', 'Control', 'Shift', 'CapsLock', 'Escape'])

function normalizeKeyToken(e: KeyboardEvent): string | null {
  if (IGNORED_KEYS.has(e.key)) return null
  if (e.code === 'Space' || e.key === ' ') return 'Space'
  if (e.code.startsWith('Key') && e.code.length === 4) return e.code.slice(3).toUpperCase()
  if (e.code.startsWith('Digit') && e.code.length === 6) return e.code.slice(5)
  if (/^F([1-9]|1[0-2])$/i.test(e.code)) return e.code.toUpperCase()
  if (/^F([1-9]|1[0-2])$/i.test(e.key)) return e.key.toUpperCase()
  if (e.code === 'Enter' || e.key === 'Enter' || e.key === 'Tab') return e.key
  if (e.key.length === 1 && /[a-z0-9]/i.test(e.key)) return e.key.toUpperCase()
  return null
}

export function HotkeyRecorder({ label, hint, value, onChange, testId }: HotkeyRecorderProps) {
  const [recording, setRecording] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const onChangeRef = useRef(onChange)
  const submittedRef = useRef(false)

  useEffect(() => {
    onChangeRef.current = onChange
  }, [onChange])

  // Listen at `window` capture phase & suspend global OS shortcuts so macOS WKWebView captures
  // any modifier + key combo cleanly (even when <button> does not hold focus in Safari).
  useEffect(() => {
    if (!recording) return

    submittedRef.current = false
    void invokeIpc('suspend_hotkeys').catch(() => {})

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault()
      e.stopPropagation()

      if (e.key === 'Escape') {
        setRecording(false)
        setError(null)
        return
      }

      const key = normalizeKeyToken(e)
      if (!key) return

      const isMac = detectDesktopPlatform() === 'macos'
      const mods: string[] = []
      if (e.ctrlKey) mods.push('Control')
      if (e.altKey) mods.push(isMac ? 'Option' : 'Alt')
      if (e.metaKey) mods.push(isMac ? 'Command' : 'Super')
      if (e.shiftKey) mods.push('Shift')

      if (mods.length === 0) {
        setError(
          isMac
            ? 'Include ⌘, ⌥, ⌃, or ⇧ modifier'
            : 'Include Ctrl, Alt, Win, or Shift modifier',
        )
        return
      }

      const candidate = [...mods, key].join('+')
      const normalizedCandidate = candidate.toLowerCase()
      const blockedCombos = new Set([
        'command+q',
        'command+w',
        'command+h',
        'command+m',
        'command+tab',
        'alt+f4',
        'control+alt+delete',
        'control+shift+escape',
      ])
      if (blockedCombos.has(normalizedCandidate)) {
        setError('That OS system shortcut is reserved — pick another combination')
        return
      }

      submittedRef.current = true
      setError(null)
      setRecording(false)
      onChangeRef.current(candidate)
    }

    window.addEventListener('keydown', onKeyDown, true)
    return () => {
      window.removeEventListener('keydown', onKeyDown, true)
      if (!submittedRef.current) {
        void invokeIpc('resume_hotkeys').catch(() => {})
      }
    }
  }, [recording])

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between gap-4">
        <div>
          <div className="text-[13.5px] font-medium text-[#141413]">{label}</div>
          {hint && <div className="text-[12px] text-[#8C877E]">{hint}</div>}
        </div>
        <button
          type="button"
          data-testid={testId}
          onClick={() => {
            setError(null)
            setRecording((prev) => !prev)
          }}
          className={`min-w-[168px] rounded-[10px] border px-3 py-1.5 text-center font-mono text-[12px] transition ${
            recording
              ? 'border-[#1D4ED8] bg-[#EFF6FF] text-[#1D4ED8]'
              : 'border-[rgba(20,20,19,0.14)] bg-[#FAF8F5] text-[#141413] hover:border-[rgba(20,20,19,0.3)]'
          }`}
        >
          {recording ? 'Press keys… (Esc cancel)' : formatShortcutDisplay(value)}
        </button>
      </div>
      {error && <div className="text-right text-[11.5px] text-[#1D4ED8]">{error}</div>}
    </div>
  )
}
