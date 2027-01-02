// What the window shows: the program with its undo steps, the selection, and
// the running program's values.
import { look, type Wanted } from './camera'
import { useSyncExternalStore } from 'react'
import { type Opened, choose, pickProgram, readFile, call, openFile, saveFile, saveVI } from './api'
import { ofExample, remember } from './startLink'
import { named, read, tidy, write } from './edit'
import { layWires } from './tidy'
import { have, kept as keptPictures } from './images'
import { findOther, inApp, listen, playing, role, send, subKey, windows } from './link'
import { closeWindow, hearSubs, openWindow, showWindow, tellSubs } from './subLink'
import { chain, insideKey, keyNow, partAt, putAt } from './subPlace'
import type { Doc, Part, Term } from './model'
import * as S from './subvi'
import { bars, keepTheme, keptTheme, wear } from './theme'
import { sizes } from './windowSize'
import type { Entry } from './entries'
import { isProject, openProject } from './projects'

export interface Problem { node: string | null; wire: string | null; message: string }
export interface Trace { first: number; count: number; step: number; lo: (number | null)[]; hi: (number | null)[] }
/** A question of the running program: see Ask.tsx. */
export interface Asked { id: number; kind: string; message: string; q: { buttons?: string[]; value?: any; type?: string; what?: 'open' | 'save' | 'folder'; kinds?: string } }
export interface Live {
  ask?: Asked
  running: boolean
  paused?: boolean
  /** The node it is paused before. */
  at?: string | null
  /** The same with the sub-VIs it is in ("a/b"), and the wire whose value paused it. */
  deep?: string | null
  because?: string | null
  /** Seconds it has run, and of processor time used. */
  time?: number
  cpu?: number | null
  failure: { node: string | null; message: string } | null
  values: Record<string, any>
  charts: Record<string, Trace[]>
  loops: Record<string, number>
  /** Loops at work now. */
  going?: string[]
  wires?: Record<string, any>
  lit?: string[]
  /** What Property Nodes have changed: control, property. */
  looks?: Record<string, Record<string, any>>
  /** The camera that the program wants. */
  camera?: Wanted
  /** Values that have just set out along their wires ("node:port"). */
  flow?: [string, any][]
}
export interface Menu { x: number; y: number; items: (MenuItem | null)[]; /** Drawn in the window even without room: the system's menu could not be shown. */ inside?: boolean }
export interface MenuItem {
  text: string
  do?: () => void
  ticked?: boolean
  off?: boolean
  /** A drawing of its own, and its colour; else `signs.tsx` has one by the name. */
  sign?: string
  tint?: string
  /** What is chosen now, in grey. */
  note?: string
  sub?: () => (MenuItem | null)[]
  /** To be typed in, in the menu. */
  field?: { value: any; number?: boolean; whole?: boolean; give: (v: any) => void }
  /** Things to put down, as a bar of icons. */
  icons?: Entry[]
  /** The menu stays open after it. */
  stay?: boolean
  /** A colour to choose, and one shown. */
  colours?: { list: string[]; value?: string; give: (v: string) => void }
  dot?: string
  pick?: (e: Entry) => void
  /** A field to find one of these by name; what is found stands in place of the menu. */
  find?: Entry[]
}

export interface Pause { op: 'gt' | 'lt' | 'eq' | 'nan' | 'true' | 'false' | 'has' | 'error'; value?: number | string }
const retainKey = 'vicraft-retain'
export type Tool = 'auto' | 'select' | 'wire' | 'hand' | 'ask' | 'probe' | 'break'

