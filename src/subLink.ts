// Sub-VIs in windows of their own. The program's own diagram window (the root)
// owns the whole program; a sub-VI's window shows one part, and sends each
// change to the root, which puts it in and tells the others.
import { closePanel, inApp, playing, safeKey, subKey } from './link'
import type { Doc } from './model'

export type SubMessage =
  | { t: 'hello'; key: string }
  /** From a sub-VI's window; `n` counts them. `quiet`: undo leaves it alone. */
  | { t: 'changed'; key: string; n: number; doc: Doc; quiet: boolean }
  /** What the program's own window does for all, such as saving. */
  | { t: 'act'; name: string }
  /** From the root. `ack`: the last change it includes. No doc: the sub-VI is gone. */
  | { t: 'state'; key: string; ack: number; doc: Doc | null; within: string[]; of: string }
  /** Another program was opened. */
  | { t: 'close' }
  /** The same in all windows. */
  | { t: 'theme'; id: string } | { t: 'help'; on: boolean } | { t: 'palette'; of: string; on: boolean }

const channel = inApp ? null : new BroadcastChannel('vicraft-subs')
export async function tellSubs(m: SubMessage) {
  if (playing) return
  if (channel) return channel.postMessage(m)
  await (await import('@tauri-apps/api/event')).emit('subs', m)
}
export async function hearSubs(f: (m: SubMessage) => void) {
  if (channel) channel.onmessage = (e) => f(e.data)
  else await (await import('@tauri-apps/api/event')).listen<SubMessage>('subs', (e) => f(e.payload))
}
/** Opens a sub-VI's diagram, or brings it to the front. */
export async function openWindow(key: string, w: number, h: number) {
  if (inApp) return void (await (await import('@tauri-apps/api/core')).invoke('sub_window', { what: 'diagram', key, w, h }))
  if (!window.open(`${location.pathname}?sub=${encodeURIComponent(key)}`, `klab-sub-${safeKey(key)}`, `width=${Math.round(w)},height=${Math.round(h)}`)) throw new Error('The browser did not let the sub-VI’s window open: allow pop-ups for this page.')
}
export async function closeWindow() {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('sub_window', { what: 'close', key: subKey, w: 0, h: 0 })
  else { closePanel(); window.close() }
}
/** It is drawn: now it may be seen. */
export async function showWindow() {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('sub_window', { what: 'ready', key: subKey, w: 0, h: 0 })
}
