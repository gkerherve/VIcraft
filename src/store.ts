// What the window shows: the program with its undo steps, the selection, and
// the running program's values.
import { useSyncExternalStore } from 'react'
import { call, openFile, saveFile } from './api'
import { read, tidy, write } from './edit'
import type { Doc, Term } from './model'

export interface Problem { node: string | null; wire: string | null; message: string }
export interface Trace { first: number; count: number; step: number; lo: (number | null)[]; hi: (number | null)[] }
export interface Live {
  running: boolean
  failure: { node: string | null; message: string } | null
  values: Record<string, any>
  charts: Record<string, Trace[]>
  loops: Record<string, number>
  wires?: Record<string, any>
  lit?: string[]
}
export interface Menu { x: number; y: number; items: (MenuItem | null)[] }
export interface MenuItem { text: string; do?: () => void; ticked?: boolean; off?: boolean }

interface State {
  doc: Doc
  past: Doc[]
  future: Doc[]
  saved: Doc
  path: string | null
  selected: Set<string>
  problems: Problem[]
  types: Record<string, string>
  coerced: Set<string>
  view: 'both' | 'panel' | 'diagram'
  highlight: boolean
  /** Outputs ("node:port") whose values are shown. */
  probes: string[]
  running: boolean
  showProblems: boolean
  message: string | null
  menu: Menu | null
  /** The palette opened at a point, and what it puts things into. */
  picker: { x: number; y: number; on: 'panel' | 'diagram'; wx: number; wy: number } | null
  /** A structure to be drawn. */
  drawing: string | null
  wiring: Term | null
  ports: { serial: string[]; board: string[] }
}

const empty: Doc = { name: 'Untitled', nodes: [], wires: [] }
let state: State = {
  doc: empty, past: [], future: [], saved: empty, path: null, selected: new Set(), problems: [], types: {}, coerced: new Set(), view: 'both', highlight: false,
  probes: [], running: false, showProblems: false, message: null, menu: null, picker: null, drawing: null, wiring: null, ports: { serial: ['Loopback'], board: ['Simulated'] },
}
const listeners = new Set<() => void>()
export const get = () => state
export function set(p: Partial<State>) {
  state = { ...state, ...p }
  listeners.forEach((f) => f())
}
const subscribe = (f: () => void) => (listeners.add(f), () => void listeners.delete(f))
export const use = <T>(f: (s: State) => T): T => useSyncExternalStore(subscribe, () => f(state))

let live: Live = { running: false, failure: null, values: {}, charts: {}, loops: {} }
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
  const doc = f(state.doc)
  if (doc === state.doc) return
  const go = join && join === joined
  joined = join
  set({ doc, past: go ? state.past : [...state.past.slice(-199), state.doc], future: [] })
  check()
}
/** A change that undo leaves alone: a control's value, the frame shown. */
export function quietly(f: (d: Doc) => Doc) {
  set({ doc: f(state.doc) })
}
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

let timer = 0
function check() {
  clearTimeout(timer)
  timer = window.setTimeout(checkNow, 60)
}
async function checkNow() {
  const doc = state.doc
  try {
    const r = await call<{ problems: Problem[]; types: Record<string, string>; coerced: string[] }>('check', { program: doc })
    if (doc === state.doc) set({ problems: r.problems, types: r.types, coerced: new Set(r.coerced) })
  } catch (e) {
    say(e)
  }
}

const level = () => (state.highlight ? 2 : state.probes.length ? 1 : 0)
export async function run() {
  if (state.running) return
  await checkNow()
  if (state.problems.length) return set({ showProblems: true })
  try {
    await call('run', { program: state.doc, watch: level() })
    set({ running: true, showProblems: false, message: null })
    poll()
  } catch (e) {
    say(e)
  }
}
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
export function setValue(id: string, value: number | boolean | string, latch = false) {
  if (state.running) {
    setLive({ ...live, values: { ...live.values, [id]: value } })
    call('set', { id, value }).catch(say)
  }
  if (!latch) quietly((d) => ({ ...d, nodes: d.nodes.map((n) => (n.id === id ? { ...n, props: { ...n.props, value } } : n)) }))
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
    const l = await call<Live | null>('snapshot', { widths })
    if (l) setLive(l)
    if (l?.running) return next(poll)
    set({ running: false, message: l?.failure?.message ?? state.message, selected: l?.failure?.node ? new Set([l.failure.node]) : state.selected })
  } catch (e) {
    set({ running: false })
    say(e)
  }
}

export const dirty = (s: State) => s.doc !== s.saved && (s.doc.nodes.length > 0 || s.path !== null)
export async function load(doc: Doc, path: string | null) {
  if (state.running) await abort()
  joined = ''
  doc = tidy(doc)
  set({ doc, saved: doc, path, past: [], future: [], selected: new Set(), probes: [], message: null, showProblems: false, wiring: null })
  setLive({ running: false, failure: null, values: {}, charts: {}, loops: {} })
  check()
}
async function mayLeave() {
  if (!dirty(state)) return true
  if (!('__TAURI_INTERNALS__' in window)) return confirm(`Leave “${state.doc.name}” without saving it?`)
  const { ask } = await import('@tauri-apps/plugin-dialog')
  return ask(`Leave “${state.doc.name}” without saving it?`, { title: 'kLab', kind: 'warning' })
}
export async function newProgram() {
  if (await mayLeave()) load({ ...empty }, null)
}
export async function open(text?: string) {
  try {
    if (!(await mayLeave())) return
    if (text) return load(read(text), null)
    const f = await openFile()
    if (f) load({ ...read(f.text), name: f.name }, f.path)
  } catch (e) {
    say(e)
  }
}
export async function save(as = false) {
  try {
    const doc = state.doc
    const r = await saveFile(as ? null : state.path, doc.name, write(doc))
    if (!r) return
    const named = { ...state.doc, name: r.name }
    set({ path: r.path, doc: named, saved: state.doc === doc ? named : doc })
  } catch (e) {
    say(e)
  }
}
export async function findPorts() {
  await call<State['ports']>('ports').then((ports) => set({ ports }), say)
}