interface State {
  /** The floating palette is open. */
  palette: boolean
  /** The help window: what the thing under the pointer is. */
  help: boolean
  /** An application is being built from this program. */
  building: boolean
  /** The window Connect an AI is open. */
  connecting: boolean
  /** The block whose formula is in the equation builder. */
  equation: string | null
  /** Its id. */
  theme: string
  /** What the mouse does on the diagram. */
  tool: Tool
  /** A sub-VI's window: the sub-VIs that cannot be put into it, and the program's name. */
  within: string[]
  of: string
  /** The icon editor is open, for this sub-VI; "" for what this window shows. */
  iconOf: string | null
  doc: Doc
  past: Doc[]
  future: Doc[]
  saved: Doc
  path: string | null
  selected: Set<string>
  problems: Problem[]
  types: Record<string, string>
  coerced: Set<string>
  highlight: boolean
  /** This window has a grid that things snap to. */
  grid: boolean
  /** Outputs ("node:port") whose values are shown. */
  probes: string[]
  /** Wires ("node:port") whose value pauses the program. */
  pauses: Record<string, Pause>
  /** The values on wires are kept, also after the run. */
  retain: boolean
  running: boolean
  paused: boolean
  showProblems: boolean
  message: string | null
  menu: Menu | null
  /** Picked from a toolbar, to be put down on the diagram. */
  placing: Entry | null
  /** A structure to be drawn. */
  drawing: string | null
  wiring: Term | null
  /** The terminal the pointer is at. */
  aim: Term | null
  ports: { serial: string[]; board: string[]; pi: string[]; /** The Pythons on this computer. */ python?: string[] }
}

const gridKey = `klab-grid-${role}`
// In the app both windows have one help window between them.
const helpKey = inApp ? 'klab-help' : `klab-help-${role}`
const paletteKey = `klab-palette-${inApp ? 'window-open' : 'open'}-${role}`
const kept = localStorage.getItem(gridKey)
export const empty: Doc = { name: 'Untitled', nodes: [], wires: [] }
let state: State = {
  equation: null, theme: keptTheme(), tool: 'auto', palette: (localStorage.getItem(paletteKey) ?? (role === 'diagram' || inApp ? 'on' : 'off')) === 'on', help: localStorage.getItem(helpKey) === 'on', building: false, within: [], of: '', iconOf: null, doc: empty, past: [], future: [], saved: empty, path: null, selected: new Set(), problems: [], types: {}, coerced: new Set(), highlight: false, grid: kept ? kept === 'on' : role === 'panel',
  probes: [], pauses: {}, retain: localStorage.getItem(retainKey) === 'on', connecting: false, running: false, paused: false, showProblems: false, message: null, menu: null, placing: null, drawing: null, wiring: null, aim: null, ports: { serial: ['Loopback'], board: ['Simulated'], pi: ['Simulated Pi', 'Raspberry Pi'] },
}
const listeners = new Set<() => void>()
export const get = () => state
export function set(p: Partial<State>) {
  const was = state
  take(p)
  if (role === 'diagram') {
    tell(p)
    if (state.doc !== was.doc) subKey ? report(was) : spread()
  }
  else {
    if (p.selected) send({ t: 'select', ids: [...p.selected] })
    if (p.message !== undefined) send({ t: 'message', text: p.message })
  }
}
function take(p: Partial<State>) {
  state = { ...state, ...p }
  listeners.forEach((f) => f())
}

