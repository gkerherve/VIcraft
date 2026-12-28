// The two windows, Front Panel and Block Diagram, and how they talk. The
// diagram's window owns the program; the panel's shows it and sends changes.
import type { Doc } from './model'
import type { Problem } from './store'

export const role: 'panel' | 'diagram' = (new URLSearchParams(location.search).has('panel') || new URLSearchParams(location.search).get('palette') === 'panel') ? 'panel' : 'diagram'
export const inApp = '__TAURI_INTERNALS__' in window
/** On a Mac the app has Help in the title bar of each window. */
export const onMac = inApp && /Mac/.test(navigator.userAgent)
/** This window is for a sub-VI: its key (see subLink.ts). "" in the program's own windows. */
export const subKey = new URLSearchParams(location.search).get('sub') ?? ''
/** An application built from a program: only its front panel, to be used and not changed. */
export const playing = new URLSearchParams(location.search).has('player')
/** For the names of windows. */
export const safeKey = (key: string) => key.replace(/[^A-Za-z0-9-]/g, (c) => `_${c.charCodeAt(0).toString(16)}`)

export type Message =
  | { t: 'hello' }
  /** `ack`: the last change of the panel's that this state includes. */
  | { t: 'state'; ack: number; doc?: Doc; selected?: string[]; running?: boolean; paused?: boolean; problems?: Problem[]; types?: Record<string, string>; message?: string | null }
  | { t: 'doc'; n: number; doc: Doc; join: string }
  | { t: 'value'; n: number; id: string; value: any; prop?: 'region' }
  | { t: 'select'; ids: string[] }
  | { t: 'message'; text: string | null }
  | { t: 'do'; name: string }
  | { t: 'theme'; id: string }
  | { t: 'help'; on: boolean }
  /** For an AI, or a lesson: something done in the other window, and its answer. */
  | { t: 'ask'; n: number; what: 'point' | 'use' | 'look' | 'hide'; id?: string; value?: any; text?: string; speed?: number }
  | { t: 'told'; n: number; ok?: any; error?: string }
  /** Shows where this is in the other window. */
  | { t: 'find'; id: string }

const channel = inApp ? null : new BroadcastChannel(subKey ? `vicraft-${safeKey(subKey)}` : 'vicraft')
const other = subKey ? `${role === 'panel' ? 'sub' : 'subpanel'}-${safeKey(subKey)}` : role === 'panel' ? 'main' : 'panel'
/** What the app calls this window. */
export const label = subKey ? `${role === 'panel' ? 'subpanel' : 'sub'}-${safeKey(subKey)}` : role === 'panel' ? 'panel' : 'main'

export async function send(m: Message) {
  if (playing) return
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
/** "switch" to the other window, "tile" both side by side, as large as said, "close" both for Getting Started, or "quit". */
export async function windows(what: 'switch' | 'tile' | 'quit' | 'close', s?: { panel: { w: number; h: number }; diagram: { w: number; h: number } }) {
  if (inApp && subKey && what !== 'quit') {
    const size = (what === 'tile') === (role === 'panel') ? s?.panel : s?.diagram // of this window, or of the other
    return void (await (await import('@tauri-apps/api/core')).invoke('sub_window', { what: what === 'tile' ? 'size' : role === 'panel' ? 'diagram' : 'panel', key: subKey, w: size?.w ?? 0, h: size?.h ?? 0 }))
  }
  if (inApp) return void (await (await import('@tauri-apps/api/core')).invoke('windows', { what, panel: s && [s.panel.w, s.panel.h], diagram: s && [s.diagram.w, s.diagram.h] }))
  if (what === 'quit' || what === 'close') return
  if (role === 'panel') return void window.opener?.focus()
  if (!opened || opened.closed) opened = window.open(`${location.pathname}?panel${subKey && `&sub=${encodeURIComponent(subKey)}`}`, `klab-panel${subKey && `-${safeKey(subKey)}`}`, 'width=820,height=640')
  opened?.focus()
}
/** In a browser: the panel's window goes with the diagram's. */
export const closePanel = () => opened?.close()
/** Goes to the other window, to the same thing there. */
export async function findOther(id: string) {
  await windows('switch')
  await send({ t: 'find', id })
}
declare const __VERSION__: string
/** VIcraft and its version, for the titles. */
export const product = `VIcraft ${typeof __VERSION__ === 'string' ? __VERSION__ : ''}`

export async function title(text: string) {
  document.title = text
  if (inApp) await (await import('@tauri-apps/api/window')).getCurrentWindow().setTitle(text)
}
