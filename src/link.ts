// The two windows, Front Panel and Block Diagram, and how they talk. The
// diagram's window owns the program; the panel's shows it and sends changes.
import type { Doc } from './model'
import type { Problem } from './store'

export const role: 'panel' | 'diagram' = (new URLSearchParams(location.search).has('panel') || new URLSearchParams(location.search).get('palette') === 'panel') ? 'panel' : 'diagram'
export const inApp = '__TAURI_INTERNALS__' in window

export type Message =
  | { t: 'hello' }
  /** `ack`: the last change of the panel's that this state includes. */
  | { t: 'state'; ack: number; doc?: Doc; selected?: string[]; running?: boolean; paused?: boolean; problems?: Problem[]; message?: string | null }
  | { t: 'doc'; n: number; doc: Doc; join: string }
  | { t: 'value'; n: number; id: string; value: any }
  | { t: 'select'; ids: string[] }
  | { t: 'message'; text: string | null }
  | { t: 'do'; name: string }
  | { t: 'theme'; dark: boolean; deep: boolean }
  | { t: 'help'; on: boolean }
  /** For an AI, or a lesson: something done in the other window, and its answer. */
  | { t: 'ask'; n: number; what: 'point' | 'use' | 'look' | 'hide'; id?: string; value?: any; text?: string; speed?: number }
  | { t: 'told'; n: number; ok?: any; error?: string }
  /** Shows where this is in the other window. */
  | { t: 'find'; id: string }

const channel = inApp ? null : new BroadcastChannel('klab')
const other = role === 'panel' ? 'main' : 'panel'

export async function send(m: Message) {
  if (channel) return channel.postMessage({ from: role, m })
  await (await import('@tauri-apps/api/event')).emitTo(other, 'link', m)
}
export async function listen(f: (m: Message) => void) {
  if (channel) channel.onmessage = (e) => e.data.from !== role && f(e.data.m)
  else await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<Message>('link', (e) => f(e.payload))
}
/** What the menu bar was asked to do; only the window in front hears it. */
export async function onMenu(f: (name: string) => void) {
  if (inApp) await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<string>('menu', (e) => f(e.payload))
}

let opened: Window | null = null
/** "switch" to the other window, "tile" both side by side, as large as said, or "quit". */
export async function windows(what: 'switch' | 'tile' | 'quit', s?: { panel: { w: number; h: number }; diagram: { w: number; h: number } }) {
  if (inApp) return void (await (await import('@tauri-apps/api/core')).invoke('windows', { what, panel: s && [s.panel.w, s.panel.h], diagram: s && [s.diagram.w, s.diagram.h] }))
  if (what === 'quit') return
  if (role === 'panel') return void window.opener?.focus()
  if (!opened || opened.closed) opened = window.open(`${location.pathname}?panel`, 'klab-panel', 'width=820,height=640')
  opened?.focus()
}
/** Goes to the other window, to the same thing there. */
export async function findOther(id: string) {
  await windows('switch')
  await send({ t: 'find', id })
}
declare const __VERSION__: string
/** kLab and its version, for the titles. */
export const product = `kLab ${typeof __VERSION__ === 'string' ? __VERSION__ : ''}`

export async function title(text: string) {
  document.title = text
  if (inApp) await (await import('@tauri-apps/api/window')).getCurrentWindow().setTitle(text)
}
