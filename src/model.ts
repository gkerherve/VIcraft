// The program as the editor holds it, and where everything is on the diagram.
import { propTitle } from './looks'
import { given } from './events'
import { isShape } from './pictures'
import list from '../engine/catalogue.json'
import { signature } from './dll'
import { byName, chosen, inShort } from './clusters'
import { toLine } from './lists'

export type Props = Record<string, any>
export interface Rect { x: number; y: number; w: number; h: number }
export interface Tunnel { id: string; kind: 'in' | 'out' | 'shift'; index?: boolean; default?: boolean; /** Loop outputs: arrays one after the other; only when told. */ join?: boolean; when?: boolean; /** Shift registers: left sides for 2, 3… turns ago. */ more?: number; /** From the structure's top. */ y: number }
export interface Node {
  id: string
  kind: string
  x: number
  y: number
  /** Structures only. */
  w?: number
  h?: number
  parent: string | null
  frame: number
  label: string
  props: Props
  inputs: Props
  tunnels?: Tunnel[]
  /** Place on the front panel. */
  panel?: Rect
  /** Case: the frame shown. */
  show?: number
  /** A breakpoint. */
  stop?: boolean
  /** Sub-VIs: the terminals, from the program inside. */
  ports?: { title: string; icon?: string; in: Port[]; out: Port[] }
}
export interface End { node: string; port: string }
/** `bend`: where the user has put its parts; see `route`. */
export interface Wire { id: string; parent: string | null; frame: number; from: End; to: End; bend?: number[]; /** VIcraft chose the bends, and may choose again. */ auto?: boolean }
/** What a sub-VI holds. */
export interface Part { name: string; nodes: Node[]; wires: Wire[]; /** What it looks like as a block: see icon.ts. */ icon?: string }
export interface Doc extends Part { subs?: Record<string, Part> }

export interface Port { name: string; /** If it is not the name. */ label?: string; type: string; default?: any; /** A whole number that stands for one of these. */ choices?: string[] }
export interface Spec { kind: string; title: string; group: string; symbol?: string; in: Port[]; out: Port[]; props?: Props; panel?: 'control' | 'indicator'; grow?: string; /** What it does, where `about` does not say. */ help?: string }

export const catalogue = list as unknown as Spec[]
const byKind = new Map(catalogue.map((s) => [s.kind, s]))
export const spec = (kind: string): Spec => byKind.get(kind) ?? { kind, title: kind, group: '', in: [], out: [] }

export const isStructure = (n: { kind: string }) => isLoop(n) || hasFrames(n)
export const isLoop = (n: { kind: string }) => n.kind === 'while' || n.kind === 'for'
/** Several diagrams on top of each other, one shown. */
export const hasFrames = (n: { kind: string }) => n.kind === 'case' || n.kind === 'sequence' || n.kind === 'event'
export const isConst = (n: { kind: string }) => n.kind.endsWith('_const')
/** Stands for a control or an indicator, with no wire to it. */
export const isLocal = (n: { kind: string }) => /^(local|prop)_/.test(n.kind)
export const isProp = (n: { kind: string }) => n.kind.startsWith('prop_')
export const localName = (n: { kind: string; label: string; props: Props }) => (n.label || 'choose…') + (isProp(n) ? ` ▸ ${propTitle(n.props.prop)}` : '')
/** Has a text of its own, and inputs and outputs that the user names: `props.ins`, `props.outs`. */
export const isCoded = (n: { kind: string }) => n.kind === 'formula_node' || n.kind === 'python_node' || n.kind === 'dll_node'
/** Its inputs and outputs follow from the text. */
const isCall = (n: { kind: string }) => n.kind === 'dll_node'
/** Their rows, from the top. */
export const codeRow = 22, codeTop = 18
const own = (n: Node, side: 'in' | 'out'): Port[] => (n.props[side === 'in' ? 'ins' : 'outs'] ?? []).map((label: string, k: number) => ({ name: `${side} ${k}`, label: label || 'no name yet', type: n.kind === 'formula_node' ? 'N' : side === 'out' ? n.props.types?.[k] ?? 'dbl' : 'any' }))
export const frames = (n: Node): string[] => (hasFrames(n) ? n.props.frames ?? [] : [''])

