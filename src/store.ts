// What the window shows: the program with its undo steps, the selection, and
// the running program's values.
import { useSyncExternalStore } from 'react'
import { type Opened, readFile, call, openFile, saveFile, saveVI } from './api'
import { remember } from './startLink'
import { read, tidy, write } from './edit'
import { layWires } from './tidy'
import { inApp, listen, role, send, windows } from './link'
import type { Doc, Part, Term } from './model'
import * as S from './subvi'
import { bars, keepTheme, keptTheme, wear } from './theme'
import { sizes } from './windowSize'
import type { Entry } from './entries'

export interface Problem { node: string | null; wire: string | null; message: string }
export interface Trace { first: number; count: number; step: number; lo: (number | null)[]; hi: (number | null)[] }
export interface Live {
  running: boolean
  paused?: boolean
  /** The node it is paused before. */
  at?: string | null
  /** Seconds it has run, and of processor time used. */
  time?: number
  cpu?: number | null
  failure: { node: string | null; message: string } | null
  values: Record<string, any>
  charts: Record<string, Trace[]>
  loops: Record<string, number>
  wires?: Record<string, any>
  lit?: string[]
}
export interface Menu { x: number; y: number; items: (MenuItem | null)[] }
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

/** A program left behind to work on a sub-VI in it. */
interface Level { doc: Doc; past: Doc[]; future: Doc[]; /** The sub-VI opened. */ key: string; /** What it was then, and when last saved. */ was: Doc; saved: Doc }

export type Tool = 'auto' | 'select' | 'wire' | 'hand' | 'ask' | 'probe' | 'break'

interface State {
  /** The floating palette is open. */
  palette: boolean
  /** The help window: what the thing under the pointer is. */
  help: boolean
  /** Its id. */
  theme: string
  /** What the mouse does on the diagram. */
  tool: Tool
  /** From the program itself to the one around the sub-VI shown. */
  around: Level[]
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
  ports: { serial: string[]; board: string[] }
}

const gridKey = `klab-grid-${role}`
// In the app both windows have one help window between them.
const helpKey = inApp ? 'klab-help' : `klab-help-${role}`
const paletteKey = `klab-palette-${inApp ? 'window-open' : 'open'}-${role}`
const kept = localStorage.getItem(gridKey)
export const empty: Doc = { name: 'Untitled', nodes: [], wires: [] }
let state: State = {
  theme: keptTheme(), tool: 'auto', palette: (localStorage.getItem(paletteKey) ?? (role === 'diagram' || inApp ? 'on' : 'off')) === 'on', help: localStorage.getItem(helpKey) === 'on', around: [], doc: empty, past: [], future: [], saved: empty, path: null, selected: new Set(), problems: [], types: {}, coerced: new Set(), highlight: false, grid: kept ? kept === 'on' : role === 'panel',
  probes: [], running: false, paused: false, showProblems: false, message: null, menu: null, placing: null, drawing: null, wiring: null, ports: { serial: ['Loopback'], board: ['Simulated'] },
}
const listeners = new Set<() => void>()
export const get = () => state
export function set(p: Partial<State>) {
  take(p)
  if (role === 'diagram') tell(p)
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
const shared = ['doc', 'selected', 'running', 'paused', 'problems', 'message'] as const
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
        const was = state.running
        // Older than what has been done here since: wait for the next.
        take({ ...rest, ...(doc && ack >= sent ? { doc } : {}), ...(selected ? { selected: new Set(selected) } : {}) })
        if (doc && ack >= sent && !doc.nodes.some((n) => n.id in live.values || n.id in live.charts)) setLive(nothing)
        if (state.running && !was) poll()
        return
      }
      case 'doc': taken = m.n; return m.join === 'quiet' ? quietly(() => m.doc) : edit(() => m.doc, m.join)
      case 'value': taken = m.n; return keep(m.id, m.value)
      case 'select': return set({ selected: new Set(m.ids) })
      case 'message': return set({ message: m.text })
      case 'ask': case 'told': return void dispatchEvent(new CustomEvent(`klab-${m.t}`, { detail: m }))
      case 'help': return set({ help: m.on })
      case 'theme': wear(m.id); return set({ theme: m.id })
      case 'do': return act(m.name)
      case 'find': set({ selected: new Set([m.id]) }); return void dispatchEvent(new CustomEvent('klab-found', { detail: m.id }))
    }
  })
  if (role === 'panel') send({ t: 'hello' })
  else {
    tell(state)
    bars(state.theme)
  }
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
/** How many points across each chart has room for. */
export const widths: Record<string, number> = {}

