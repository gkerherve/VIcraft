// The palette as a window of its own, one for each of the two windows:
// Functions for the block diagram, Controls for the front panel. It holds no
// program: it is told what it must show, and says what was picked.
import { inApp, role } from './link'

/** This page is only a palette. */
export const alone = new URLSearchParams(location.search).has('palette')
/** From the palette to the window it belongs to. */
export type Ask =
  | { do: 'hello' } | { do: 'close' } | { do: 'sub' } | { do: 'file' }
  /** A click on a tool. */
  | { do: 'pick'; tool: Tool }
  /** Dragged out: over the window at a point, or let go there. */
  | { do: 'drag' | 'drop'; tool: Tool; x: number; y: number; /** Of the whole window. */ h: number }
  /** Let go where there is nothing to put it on. */
  | { do: 'lost' }
  | { do: 'over'; kind: string; sub?: string }
/** A tool by its name; a sub-VI of one's own by its key. */
export interface Tool { title: string; sub?: string }
export interface Shown { dark: boolean; some: boolean; running: boolean; held: string; subs: [key: string, name: string][] }
/** From the window to its palette. */
export type Tell = { t: 'shown'; shown: Shown } | { t: 'find' } | { t: 'at'; x: number; y: number } | { t: 'moved'; x: number; y: number }

const mine = role === 'panel' ? 'panel' : 'main', other = alone ? mine : `tools-${mine}`
const channel = inApp ? null : new BroadcastChannel(`klab-tools-${mine}`)
export async function tellTools(m: Ask | Tell) {
  if (channel) return channel.postMessage({ alone, m })
  await (await import('@tauri-apps/api/event')).emitTo(other, 'tools', m)
}
export async function hearTools<T extends Ask | Tell>(f: (m: T) => void) {
  if (channel) channel.onmessage = (e) => e.data.alone !== alone && f(e.data.m)
  else await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<T>('tools', (e) => f(e.payload))
}
/** What only the app can do for the palette's window. */
export async function toolsWindow(what: 'show' | 'hide' | 'find' | 'front' | 'grab' | 'move' | 'size' | 'drag' | 'drop', x = 0, y = 0, tool?: Tool) {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('palette', { what, x, y, tool })
}
