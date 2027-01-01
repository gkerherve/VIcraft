// What suits a wire: which inputs take what it carries, which blocks can be put
// into it, and how that is done.
import { parts } from './clusters'
import * as E from './edit'
import type { Entry } from './entries'
import { heldBy, type Doc, type Node, type Port, type Term, type Wire, home, inputs, isLocal, isStructure, outputs, queueOf, route, same, size, spec, terms } from './model'
import { portsOf } from './subvi'
import { layWires } from './tidy'

const depth = (t: string) => t.match(/^\[*/)![0].length
const item = (t: string) => (t.startsWith('[') ? t.slice(1, -1) : undefined)
const leaf = (t: string) => t.slice(depth(t), t.length - depth(t))
const isNum = (t: string) => ['dbl', 'i32'].includes(leaf(t))
/** Those that work on complex numbers as well. */
const bothWays = new Set(['add', 'sub', 'mul', 'div', 'neg', 'inc', 'dec', 'square', 'sqrt', 'recip', 'exp', 'ln', 'log10', 'pow', 'sin', 'cos', 'tan', 'abs', 'eq', 'ne', 'cpx_split', 'cpx_to_polar', 'cpx_conj', 'to_cpx'])
/** A connection, not a value. */
const isLink = (t: string) => ['err', 'serial', 'board', 'task', 'img'].includes(leaf(t)) || !!queueOf(t)
const reshaped = (t: string, to: string) => '['.repeat(depth(t)) + to + ']'.repeat(depth(t))
/** Numbers turn into each other, also in arrays of the same shape. */
const alike = (a: string, b: string): boolean => a === b || (isNum(a) && isNum(b) && depth(a) === depth(b)) || (parts(a).length > 0 && parts(a).length === parts(b).length && parts(a).every((p, k) => alike(p.type, parts(b)[k].type)))

/** Whether an input of type `want`, as the catalogue writes it, takes a wire that carries `have`. */
export function takes(want: string, have: string): boolean {
  const c = parts(have)
  switch (want) {
    case 'any': case 'local': case 'prop': return true
    case 'T': return true
    case '[T]': case '[any]': return depth(have) > 0
    case '[[T]]': return depth(have) > 1
    case 'queue[T]': case 'notifier[T]': return !!queueOf(have) && have[0] === want[0]
    case 'N': case 'rep': return isNum(have) && (want === 'N' || !depth(have))
    case 'K': return !isLink(have) && !heldBy(have) && leaf(have) !== 'variant'
    case '[K]': return depth(have) > 0 && takes('K', have.slice(1, -1))
    case 'map[K,T]': case 'set[K]': return !!heldBy(have) && have[0] === want[0]
    case 'cdb': case '[cdb]': return alike(want, have) || (isNum(have) && depth(have) === depth(want))
    case 'L': return leaf(have) === 'bool'
    case 'E': return isNum(have) || ['bool', 'str'].includes(leaf(have))
    case 'cluster': return c.length > 0
    case 'plot': return (isNum(have) && depth(have) < 2) || (c.length > 0 && c.every((p) => isNum(p.type) && !depth(p.type)))
    case 'curve': return (isNum(have) && [1, 2].includes(depth(have))) || (c.length === 3 && c.every((p) => isNum(p.type)) && depth(c[2].type) > 0)
    case 'xy': { const own = c.length ? c : parts(item(have)); return [2, 3].includes(own.length) && own.every((p) => isNum(p.type) && depth(p.type) === 1) }
    case 'grid': return isNum(have) && depth(have) === 2
    case 'groups': return isNum(have) && [1, 2].includes(depth(have))
    case 'figures': return isNum(have) && depth(have) < 3
    case 'data': return !isLink(have)
    default: return alike(want, have) || (want === 'serial' && have === 'str')
  }
}
/** What an output of type `out` gives when only the input of type `want` is wired, and to `have`. */
function gives(out: string, want: string, have: string): string | null {
  const one = want === 'T' ? have : want === '[T]' ? item(have) : want === 'queue[T]' || want === 'notifier[T]' ? queueOf(have) : want === '[[T]]' ? item(item(have) ?? '') : undefined
  if (out === 'queue[T]' || out === 'notifier[T]') return out === want ? have : one === undefined ? null : out.replace('T', one)
  const held = heldBy(have), key = want === 'K' ? have : want === '[K]' ? item(have) : held?.key
  if (out === 'map[K,T]' || out === 'set[K]') return out === want ? have : out === 'set[K]' && key ? `set[${key}]` : null
  if (out === 'K') return key ?? null
  if (out === '[K]') return key ? `[${key}]` : null
  if (out === 'C') return want === 'N' ? reshaped(have, 'cdb') : null
  if (out === 'R') return want === 'N' ? reshaped(have, leaf(have) === 'cdb' ? 'dbl' : leaf(have)) : null
  if (held?.value && (out === 'T' || out === '[T]')) return out === 'T' ? held.value : `[${held.value}]`
  if (out === 'T') return one ?? null
  if (out === '[T]') return one === undefined ? null : `[${one}]`
  if (out === 'same') return want === 'cluster' ? have : null
  if (['N', 'L', 'D', 'I', 'B'].includes(out)) return ['N', 'L', 'E'].includes(want) ? (out === 'N' || out === 'L' ? have : reshaped(have, { D: 'dbl', I: 'i32', B: 'bool' }[out]!)) : null
  return /^[[{]*(dbl|i32|bool|str|err|serial|board|task|img|cdb|variant)\b/.test(out) || parts(out).length ? out : null
}

/** A block as it would be put down. */
const block = (e: Entry, d: Doc): Node => ({ id: '', kind: e.kind, x: 0, y: 0, label: '', parent: null, frame: 0, inputs: {}, props: { ...spec(e.kind).props, ...e.props }, ...(e.props?.sub && d.subs?.[e.props.sub] ? { ports: portsOf(d.subs[e.props.sub]) } : {}) })
export interface Way { in: string; /** Not there if nothing it gives fits the wire: then it hangs on it. */ out?: string }

/** How a block goes with a wire of this type: into it, onto it, or not at all. */
export function way(e: Entry, type: string, d: Doc): Way | null {
  if (isStructure(e) || isLocal(e) || e.kind === 'decor' || spec(e.kind).panel === 'control') return null
  const n = block(e, d), own = (p: Port) => (p.type === 'rep' ? n.props.rep ?? 'dbl' : p.type === 'given' ? n.props.type ?? '' : p.type)
  const fits = (w: string) => takes(w, type) || (w === 'N' && leaf(type) === 'cdb' && bothWays.has(n.kind))
  const ins = inputs(n).filter((p) => { const w = own(p); return fits(w) && !(isLink(type) && ['T', 'any'].includes(w)) })
  // "x" is what a function is of; the others only say how.
  ins.sort((a, b) => +(b.name === 'x') - +(a.name === 'x'))
  if (!ins.length || (e.kind === 'cluster_to_array' && !parts(type).every((p) => alike(p.type, parts(type)[0].type)))) return null
  // Into the wire goes only what works on the value itself: not a block that has it as a pin number, a
  // place or a setting beside something else.
  const all = inputs(n), about = isLink(type) || !!heldBy(type) || leaf(type) === 'variant' || n.kind === 'select' || (!all.some((p) => ['board', 'serial', 'task', 'img'].includes(own(p))) && all.every((p) => 'default' in p || fits(own(p))))
  if (about) for (const i of ins) for (const o of outputs(n)) { const g = gives(own(o), own(i), type); if (g && alike(g, type)) return { in: i.name, out: o.name } }
  return { in: ins[0].name }
}

/** Those that go into the wire, and those that only take from it. */
export function suiting(list: Entry[], type: string, d: Doc) {
  const into: Entry[] = [], onto: Entry[] = []
  for (const e of list) { const w = way(e, type, d); if (w) (w.out ? into : onto).push(e) }
  return { into, onto }
}

const gap = 20
const passes = (line: [number, number][], p: { x: number; y: number }) => line.slice(1).some((t, k) => {
  const f = line[k], out = (v: number, a: number, b: number) => Math.max(Math.min(a, b) - v, 0, v - Math.max(a, b))
  return Math.hypot(out(p.x, f[0], t[0]), out(p.y, f[1], t[1])) < 6
})
/** Puts a block into a wire, or onto it, near a point. What is after it moves along if there is no room.
 *  `set` says how it is wired, and that it is for this one branch only. */
export function insert(doc: Doc, wire: string, e: Entry, p: { x: number; y: number }, type: string, set?: Way): [Doc, string] | null {
  const one = doc.wires.find((q) => q.id === wire), how = set ?? way(e, type, doc)
  // Where branches still run as one, the block goes before all of them.
  const near = (q: Wire) => { const t = E.wireEnds(doc, q); return t && passes(route(t[0], t[1], q.bend), p) }
  const all = one ? doc.wires.filter((q) => q === one || (q.from.node === one.from.node && q.from.port === one.from.port && !set && same(home(q), home(one)) && near(q))) : []
  const x1 = (q: Wire) => E.wireEnds(doc, q)?.[1].x ?? Infinity
  const w = all.reduce<Wire | undefined>((a, q) => (!a || x1(q) < x1(a) ? q : a), undefined), ends = w && E.wireEnds(doc, w)
  if (!w || !ends || !how) return null
  let [next, n] = E.add(doc, e.kind, p.x, p.y, { props: e.props })
  const s = size(n)
  let [a, b] = ends
  const short = Math.ceil((s.w + 2 * gap - (b.x - a.x)) / E.gridStep) * E.gridStep
  if (how.out && b.x > a.x && short > 0) {
    next = room(next, w, b, short, n.id)
    ;[a, b] = E.wireEnds(next, next.wires.find((q) => q.id === w.id)!)!
  }
  const [, end] = E.wireEnds(next, next.wires.find((q) => q.id === one!.id)!)!, line = route(a, end, next.wires.find((q) => q.id === one!.id)!.bend)
  const x = Math.round(how.out && b.x > a.x ? Math.max(a.x + gap, Math.min(b.x - gap - s.w, p.x - s.w / 2)) : p.x - s.w / 2)
  // On the level part of the wire there, with its input at that height.
  const levels = line.slice(1).map((q, k) => [line[k], q]).filter(([f, t]) => f[1] === t[1] && Math.min(f[0], t[0]) <= x + s.w / 2 && Math.max(f[0], t[0]) >= x + s.w / 2).map(([f]) => f[1])
  const level = levels.sort((f, t) => Math.abs(f - p.y) - Math.abs(t - p.y))[0] ?? p.y
  const at = home(w), blank: Node = { ...n, ...at, x, y: 0 }
  const pin = terms(blank).find((t) => t.dir === 'in' && t.port === how.in)!.y
  const others = next.nodes.filter((q) => q.id !== n.id && q.kind !== 'decor' && same(home(q), at))
  const clear = (y: number) => others.every((q) => { const o = size(q); return x + s.w + 6 < q.x || q.x + o.w + 6 < x || y + s.h + 6 < q.y || q.y + o.h + 6 < y })
  let y = Math.round(level - pin + (how.out ? 0 : 50))
  const first = y
  for (let k = 1; !clear(y) && k < 60; k++) y = first + (how.out ? (k % 2 ? 1 : -1) * Math.ceil(k / 2) : k) * E.gridStep
  const link = (from: Wire['from'], to: Wire['to']): Wire => ({ id: E.newId('w'), ...at, from, to })
  const wires = [...next.wires.filter((q) => !how.out || !all.some((o) => o.id === q.id)), link(w.from, { node: n.id, port: how.in }), ...(how.out ? all.map((q) => link({ node: n.id, port: how.out! }, q.to)) : [])]
  return [layWires({ ...next, nodes: next.nodes.map((q) => (q.id === n.id ? { ...blank, y } : q)), wires }), n.id]
}

/** Moves what is at the right of a wire's end, and widens the structures around as far as needed. */
function room(doc: Doc, w: Wire, end: Term, by: number, but: string): Doc {
  const moving = new Set<string>(), wide = new Map<string, number>()
  let at = home(w), edge = end.x - 8
  for (;;) {
    const right = doc.nodes.filter((n) => n.id !== but && n.kind !== 'decor' && same(home(n), at) && n.x >= edge)
    right.forEach((n) => moving.add(n.id))
    const o = doc.nodes.find((n) => n.id === at.parent)
    if (!o) break
    const border = o.x + size(o).w
    if (end.node !== o.id && !wide.size && right.every((n) => n.x + size(n).w + by <= border - gap)) break
    wide.set(o.id, size(o).w + by)
    edge = border - 8
    at = home(o)
  }
  const all = E.descendants(doc, moving)
  return E.follow(doc, { ...doc, nodes: doc.nodes.map((n) => ({ ...n, ...(all.has(n.id) ? { x: n.x + by } : {}), ...(wide.has(n.id) ? { w: wide.get(n.id) } : {}) })) })
}