/** Changes the program. Steps with the same `join` undo as one. */
let joined = ''
export function edit(f: (d: Doc) => Doc, join = '') {
  let doc = f(state.doc)
  if (doc === state.doc) return
  // New nodes and wires: the other wires make way.
  if (doc.wires.length !== state.doc.wires.length || doc.nodes.length !== state.doc.nodes.length || doc.wires.some((w, k) => w.id !== state.doc.wires[k].id)) doc = layWires(doc)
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
const keep = (id: string, value: any) =>
  quietly((d) => ({ ...d, nodes: d.nodes.map((n) => (n.id === id ? { ...n, props: { ...n.props, value } } : n)) }))
export function undo() {
  const doc = state.past.at(-1)
  if (!doc) return
  joined = ''
  set({ doc, past: state.past.slice(0, -1), future: [state.doc, ...state.future], selected: new Set(), wiring: null })
  check()
}
export function redo() {
  const [doc, ...future] = state.future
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

const level = () => (state.highlight ? 2 : state.probes.length || state.tool === 'ask' || state.paused || state.doc.nodes.some((n) => n.stop) || Object.values(state.doc.subs ?? {}).some((p) => p.nodes.some((n) => n.stop)) ? 1 : 0)
export async function run() {
  if (state.running) return
  await checkNow()
  if (state.problems.length) return set({ showProblems: true })
  try {
    await call('run', { program: state.doc, watch: level() })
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
export async function step() {
  if (state.running && state.paused) await call('step').catch(say)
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
}
export function chooseTheme(id: string) {
  wear(id)
  set({ theme: id })
  keepTheme(id)
  bars(id)
  send({ t: 'theme', id })
}
export function toggleHelp(on = !state.help) {
  set({ help: on })
  localStorage.setItem(helpKey, on ? 'on' : 'off')
  if (inApp) send({ t: 'help', on })
}
export const getLive = () => live
export async function abort() {
  await call('abort').catch(say)
}
export function setHighlight(highlight: boolean) {
  set({ highlight })
  call('watch', { level: level() }).catch(say)
}
export function setProbes(probes: string[]) {
  set({ probes })
  call('watch', { level: level() }).catch(say)
}
/** A control was used. */
export function setValue(id: string, value: any, latch = false) {
  if (state.running) {
    setLive({ ...live, values: { ...live.values, [id]: value } })
    call('set', { id, value }).catch(say)
  }
  if (latch) return
  if (role === 'panel') {
    take({ doc: { ...state.doc, nodes: state.doc.nodes.map((n) => (n.id === id ? { ...n, props: { ...n.props, value } } : n)) } })
    send({ t: 'value', n: ++sent, id, value })
  } else keep(id, value)
}

/** At the next picture; a covered window gets none, so then a little later. */
function next(f: () => void) {
  let done = false
  const go = () => { if (!done) { done = true; clearTimeout(late); f() } }
  const late = setTimeout(go, 200)
  requestAnimationFrame(go)
}
async function poll() {
  try {
    const l = await call<Live | null>('snapshot', role === 'panel' ? { widths, watch: false } : { charts: false })
    if (l) setLive(l)
    // It pauses by itself at a breakpoint.
    if (l?.running && role === 'diagram' && !!l.paused !== state.paused) set({ paused: !!l.paused })
    if (l?.running) return next(poll)
    if (role === 'panel') return // the diagram's window says when it is over
    set({ running: false, paused: false, message: l?.failure?.message ?? state.message, selected: l?.failure?.node ? new Set([l.failure.node]) : state.selected })
  } catch (e) {
    if (role === 'panel') return
    set({ running: false, paused: false })
    say(e)
  }
}

/** Level k's program as it is now. */
const now = (s: State, k: number) => s.around[k]?.doc ?? s.doc
export const dirty = (s: State) => (now(s, 0) !== s.saved && (now(s, 0).nodes.length > 0 || s.path !== null)) || s.around.some((l, k) => now(s, k + 1) !== l.saved)
/** It is as in this file now. */
export function saved(doc: Doc, path: string) {
  const name = path.split(/[\\/]/).at(-1)!.replace(/\.(labcraft|vicraft|klab)$/i, ''), named = { ...state.doc, name }
  set({ path, doc: named, saved: state.doc === doc ? named : state.saved })
}
/** The program with the changes made in the sub-VIs now open put into it. */
const insideKey = 'inside:'
function put(l: Level, sub: Doc): Doc {
  if (sub === l.was) return l.doc
  if (l.key.startsWith(insideKey)) return layWires(S.own(l.doc, l.key.slice(insideKey.length), sub))
  const part: Part = { name: sub.name, nodes: sub.nodes, wires: sub.wires }
  return S.refresh({ ...l.doc, subs: { ...l.doc.subs, ...sub.subs, [l.key]: part } })
}
const whole = (s: State) => s.around.reduceRight((sub, l) => put(l, sub), s.doc)

const still = () => {
  if (state.running) say('Stop the program first.')
  return !state.running
}
const fresh = { selected: new Set<string>(), wiring: null, probes: [], problems: [], types: {}, coerced: new Set<string>(), showProblems: false, message: null }
/** Shows what is in a sub-VI, to be changed or tried on its own. */
export function openSub(key: string) {
  const p = state.doc.subs?.[key]
  if (p) enter(key, p)
}
/** Shows what a ready-made block does, built from smaller blocks. Once it is
 *  changed, that block becomes a sub-VI of its own; the others stay. */
export function openInside(id: string) {
  const n = state.doc.nodes.find((q) => q.id === id), p = n && S.insides[n.kind]
  if (p) enter(insideKey + id, p)
}
function enter(key: string, p: Part) {
  if (!still()) return
  if (state.around.some((l) => l.key === key)) return say(`“${p.name}” is already open.`)
  const doc = layWires({ ...p, subs: state.doc.subs })
  joined = ''
  set({ ...fresh, around: [...state.around, { doc: state.doc, past: state.past, future: state.future, key, was: doc, saved: doc }], doc, past: [], future: [] })
  setLive(nothing)
  check()
}
/** Back to the program at level `k`. */
export function closeSub(k = state.around.length - 1) {
  if (k < 0 || k >= state.around.length || !still()) return
  while (state.around.length > k) {
    const l = state.around.at(-1)!, clean = !dirty(state), doc = put(l, state.doc), around = state.around.slice(0, -1)
    const changed = doc !== l.doc
    // Saved with the change in it: then it is still as saved.
    if (clean && around.length) around[around.length - 1] = { ...around[around.length - 1], saved: doc }
    set({ ...fresh, around, doc, past: changed ? [...l.past, l.doc] : l.past, future: changed ? [] : l.future, ...(clean && !around.length ? { saved: doc } : {}) })
  }
  joined = ''
  setLive(nothing)
  check()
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
/** Before anything was opened, only Getting Started is there. */
let begun = false
export async function openEmpty() {
  if (!begun) await load({ ...empty }, null)
}
export async function load(doc: Doc, path: string | null) {
  begun = true
  if (state.running) {
    await abort()
    // The next look at the engine sees that it has ended; then a new one may start.
    for (let k = 0; state.running && k < 50; k++) await new Promise((r) => setTimeout(r, 20))
  }
  joined = ''
  doc = layWires(tidy(doc))
  set({ around: [], doc, saved: doc, path, past: [], future: [], selected: new Set(), probes: [], message: null, showProblems: false, wiring: null })
  setLive(nothing)
  check()
  if (inApp) await fitWindows()
}
async function mayLeave() {
  if (!dirty(state)) return true
  if (!inApp) return confirm(`Leave “${now(state, 0).name}” without saving it?`)
  const { ask } = await import('@tauri-apps/plugin-dialog')
  return ask(`Leave “${now(state, 0).name}” without saving it?`, { title: 'LabCraft', kind: 'warning' })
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
  const f = await readFile(path)
  if (await mayLeave()) await show(f)
}
export async function open(text?: string) {
  try {
    if (!(await mayLeave())) return
    if (text) return load(read(text), null)
    const f = await openFile()
    if (f) await show(f)
  } catch (e) {
    say(e)
  }
}
export async function save(as = false) {
  try {
    const doc = state.doc
    const { around } = state, all = whole(state)
    const r = await saveFile(as ? null : state.path, all.name, write(all))
    if (!r) return
    if (r.path) remember(r.path, r.name)
    const same = state.doc === doc && state.around === around
    if (!state.around.length) {
      const named = { ...state.doc, name: r.name }
      return set({ path: r.path, doc: named, ...(same ? { saved: named } : {}) })
    }
    const named = { ...state.around[0].doc, name: r.name }
    const next = state.around.map((l, k) => ({ ...l, ...(k ? {} : { doc: named }), ...(same ? { saved: now(state, k + 1) } : {}) }))
    set({ path: r.path, around: next, ...(same ? { saved: named } : {}) })
  } catch (e) {
    say(e)
  }
}
/** What the user should know about a VI that was written. */
export const written = (name: string, notes: string[]) => `“${name}.vi” is saved, for LabVIEW 2021 or later. Open it in LabVIEW and look it through before you rely on it.${notes.map((n) => `\n• ${n}`).join('')}`
/** A copy as a LabVIEW VI; the program itself stays the .labcraft file. */
export async function saveAsVI() {
  try {
    const all = whole(state), r = await saveVI(all.name, JSON.parse(write(all)))
    if (r) set({ message: written(r.name, r.notes) })
  } catch (e) {
    say(e)
  }
}
export async function findPorts() {
  await call<State['ports']>('ports').then((ports) => set({ ports }), say)
}

/** Asks once more for what the panel shows, as when a graph is zoomed. */
export function refresh() {
  if (!state.running && Object.keys(live.values).length) poll()
}
