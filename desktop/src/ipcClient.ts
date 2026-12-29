import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event'
import {
  startDrag as tauriStartDrag,
  type CallbackPayload,
} from '@crabnebula/tauri-plugin-drag'

interface FiloTestBridge {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>
  listen: (event: string, cb: (ev: { payload: unknown }) => void) => () => void
  startDrag: (
    opts: { item: string[]; icon: string },
    onDone?: (payload?: CallbackPayload) => void,
  ) => Promise<void>
}

declare global {
  interface Window {
    __FILO_TEST_BRIDGE__?: FiloTestBridge
  }
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== 'undefined' &&
    Boolean(
      (window as unknown as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__
        ?.invoke,
    )
  )
}

export async function invokeIpc<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (typeof window !== 'undefined' && window.__FILO_TEST_BRIDGE__) {
    return (await window.__FILO_TEST_BRIDGE__.invoke(cmd, args)) as T
  }
  if (!isTauriRuntime()) {
    throw new Error(`Desktop IPC (${cmd}) requires the Fi/o desktop app window.`)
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
  onDone?: (payload?: CallbackPayload) => void,
): Promise<void> {
  if (typeof window !== 'undefined' && window.__FILO_TEST_BRIDGE__) {
    return await window.__FILO_TEST_BRIDGE__.startDrag(opts, onDone)
  }
  await tauriStartDrag(opts, onDone)
}