/** Changes the panel's window has sent, and those this one has taken in. */
let sent = 0, taken = 0
const shared = ['doc', 'selected', 'running', 'paused', 'problems', 'types', 'message'] as const
let news = new Set<(typeof shared)[number]>()
/** Diagram: tells the panel's window, once for all that changes together. */
function tell(p: Partial<State>) {
  const first = !news.size
  for (const k of shared) if (k in p) news.add(k)
  if (first && news.size) queueMicrotask(() => {
    const m: Record<string, unknown> = {}
    for (const k of news) m[k] = k === 'selected' ? [...state.selected] : state[k]
    news = new Set()
    send({ t: 'state', ack: taken, ...m })
  })
}
export async function connectWindows(act: (name: string) => void) {
  await listen((m) => {
    switch (m.t) {
      case 'hello': return tell(state)
      case 'state': {
        const { t: _, ack, doc, selected, ...rest } = m
        const was = state.running, old = state.doc
        // Older than what has been done here since: wait for the next.
        take({ ...rest, ...(doc && ack >= sent ? { doc } : {}), ...(selected ? { selected: new Set(selected) } : {}) })
        if (doc && ack >= sent && !doc.nodes.some((n) => n.id in live.values || n.id in live.charts)) setLive(nothing)
        if (live.looks && !state.running && drawnAs(state.doc) !== drawnAs(old)) asDrawn()
        if (state.running && !was) poll()
        return
      }
      case 'doc': taken = m.n; return m.join === 'quiet' ? quietly(() => m.doc) : edit(() => m.doc, m.join)
      case 'value': taken = m.n; return keep(m.id, m.value, m.prop)
      case 'select': return set({ selected: new Set(m.ids) })
      case 'message': return set({ message: m.text })
      case 'ask': case 'told': return void dispatchEvent(new CustomEvent(`klab-${m.t}`, { detail: m }))
      case 'help': if (role === 'diagram') tellSubs({ t: 'help', on: m.on }); return set({ help: m.on })
      case 'theme': if (role === 'diagram') tellSubs({ t: 'theme', id: m.id }); wear(m.id); return set({ theme: m.id })
      case 'do': return act(m.name)
      case 'find': set({ selected: new Set([m.id]) }); return void dispatchEvent(new CustomEvent('klab-found', { detail: m.id }))
    }
  })
  await connectSubs(act)
  if (role === 'panel') send({ t: 'hello' })
  else {
    tell(state)
    bars(state.theme)
  }
}

// Sub-VIs in windows of their own. The program's window (the root) has the whole
// program; the others report each change to it, and hear what became of theirs.
/** Root: what each of them was last told, and its last change taken in. */
const known = new Map<string, { ack: number; told: string }>()
let spreading = false
function spread() {
  if (!known.size || spreading) return
  spreading = true
  queueMicrotask(() => { spreading = false; known.forEach((_, key) => tellSub(key)) })
}
function tellSub(key: string, always = false) {
  const k = known.get(key)
  if (!k) return
  const doc = partAt(state.doc, key), of = state.doc.name, told = JSON.stringify([doc, of])
  if (!always && told === k.told) return
  k.told = told
  tellSubs({ t: 'state', key, ack: k.ack, doc, within: doc ? chain(state.doc, key) : [], of })
}
/** Sub-VI: how many changes were sent; nothing before the first answer. */
let reported = 0, begunSub = false
function report(was: State) {
  if (!begunSub) return
  // Only the sub-VIs that this changed: the others may be changed elsewhere.
  const subs = Object.fromEntries(Object.entries(state.doc.subs ?? {}).filter(([k, p]) => was.doc.subs?.[k] !== p))
  tellSubs({ t: 'changed', key: subKey, n: ++reported, doc: { ...S.partOf(state.doc), subs }, quiet: state.past === was.past })
}
/** Undo in a sub-VI's window takes back only what was done there: its old
 *  programs get the other sub-VIs as they are now. */
