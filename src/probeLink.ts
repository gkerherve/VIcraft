// The probes in a window of their own: which wires are watched, and their values.
import { inApp, label } from './link'

/** This page is only the probes. */
export const probing = new URLSearchParams(location.search).has('probes')
export interface ProbeRow { key: string; n: number; name: string; port: string; type: string; /** Undefined: it has not run yet. */ value?: any }
export type ProbeNews = { from: string; theme: string; running: boolean; /** A new run: old values go. */ run: number; rows: ProbeRow[] }
export type ProbeAsk = { do: 'hello' } | { do: 'remove'; key: string } | { do: 'clear' }

const event = () => import('@tauri-apps/api/event')
export const tellProbes = async (m: Omit<ProbeNews, 'from'>) => (await event()).emitTo('probes', 'probes', { ...m, from: label })
export const askProbes = async (to: string | null, m: ProbeAsk) => (to ? (await event()).emitTo(to, 'probe-ask', m) : (await event()).emit('probe-ask', m))
export async function hearProbeNews(f: (m: ProbeNews) => void) {
  await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<ProbeNews>('probes', (e) => f(e.payload))
}
export async function hearProbeAsks(f: (m: ProbeAsk) => void) {
  await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<ProbeAsk>('probe-ask', (e) => f(e.payload))
}
const placeKey = 'klab-probe-window'
export async function probeWindow(what: 'show' | 'hide') {
  if (!inApp) return
  let place = null
  try { place = JSON.parse(localStorage.getItem(placeKey)!) } catch { /* Not moved yet. */ }
  await (await import('@tauri-apps/api/core')).invoke('probe_window', { show: what === 'show', place })
}
/** The probes' own page keeps where it was put, and how large. */
export async function keepPlace() {
  const w = (await import('@tauri-apps/api/window')).getCurrentWindow()
  let late = 0
  const keep = () => {
    clearTimeout(late)
    late = window.setTimeout(async () => {
      const [p, s, f] = [await w.outerPosition(), await w.innerSize(), await w.scaleFactor()]
      localStorage.setItem(placeKey, JSON.stringify([p.x / f, p.y / f, s.width / f, s.height / f]))
    }, 300)
  }
  await w.onMoved(keep)
  await w.onResized(keep)
}