const named = (n: Node): Port[] => chosen(n).map((name, k) => ({ name: `element ${k}`, label: name || 'choose an element', type: 'any' }))
/** Its inputs and outputs are rows, each beside its name. */
export const rowed = (n: { kind: string }) => byName(n.kind)
export const rowHigh = 16
export function inputs(n: Node): Port[] {
  if (n.kind === 'subvi') return n.ports?.in ?? []
  const s = spec(n.kind)
  if (n.kind === 'bundle_name') return [...s.in, ...named(n)]
  if (isCall(n)) return [s.in[0], ...signature(String(n.props.code ?? '')).in, s.in[1]]
  if (isCoded(n)) return [...own(n, 'in'), ...s.in]
  if (!s.grow) return s.in
  const type = n.kind === 'str_concat' ? 'str' : n.kind === 'bundle' || n.kind === 'str_format' ? 'any' : n.kind === 'index_bundle' ? '[any]' : 'T'
  return [...s.in, ...Array.from({ length: n.props.n ?? 2 }, (_, k) => ({ name: `${s.grow} ${k}`, type }))]
}
export const wireType = (n: Node, port: string, dir: 'in' | 'out') => (dir === 'in' ? inputs(n) : outputs(n)).find((p) => p.name === port)
export function outputs(n: Node): Port[] {
  if (n.kind === 'subvi') return n.ports?.out ?? []
  if (n.kind === 'unbundle_name') return named(n)
  if (isCall(n)) return [...signature(String(n.props.code ?? '')).out, ...spec(n.kind).out]
  if (isCoded(n)) return [...own(n, 'out'), ...spec(n.kind).out]
  if (n.kind === 'unbundle') return Array.from({ length: n.props.n ?? 2 }, (_, k) => ({ name: `element ${k}`, type: `#${k}` }))
  return spec(n.kind).out
}

/** Some nodes fit in a square; those with words need more room. */
export function size(n: Node): { w: number; h: number } {
  if (isStructure(n)) return { w: n.w ?? 240, h: n.h ?? 160 }
  if (n.kind === 'wire_end') return { w: 10, h: 10 }
  if (spec(n.kind).panel) return { w: 58, h: 26 }
  if (n.kind === 'num_const') return { w: Math.max(34, String(n.props.value ?? 0).length * 7.5 + 14), h: 22 }
  if (n.kind === 'bool_const') return { w: 34, h: 22 }
  if (n.kind === 'array_const') return { w: Math.min(220, Math.max(40, toLine(n.props.value).length * 7.2 + 28)), h: 22 }
  if (n.kind === 'str_const') return { w: Math.min(220, Math.max(48, String(n.props.value ?? '').length * 7.2 + 16)), h: 22 }
  if (n.kind === 'cluster_const') return { w: Math.min(240, Math.max(48, inShort(n.props.type, n.props.value).length * 7.4 + 44)), h: 22 }
  if (isCoded(n)) return { w: Math.max(180, n.w ?? 300), h: Math.max(84, n.h ?? (isCall(n) ? 96 : 150), Math.max(inputs(n).length, outputs(n).length) * codeRow + 14) }
  if (isLocal(n)) return { w: Math.round(Math.min(260, localName(n).length * 6.8 + 32)), h: 22 }
  const rows = Math.max(inputs(n).length, outputs(n).length)
  if (rowed(n)) return { w: Math.round(Math.min(200, Math.max(56, ...chosen(n).map((t) => (t || '?').length * 6.8 + 18)))), h: Math.max(1, rows) * rowHigh }
  if (isShape(n.kind)) return { w: 36, h: Math.max(34, rows * 14 + 4) }
  // Always a square, whatever goes in: the wires share its side.
  const side = Math.max(n.kind === 'subvi' ? 52 : 40, rows * 10)
  return { w: side, h: side }
}

/** Where wire `k` of `all` meets the side of a block. On a square the first and
 *  the last have the same place on every block, so that a chain of them is straight. */
export const pin = (h: number, k: number, all: number, shape: boolean) => (shape || all < 2 ? (h * (k + 0.5)) / all : h / 8 + (h * 0.75 * k) / (all - 1))

export interface Diagram { parent: string | null; frame: number }
export const same = (a: Diagram, b: Diagram) => a.parent === b.parent && a.frame === b.frame
export const home = (n: Node | Wire): Diagram => ({ parent: n.parent, frame: n.frame })

/** A place a wire can end, and the diagram that wire is in. */
export interface Term extends End { dir: 'in' | 'out'; x: number; y: number; at: Diagram; type: string; name: string; default?: any }