function rebased(d: Doc, was: Doc, doc: Doc): Doc {
  const changed = Object.entries(doc.subs ?? {}).filter(([k, p]) => JSON.stringify(was.subs?.[k]) !== JSON.stringify(p))
  return changed.length ? { ...d, subs: { ...d.subs, ...Object.fromEntries(changed) } } : d
}
const whole = (d: Doc | undefined) => d && (subKey ? S.refresh(d) : d)
async function connectSubs(act: (name: string) => void) {
  await hearSubs((m) => {
    if (m.t === 'theme') {
      if (m.id === state.theme) return
      wear(m.id)
      set({ theme: m.id })
      if (role === 'diagram') send(m)
    } else if (m.t === 'help') {
      if (m.on === state.help) return
      set({ help: m.on })
      if (role === 'diagram') send(m)
    } else if (m.t === 'palette') { if (m.of === role && m.on !== state.palette) set({ palette: m.on }) }
    else if (role === 'panel') return
    else if (!subKey) {
      if (m.t === 'act') return act(m.name)
      if (m.t === 'hello') {
        known.set(m.key, { ack: 0, told: '' })
        return tellSub(m.key, true)
      }
      if (m.t !== 'changed') return
      known.set(m.key, { told: '', ...known.get(m.key), ack: m.n })
      const { doc } = state, next = putAt(doc, m.key, m.doc)
      if (next !== doc) {
        const put = () => (keyNow(doc, m.key) === keyNow(next, m.key) ? next : layWires(next))
        m.quiet ? (quietly(put), check()) : edit(put)
      }
      tellSub(m.key, true)
    } else if (m.t === 'close') void closeSub()
    else if (m.t === 'state' && m.key === subKey) {
      if (!m.doc) return void closeSub()
      if (!begunSub) {
        const doc = layWires(m.doc)
        set({ doc, saved: doc, within: m.within, of: m.of })
        begunSub = true
        void checkNow().then(showWindow)
      } else if (m.ack < reported) take({ within: m.within, of: m.of })
      else {
        const { doc: was } = state, doc = m.doc, again = (d: Doc) => rebased(d, was, doc)
        take({ doc, within: m.within, of: m.of, past: state.past.map(again), future: state.future.map(again) })
        tell({ doc })
        check()
      }
    }
  })
  if (role === 'panel') return
  if (subKey) {
    tellSubs({ t: 'hello', key: subKey })
    setTimeout(() => { if (!begunSub) { say('The program this sub-VI belongs to is not open.'); void showWindow() } }, 4000)
  } else if (!inApp) addEventListener('pagehide', () => tellSubs({ t: 'close' }))
}
const subscribe = (f: () => void) => (listeners.add(f), () => void listeners.delete(f))
export const use = <T>(f: (s: State) => T): T => useSyncExternalStore(subscribe, () => f(state))

const nothing: Live = { running: false, failure: null, values: {}, charts: {}, loops: {} }
let live = nothing
const liveListeners = new Set<() => void>()
const subscribeLive = (f: () => void) => (liveListeners.add(f), () => void liveListeners.delete(f))
export const useLive = <T>(f: (s: Live) => T): T => useSyncExternalStore(subscribeLive, () => f(live))
function setLive(l: Live) {
  live = l
  liveListeners.forEach((f) => f())
}
/** After a change by hand, the panel is as it was drawn again. */
function asDrawn() { if (live.looks && !state.running) setLive({ ...live, looks: undefined }) }
const drawnAs = (d: Doc) => JSON.stringify(d.nodes.map((n) => [n.id, n.label, n.panel, { ...n.props, value: 0 }]))
/** How many points across each chart has room for. */
export const widths: Record<string, number> = {}

/** Changes the program. Steps with the same `join` undo as one. */
let joined = ''
export function edit(f: (d: Doc) => Doc, join = '') {
  let doc = named(f(state.doc))
  if (doc === state.doc) return
  // New nodes and wires: the other wires make way.
  if (doc.wires.length !== state.doc.wires.length || doc.nodes.length !== state.doc.nodes.length || doc.wires.some((w, k) => w.id !== state.doc.wires[k].id)) doc = layWires(doc)
  asDrawn()
  if (role === 'panel') {
    take({ doc })
    return void send({ t: 'doc', n: ++sent, doc, join })
  }
  const go = join && join === joined
  joined = join
  set({ doc, past: go ? state.past : [...state.past.slice(-199), state.doc], future: [] })
  check()
}
/** A change that undo leaves alone: a control's value, the frame shown. */
export function quietly(f: (d: Doc) => Doc) {
  const doc = f(state.doc)
  if (role === 'panel') {
    take({ doc })
    return void send({ t: 'doc', n: ++sent, doc, join: 'quiet' })
  }
  set({ doc })
}
const keep = (id: string, value: any, prop = 'value') =>
  quietly((d) => ({ ...d, nodes: d.nodes.map((n) => (n.id === id ? { ...n, props: { ...n.props, [prop]: value } } : n)) }))
