// The palette as a window of its own, one for each of the two windows:
// Functions for the block diagram, Controls for the front panel. It holds no
// program: it is told what it must show, and says what was picked.
import { inApp, label, role } from './link'

/** This page is only the help. */
export const helping = new URLSearchParams(location.search).has('help')
/** This page is only a palette, or the help. */
export const alone = helping || new URLSearchParams(location.search).has('palette')
/** The group this page is for; the palette itself is for all of them. */
export const only = new URLSearchParams(location.search).get('group')
/** From the palette to the window it belongs to. */
export type Ask =
  | { do: 'hello' } | { do: 'close' } | { do: 'close-help' } | { do: 'sub' } | { do: 'file' }
  /** A click on a tool. */
  | { do: 'pick'; tool: Tool }
  /** Dragged out: over the window at a point, or let go there. */
  | { do: 'drag' | 'drop'; tool: Tool; x: number; y: number; /** Of the whole window. */ h: number }
  /** Let go where there is nothing to put it on. */
  | { do: 'lost' }
  | { do: 'over'; kind: string; sub?: string }
/** A tool by its name; a sub-VI of one's own by its key. */
export interface Tool { title: string; sub?: string }
export interface Shown { theme: string; some: boolean; running: boolean; held: string; subs: [key: string, name: string, icon?: string][] }
/** From the window to its palette. */
export type Tell = { t: 'shown'; shown: Shown } | { t: 'find' } | { t: 'at'; x: number; y: number } | { t: 'moved'; x: number; y: number }

const kind = role === 'panel' ? 'panel' : 'main', all = `tools-${kind}`
/** A palette: the window it now works for, the last one in front. That may be a sub-VI's. */
let owner = new URLSearchParams(location.search).get('owner') ?? kind
const channel = inApp ? null : new BroadcastChannel(`klab-tools-${kind}`)
export async function tellTools(m: Ask | Tell) {
  if (channel) return channel.postMessage({ alone, m })
  const { emit, emitTo } = await import('@tauri-apps/api/event')
  // A window may have several palettes.
  await (alone ? emitTo(owner, 'tools', m) : emit(all, { ...m, from: label, front: document.hasFocus() }))
}
export async function hearTools<T extends Ask | Tell>(f: (m: T) => void) {
  if (channel) channel.onmessage = (e) => e.data.alone !== alone && f(e.data.m)
  else {
    if (alone) await (await import('@tauri-apps/api/event')).listen<T & { from: string; front: boolean }>(all, ({ payload: m }) => {
      if (m.front) owner = m.from
      if (m.from === owner) f(m)
    })
    await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<T>('tools', (e) => f(e.payload))
  }
}
/** What the help must show. `fresh`: something else was pointed at, not only a new value. */
export interface Told { from: string; fresh: boolean; title: string; html: string }
export const tellHelp = async (m: Told) => (await import('@tauri-apps/api/event')).emitTo('help', 'told', m)
export async function hearTold(f: (m: Told) => void) {
  if (inApp) await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<Told>('told', (e) => f(e.payload))
}
/** What only the app can do for the palette's window. */
export async function toolsWindow(what: 'show' | 'hide' | 'summon' | 'dismiss' | 'find' | 'front' | 'grab' | 'move' | 'size' | 'drag' | 'drop' | 'group' | 'pin' | 'shut' | 'help-show' | 'help-hide', x = 0, y = 0, tool?: Tool | { group: string; n: number }) {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('palette', { what, x, y, tool })
}

// A palette called to the pointer by a right click goes back when the click goes elsewhere, or with Escape.
if (inApp && !alone) {
  addEventListener('pointerdown', (e) => { if (e.button === 0) void toolsWindow('dismiss') }, true)
  addEventListener('keydown', (e) => { if (e.key === 'Escape') void toolsWindow('dismiss') }, true)
}