export function terms(n: Node, frame = n.show ?? 0): Term[] {
  const { w, h } = size(n)
  const at = home(n)
  if (!isStructure(n)) {
    const side = (ports: Port[], dir: 'in' | 'out'): Term[] =>
      ports.map((p, k) => ({ node: n.id, port: p.name, name: p.label ?? p.name, dir, at, type: p.type === 'rep' ? n.props.rep : p.type === 'given' ? n.props.type : p.type, default: p.default, x: n.x + (dir === 'in' ? 0 : w), y: isCoded(n) ? n.y + codeTop + k * codeRow : Math.round(n.y + pin(h, k, ports.length, isShape(n.kind) || rowed(n))) }))
    return [...side(inputs(n), 'in'), ...side(outputs(n), 'out')]
  }
  const inside: Diagram = { parent: n.id, frame: hasFrames(n) ? frame : 0 }
  const t = (port: string, name: string, dir: 'in' | 'out', d: Diagram, x: number, y: number, type = 'any'): Term => ({ node: n.id, port, name, dir, at: d, x: n.x + x, y: n.y + y, type })
  const out: Term[] = []
  if (isLoop(n)) out.push(t('i', 'iteration', 'out', inside, 32, h - 20, 'i32'))
  if (n.kind === 'for') out.push(t('N', 'count', 'in', at, 0, 20, 'i32'), t('n', 'count', 'out', inside, 32, 20, 'i32'))
  if (n.kind === 'while') out.push(t('stop', n.props.go_on ? 'continue if true' : 'stop if true', 'in', inside, w - 32, h - 20, 'bool'))
  if (n.kind === 'case') out.push(t('?', 'case selector', 'in', at, 0, h / 2))
  if (n.kind === 'event') {
    out.push(t('timeout', 'timeout in ms (-1: waits for ever)', 'in', at, 0, 20, 'i32'))
    const list = [['time', 'time of the event (s)', 'dbl'], ...(String(n.props.frames?.[frame] ?? '').includes('change:') ? [[`old:${frame}`, 'value before', 'any'], [`new:${frame}`, 'new value', 'any']] : []), ...given(n.props.frames?.[frame]).map(([g, type, words]) => [`${g}:${frame}`, words, type])]
    list.forEach(([port, name, type], k) => out.push(t(port, name, 'out', inside, 48, h - 14 - 18 * (list.length - 1 - k), type)))
  }
  for (const q of n.tunnels ?? []) {
    const y = tunnelY(n, q)
    if (q.kind === 'in') out.push(t(`${q.id}:a`, 'tunnel', 'in', at, -5, y), t(`${q.id}:b`, 'tunnel', 'out', inside, 5, y))
    else if (q.kind === 'out') out.push(t(`${q.id}:a`, 'tunnel', 'in', inside, w - 5, y), t(`${q.id}:b`, 'tunnel', 'out', at, w + 5, y), ...(q.when ? [t(`${q.id}:when`, 'condition: only turns with True count', 'in', inside, w - 5, y + 14, 'bool')] : []))
    else if (n.kind === 'sequence') out.push(t(`${q.id}:init`, 'register: first value', 'in', at, -7, y), t(`${q.id}:get`, 'register: from the frames before', 'out', inside, 7, y),
      t(`${q.id}:put`, 'register: to the next frames', 'in', inside, w - 7, y), t(`${q.id}:out`, 'register: last value', 'out', at, w + 7, y))
    else out.push(t(`${q.id}:init`, 'shift register: first value', 'in', at, -7, y), t(`${q.id}:get`, 'shift register: from the last turn', 'out', inside, 7, y),
      t(`${q.id}:put`, 'shift register: to the next turn', 'in', inside, w - 7, y), t(`${q.id}:out`, 'shift register: last value', 'out', at, w + 7, y),
      ...Array.from({ length: q.more ?? 0 }, (_, k) => [t(`${q.id}:init${k + 2}`, `shift register: first value for ${k + 2} turns ago`, 'in', at, -7, y + 18 * (k + 1)), t(`${q.id}:get${k + 2}`, `shift register: from ${k + 2} turns ago`, 'out', inside, 7, y + 18 * (k + 1))]).flat())
  }
  return out
}
/** How far a tunnel goes down from its middle. */
export const tunnelLow = (q: Tunnel) => (q.when ? 14 : 18 * (q.more ?? 0))
export const tunnelY = (n: Node, q: Tunnel) => Math.max(14, Math.min(size(n).h - 14 - tunnelLow(q), q.y))