export function undo() {
  const doc = whole(state.past.at(-1))
  if (!doc) return
  joined = ''
  set({ doc, past: state.past.slice(0, -1), future: [state.doc, ...state.future], selected: new Set(), wiring: null })
  check()
}
export function redo() {
  const [then, ...future] = state.future, doc = whole(then)
  if (!doc) return
  joined = ''
  set({ doc, past: [...state.past, state.doc], future, selected: new Set(), wiring: null })
  check()
}
export const say = (e: unknown) => set({ message: String(e instanceof Error ? e.message : e) })

export function toggleGrid() {
  set({ grid: !state.grid })
  localStorage.setItem(gridKey, state.grid ? 'on' : 'off')
}

/** The type of what is wired to an input of a node, its only one or the one named. */
export function clusterAt(s: Pick<State, 'doc' | 'types'>, id: string, port = 'cluster'): string | undefined {
  const w = s.doc.wires.find((q) => q.to.node === id && q.to.port === port)
  return w && s.types[`${w.from.node}:${w.from.port}`]
}

let timer = 0
export function check() {
  clearTimeout(timer)
  timer = window.setTimeout(checkNow, 60)
}
export async function checkNow() {
  const doc = state.doc
  try {
    const r = await call<{ problems: Problem[]; types: Record<string, string>; coerced: string[] }>('check', { program: doc })
    if (doc === state.doc) set({ problems: r.problems, types: r.types, coerced: new Set(r.coerced) })
  } catch (e) {
    say(e)
  }
}

const level = () => (state.highlight ? 2 : state.probes.length || state.retain || Object.keys(state.pauses).length || state.tool === 'ask' || state.paused || state.doc.nodes.some((n) => n.stop) || Object.values(state.doc.subs ?? {}).some((p) => p.nodes.some((n) => n.stop)) ? 1 : 0)
/** To the block or the wire that is wrong: into view, selected and flashing. */
export function goToProblem(p: Problem) {
  const id = p.node ?? p.wire
  if (!id) return
  if (role === 'panel') return void findOther(id)
  set({ selected: new Set([id]) })
  // The list of problems is on screen by then, so that the place is not put under it.
  setTimeout(() => dispatchEvent(new CustomEvent('klab-found', { detail: id })), 40)
}
export async function run() {
  if (state.running) return
  await checkNow()
  if (state.problems.length) {
    set({ showProblems: true })
    return goToProblem(state.problems[0])
  }
  try {
    shots.clear()
    shining = []
    await call('run', { program: state.doc, watch: level(), conditions: state.pauses, window: subKey })
    set({ running: true, paused: false, showProblems: false, message: null })
    poll()
  } catch (e) {
    say(e)
  }
}
export async function pause() {
  if (!state.running) return
  const on = !state.paused
  try {
    await call('pause', { on })
    if (state.running) set({ paused: on })
  } catch (e) {
    say(e)
  }
}
export async function step(how: 'into' | 'over' | 'out' = 'into') {
  if (state.running && state.paused) await call('step', { how }).catch(say)
}
/** The program pauses when this wire carries such a value; null: no more. */
export function pauseWhen(wire: string, when: Pause | null) {
  const { [wire]: _, ...rest } = state.pauses
  set({ pauses: when ? { ...rest, [wire]: when } : rest })
  call('conditions', { all: state.pauses, window: subKey }).catch(say)
  call('watch', { level: level() }).catch(say)
}
export function toggleRetain() {
  set({ retain: !state.retain })
  localStorage.setItem(retainKey, state.retain ? 'on' : 'off')
  call('watch', { level: level() }).catch(say)
}
export function setTool(tool: Tool) {
  set({ tool, wiring: null, placing: null, drawing: null })
  if (state.running) call('watch', { level: level() }).catch(say)
}
/** A breakpoint on a node, or none. Kept with the program. */
export function toggleBreak(id: string) {
  const on = !state.doc.nodes.find((n) => n.id === id)?.stop
  quietly((d) => ({ ...d, nodes: d.nodes.map((n) => (n.id === id ? { ...n, stop: on || undefined } : n)) }))
  if (state.running) {
    call('break', { id, on }).catch(say)
    call('watch', { level: level() }).catch(say)
  }
}
export function togglePalette() {
  set({ palette: !state.palette })
  localStorage.setItem(paletteKey, state.palette ? 'on' : 'off')
  if (inApp) tellSubs({ t: 'palette', of: role, on: state.palette })
}
export function chooseTheme(id: string) {
  wear(id)
  set({ theme: id })
  keepTheme(id)
  bars(id)
  send({ t: 'theme', id })
  if (role === 'diagram') tellSubs({ t: 'theme', id })
}
export function toggleHelp(on = !state.help) {
  set({ help: on })
  localStorage.setItem(helpKey, on ? 'on' : 'off')
  if (inApp) { send({ t: 'help', on }); if (role === 'diagram') tellSubs({ t: 'help', on }) }
}
export const getLive = () => live
export async function abort() {
  await call('abort', { window: subKey }).catch(say)
}
export function setHighlight(highlight: boolean) {
  set({ highlight })
  call('watch', { level: level() }).catch(say)
}
export function setProbes(probes: string[]) {
  set({ probes })
  call('watch', { level: level() }).catch(say)
}
/** The region drawn on a picture while the program runs. */
export function setRegion(id: string, region: number[]) {
  if (live.looks?.[id]?.region) setLive({ ...live, looks: { ...live.looks, [id]: { ...live.looks[id], region } } })
  call('set', { id: `${id}\u001fregion`, value: region }).catch(say)
  used(id, region, 'region')
}
/** A cursor of a graph is dragged to another x while the program runs. */
export function setCursor(id: string, k: number, x: number) {
  call('set', { id: `${id}\u001fcursors`, value: [k, x] }).then(() => refresh()).catch(say)
}
/** A control was used. */
export function setValue(id: string, value: any, latch = false) {
  if (state.running) {
    setLive({ ...live, values: { ...live.values, [id]: value } })
    call('set', { id, value }).catch(say)
  }
  if (latch) return
  used(id, value)
}
function used(id: string, value: any, prop?: 'region') {
  if (role === 'panel') {
    take({ doc: { ...state.doc, nodes: state.doc.nodes.map((n) => (n.id === id ? { ...n, props: { ...n.props, [prop ?? 'value']: value } } : n)) } })
    send({ t: 'value', n: ++sent, id, value, prop })
  } else keep(id, value, prop)
}

