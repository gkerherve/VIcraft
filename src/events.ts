// The events an event structure can wait for.
// engine/events.json is the one list, for the engine too.
import all from '../engine/events.json'
import type { Doc } from './model'

export interface EventKind { id: string; title: string; on: string[]; gives: string[] }
export const events = all.events as EventKind[]
export const eventKind = (id: string) => events.find((e) => e.id === id)
const data = all.data as unknown as Record<string, [string, string]>
export const split = (l = '') => l.split(',').map((w) => w.trim()).filter(Boolean)
export const cut = (word: string): [string, string] => { const k = word.indexOf(':'); return k < 0 ? [word, ''] : [word.slice(0, k), word.slice(k + 1)] }
/** What all the events of a frame tell: name, type, words. As `gives` in engine/src/model.rs. */
export function given(label: string): [string, string, string][] {
  const words = split(label).filter((w) => w !== 'timeout'), kinds = words.map((w) => eventKind(cut(w)[0]))
  if (!kinds.length || kinds.some((k) => !k)) return []
  return kinds[0]!.gives.filter((g) => kinds.every((k) => k!.gives.includes(g))).map((g) => [g, ...data[g]])
}
/** The names under which this program sends user events. */
export const userEvents = (d: Doc) => [...new Set(d.nodes.filter((n) => n.kind === 'event_send').map((n) => String(n.inputs.name ?? 'My event')))]
