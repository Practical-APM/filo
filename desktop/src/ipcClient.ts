import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event'
import { startDrag as tauriStartDrag } from '@crabnebula/tauri-plugin-drag'

interface FiloTestBridge {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
  listen: (event: string, cb: (ev: { payload: unknown }) => void) => () => void
  startDrag: (
    opts: { item: string[]; icon: string },
    onDone?: () => void,
  ) => Promise<void>
}

declare global {
  interface Window {
    __FILO_TEST_BRIDGE__?: FiloTestBridge
  }
}

export async function invokeIpc<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (typeof window !== 'undefined' && window.__FILO_TEST_BRIDGE__) {
    return (await window.__FILO_TEST_BRIDGE__.invoke(cmd, args)) as T
  }
  return await tauriInvoke<T>(cmd, args)
}

export async function listenIpc<T>(
  event: string,
  handler: (event: { payload: T }) => void,
): Promise<UnlistenFn> {
  if (typeof window !== 'undefined' && window.__FILO_TEST_BRIDGE__) {
    return window.__FILO_TEST_BRIDGE__.listen(
      event,
      handler as (ev: { payload: unknown }) => void,
    )
  }
  return await tauriListen<T>(event, handler)
}

export async function startNativeDrag(
  opts: { item: string[]; icon: string },
  onDone?: () => void,
): Promise<void> {
  if (typeof window !== 'undefined' && window.__FILO_TEST_BRIDGE__) {
    return await window.__FILO_TEST_BRIDGE__.startDrag(opts, onDone)
  }
  await tauriStartDrag(opts, onDone)
}