/** At the next picture; a covered window gets none, so then a little later. */
function next(f: () => void) {
  let done = false
  const go = () => { if (!done) { done = true; clearTimeout(late); f() } }
  const late = setTimeout(go, 200)
  requestAnimationFrame(go)
}
// Highlighting. The engine says once that a block works, or that a value has set
// out; here it is seen for as long as that takes.
export const WAY = 600
let shining: { id: string; until: number }[] = []
function shine(ids: string[]): string[] {
  const now = performance.now()
  shining = [...shining.filter((x) => x.until > now && !ids.includes(x.id)), ...ids.map((id) => ({ id, until: now + 450 }))]
  return shining.map((x) => x.id)
}
export interface Shot { n: number; value: any }
const shots = new Map<string, Shot>(), watchers = new Set<() => void>()
let shotCount = 0
function film(flow: [string, any][]) {
  for (const [at, value] of flow) shots.set(at, { n: ++shotCount, value })
  watchers.forEach((f) => f())
}
/** The last value that set out from this output. */
export const useShot = (at: string) => useSyncExternalStore((f) => (watchers.add(f), () => void watchers.delete(f)), () => shots.get(at))
/** Pictures wanted once more, finer than before. */
const again = new Set<string>()
async function poll() {
  try {
    const l = await call<Live | null>('snapshot', role === 'panel' || playing ? { widths, watch: false, have: have(live.values, again) } : { charts: false })
    again.clear()
    look(l?.running ? l.camera : undefined)
    if (l) {
      l.values = keptPictures(live.values, l.values)
      if (role === 'diagram' && l.lit) l.lit = shine(l.lit)
      if (l.flow?.length) film(l.flow)
      setLive(l)
    }
    // It pauses by itself at a breakpoint.
    if (l?.running && role === 'diagram' && !!l.paused !== state.paused) set({ paused: !!l.paused })
    if (l?.running) return next(poll)
    if (role === 'panel') return // the diagram's window says when it is over
    // What local variables put into controls stays there.
    if (l) for (const n of state.doc.nodes) {
      const v = n.kind === 'local_write' ? l.values[n.props.of] : undefined, of = state.doc.nodes.find((q) => q.id === n.props.of)
      if (/^(num|bool|str)_control$/.test(of?.kind ?? '') && typeof v === typeof of!.props.value && v !== of!.props.value) keep(of!.id, v)
    }
    set({ running: false, paused: false, message: l?.failure?.message ?? state.message, selected: l?.failure?.node ? new Set([l.failure.node]) : state.selected })
  } catch (e) {
    if (role === 'panel') return
    set({ running: false, paused: false })
    say(e)
  }
}