const plain = { dbl: '#e2700a', i32: '#1b5fd0', bool: '#138a3c', str: '#cf3595', err: '#94821a', serial: '#7b41b3', board: '#0a8790', task: '#8a4a12', img: '#3a4a9c', cdb: '#b8450a', variant: '#6b2f8f' }
export const colours: Record<string, string> = { ...plain }
/** A theme may bring its own colours of wires; without any they are VIcraft's. */
export const paint = (theirs?: Record<string, string>) => void Object.assign(colours, plain, theirs)
export const words: Record<string, string> = {
  dbl: 'DBL number', i32: 'I32 integer', bool: 'Boolean', str: 'string', err: 'error', serial: 'instrument or port', board: 'Arduino or Raspberry Pi', task: 'DAQmx task', img: 'image', cdb: 'CDB complex number', variant: 'variant',
  N: 'number', K: 'number, text or other key', C: 'complex number', R: 'number', L: 'Boolean', E: 'anything comparable', T: 'any type', any: 'any type', plot: 'number, array or cluster', curve: 'array of numbers', xy: 'cluster of X and Y arrays', cluster: 'cluster',
}
/** What is in a queue or a notifier ("queue[dbl]"). */
export const queueOf = (t?: string) => t?.match(/^(?:queue|notifier)\[(.*)\]$/)?.[1]
/** Key and value of a map ("map[str,dbl]"); a set has only a key. */
export function heldBy(t?: string): { key: string; value?: string } | undefined {
  const m = t?.match(/^(map|set)\[(.*)\]$/)
  if (!m) return
  if (m[1] === 'set') return { key: m[2] }
  // The comma that is not inside another type.
  let deep = 0, quoted = false
  for (let k = 0; k < m[2].length; k++) { const c = m[2][k]; if (c === '"') quoted = !quoted; if (quoted) continue; if ('[{'.includes(c)) deep++; if (']}'.includes(c)) deep--; if (c === ',' && !deep) return { key: m[2].slice(0, k), value: m[2].slice(k + 1) } }
}
/** A type as the engine writes it ("[dbl]") in words. */
export function typeName(t: string): string {
  if (t.startsWith('[')) return `array of ${typeName(t.slice(1, -1))}`
  if (t.startsWith('{')) return 'cluster'
  const of = queueOf(t)
  if (of) return `${t.startsWith('q') ? 'queue' : 'notifier'} of ${typeName(of)}`
  const held = heldBy(t)
  if (held) return held.value === undefined ? `set of ${typeName(held.key)}` : `map from ${typeName(held.key)} to ${typeName(held.value)}`
  return words[t] ?? 'any type'
}
export function look(type: string | undefined): { colour: string; width: number } {
  if (!type) return { colour: '#555b66', width: 1.6 }
  if (type.startsWith('{')) return { colour: '#8a5a2b', width: 3 }
  if (queueOf(type)) return { colour: '#0b6e5a', width: 2.4 }
  if (heldBy(type)) return { colour: type[0] === 'm' ? '#7a5c00' : '#4e6b12', width: 3 }
  const depth = type.match(/^\[*/)![0].length
  return { colour: colours[type.replace(/[[\]]/g, '')] ?? '#8a5a2b', width: 1.8 + depth * 1.8 }
}

type Point = { x: number; y: number }
/** Where a wire turns, if nobody has moved it: x of its first upright part, y
 *  of the level part after it, x of the next, and so on. It leaves and
 *  arrives level, so there is an odd number of these, or none. */
function ownBends(a: Point, b: Point): number[] {
  if (a.y === b.y && b.x > a.x) return []
  if (b.x >= a.x + 16) return [Math.round((a.x + b.x) / 2)]
  return [a.x + 10, Math.abs(a.y - b.y) > 60 ? Math.round((a.y + b.y) / 2) : Math.max(a.y, b.y) + 34, b.x - 10]
}
/** The bends drawn: the user's, unless its ends have since moved so that a
 *  single turn no longer lies between them. */
export function bendsOf(a: Point, b: Point, bend?: number[]): number[] {
  if (!bend?.length || (bend.length === 1 && (a.y === b.y || bend[0] < a.x + 4 || bend[0] > b.x - 4))) return ownBends(a, b)
  return bend
}
/** A wire's corners. Part k goes from corner k to k + 1; even parts are level. */
export function route(a: Point, b: Point, bend?: number[]): [number, number][] {
  const v = bendsOf(a, b, bend), out: [number, number][] = [[a.x, a.y]]
  v.forEach((q, k) => out.push(k % 2 ? [out[out.length - 1][0], q] : [q, out[out.length - 1][1]]))
  if (v.length) out.push([out[out.length - 1][0], b.y])
  out.push([b.x, b.y])
  return out
}
