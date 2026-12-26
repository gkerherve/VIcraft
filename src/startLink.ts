// Getting Started and the start-up image are windows of their own. They hold no
// program: they ask the block diagram's window, which owns it.
import { inApp } from './link'
import { news } from './news'

const query = new URLSearchParams(location.search)
export const splash = query.has('splash')
export const starting = query.has('start')
const asks = splash || starting || query.has('project')

export type Wish =
  /** The start-up image has been seen. */
  | { do: 'begin' }
  | { do: 'example' | 'lesson'; name: string }
  | { do: 'file'; path: string }
  /** Anything of the menu bar. */
  | { do: 'act'; name: string }
/** `shown`: the window came up again; `error`: what was wished for did not work. */
export type Reply = { t: 'shown'; news?: boolean } | { t: 'error'; text: string }

const channel = inApp ? null : new BroadcastChannel('klab-start')
export async function wish(m: Wish) {
  if (channel) channel.postMessage(m)
  else await (await import('@tauri-apps/api/event')).emitTo('main', 'start', m)
}
export async function reply(m: Reply) {
  if (channel) channel.postMessage(m)
  else for (const to of ['start', 'project']) await (await import('@tauri-apps/api/event')).emitTo(to, 'start', m)
}
export async function hearStart<T extends Wish | Reply>(f: (m: T) => void) {
  if (channel) channel.onmessage = (e) => asks === 't' in e.data && f(e.data)
  else await (await import('@tauri-apps/api/webviewWindow')).getCurrentWebviewWindow().listen<T>('start', (e) => f(e.payload))
}
export async function startWindow(what: 'splash' | 'start') {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('windows', { what })
  else if (what === 'start') window.open(`${location.pathname}?start`, 'klab-start', 'width=860,height=600')
}

const wantKey = 'klab-start', seenKey = 'klab-news-seen', recentKey = 'klab-recent'
export const wanted = () => localStorage.getItem(wantKey) !== 'off'
export const want = (on: boolean) => localStorage.setItem(wantKey, on ? 'on' : 'off')
/** The newest version whose news were seen. */
export const seenNews = () => +(localStorage.getItem(seenKey) ?? 0)
export const seeNews = () => localStorage.setItem(seenKey, String(news[0].version))

/** An example among the recent programs, by its name. */
export const ofExample = 'example:'
export interface Recent { path: string; name: string }
export function recents(): Recent[] {
  try {
    const l = JSON.parse(localStorage.getItem(recentKey) ?? '[]')
    return Array.isArray(l) ? l.filter((r) => typeof r?.path === 'string' && typeof r.name === 'string') : []
  } catch { return [] }
}
const keep = (l: Recent[]) => localStorage.setItem(recentKey, JSON.stringify(l.slice(0, 20)))
export const remember = (path: string, name: string) => keep([{ path, name }, ...recents().filter((r) => r.path !== path)])
export const forget = (path: string) => keep(recents().filter((r) => r.path !== path))