/** A sub-VI is saved with its program. */
export const dirty = (s: State) => !subKey && s.doc !== s.saved && (s.doc.nodes.length > 0 || s.path !== null)
/** It is as in this file now. */
export function saved(doc: Doc, path: string) {
  const name = path.split(/[\\/]/).at(-1)!.replace(/\.(vicraft|klab)$/i, ''), named = { ...state.doc, name }
  set({ path, doc: named, saved: state.doc === doc ? named : state.saved })
}

/** Opens a sub-VI in a window of its own. */
function openPart(key: string, p: Part) {
  const { diagram } = sizes({ ...p, subs: state.doc.subs }, !inApp)
  openWindow(key, diagram.w, diagram.h).catch(say)
}
export function openSub(key: string) {
  const p = state.doc.subs?.[key]
  if (p) openPart(key, p)
}
/** Shows what a ready-made block does, built from smaller blocks. Once it is
 *  changed, that block becomes a sub-VI of its own; the others stay. */
export function openInside(id: string) {
  const n = state.doc.nodes.find((q) => q.id === id), p = n && S.insides[n.kind]
  if (p) openPart(insideKey(subKey, id), p)
}
export async function closeSub() {
  if (!subKey) return
  if (state.running) await abort()
  await closeWindow()
}
export function createSub() {
  try {
    let id = ''
    edit((d) => { const [next, b] = S.create(d, state.selected, state.types); id = b; return next })
    set({ selected: new Set([id]) })
  } catch (e) {
    say(e)
  }
}
/** What to look at after a LabVIEW VI was opened. */
export const heard = (name: string, notes: string[]) => `“${name}” was opened from LabVIEW. To look at:\n${notes.map((n) => `• ${n}`).join('\n')}`
/** Takes a saved program in; gives its key. */
export async function insertSub(): Promise<string | null> {
  try {
    const f = await openFile(false)
    if (!f) return null
    const [doc, key] = S.take(state.doc, { ...read(f.text), name: f.name })
    set({ doc, past: [...state.past.slice(-199), state.doc], future: [], ...(f.notes?.length ? { message: heard(f.name, f.notes) } : {}) })
    return key
  } catch (e) {
    say(e)
    return null
  }
}
/** Both windows just large enough for the program, side by side. */
export async function fitWindows(doc = state.doc) {
  await windows('tile', sizes(doc, !inApp && (role === 'panel' || state.palette)))
  // The page gets its new size a little later, and not always at once.
  const show = () => { dispatchEvent(new Event('klab-fitted')); requestAnimationFrame(() => dispatchEvent(new CustomEvent('klab-zoom', { detail: 0 }))) }
  addEventListener('resize', show)
  setTimeout(show, 150)
  setTimeout(() => { removeEventListener('resize', show); show() }, 700)
}
/** The other window of this program; a sub-VI's is made when it is first asked for. */
export const showOther = () => windows('switch', sizes(state.doc, !inApp && role === 'diagram'))
/** Before anything was opened, only Getting Started is there. */
let begun = false
export async function openEmpty() {
  if (!begun) await load({ ...empty }, null)
}
export async function load(doc: Doc, path: string | null) {
  begun = true
  await put(doc, path)
  if (inApp && !playing) await fitWindows()
}
/** As in LabVIEW: closed, one is back at the start window. False if the user would rather stay. */
export async function closeProgram() {
  if (!(await mayLeave())) return false
  begun = false
  await put({ ...empty }, null)
  if (inApp) await windows('close')
  return true
}
async function put(doc: Doc, path: string | null) {
  if (state.running) {
    await abort()
    // The next look at the engine sees that it has ended; then a new one may start.
    for (let k = 0; state.running && k < 50; k++) await new Promise((r) => setTimeout(r, 20))
  }
  joined = ''
  doc = layWires(tidy(doc))
  known.clear()
  tellSubs({ t: 'close' })
  set({ iconOf: null, doc, saved: doc, path, past: [], future: [], selected: new Set(), probes: [], pauses: {}, message: null, showProblems: false, wiring: null })
  setLive(nothing)
  check()
}
async function mayLeave() {
  if (!dirty(state)) return true
  if (!inApp) return confirm(`Leave “${state.doc.name}” without saving it?`)
  const r = await choose('leave', state.doc.name)
  if (r === 'save') await save()
  return r === 'drop' || (r === 'save' && !dirty(state))
}
export async function quit() {
  if (await mayLeave()) windows('quit')
}
export async function newProgram() {
  if (await mayLeave()) load({ ...empty }, null)
}
async function show(f: Opened) {
  await load({ ...read(f.text), name: f.name }, f.path)
  if (f.from) remember(f.from, f.name)
  if (f.notes?.length) set({ message: heard(f.name, f.notes) })
  if (f.go) await run()
}
/** A file that Getting Started named; what goes wrong is told there. */
export async function openPath(path: string) {
  if (isProject(path)) return openProject(path)
  if (path.startsWith(ofExample)) {
    const x = (await import('./examples')).examples.find((e) => e.name === path.slice(ofExample.length))
    if (!x) throw new Error('There is no such example any more.')
    return open(x.text)
  }
  const f = await readFile(path)
  if (await mayLeave()) await show(f)
}
export async function open(text?: string) {
  try {
    if (!(await mayLeave())) return
    if (text) {
      await load(read(text), null)
      const x = (await import('./examples')).examples.find((e) => e.text === text)
      if (x) remember(ofExample + x.name, x.name)
      return
    }
    const path = inApp ? await pickProgram() : null
    if (path && isProject(path)) return await openProject(path)
    const f = inApp ? path && (await readFile(path)) : await openFile()
    if (f) await show(f)
  } catch (e) {
    say(e)
  }
}
export async function save(as = false) {
  try {
    const doc = state.doc, r = await saveFile(as ? null : state.path, doc.name, write(doc))
    if (!r) return
    if (r.path) remember(r.path, r.name)
    const named = { ...state.doc, name: r.name }
    set({ path: r.path, doc: named, ...(state.doc === doc ? { saved: named } : {}) })
  } catch (e) {
    say(e)
  }
}
/** What the user should know about a VI that was written. */
export const written = (name: string, notes: string[]) => `“${name}.vi” is saved, for LabVIEW 2021 or later. Open it in LabVIEW and look it through before you rely on it.${notes.map((n) => `\n• ${n}`).join('')}`
/** A copy as a LabVIEW VI; the program itself stays the .vicraft file. */
export async function saveAsVI() {
  try {
    const all = state.doc, r = await saveVI(all.name, JSON.parse(write(all)))
    if (r) set({ message: written(r.name, r.notes) })
  } catch (e) {
    say(e)
  }
}
export async function findPorts() {
  await call<State['ports']>('ports').then((ports) => set({ ports }), say)
}

/** Asks once more for what the panel shows, as when a graph is zoomed. */
export function refresh(id?: string) {
  if (id && live.values[id]) again.add(id)
  if (!state.running && Object.keys(live.values).length) poll()
}
