// Turns a control into an indicator or a constant and back, a number into a
// text, or either into any other thing of the Front Panel, where it stands.
import { blank, isCluster } from './clusters'
import * as E from './edit'
import { readComplex, realOf } from './complex'
import { type Entry, entries } from './entries'
import { insert, takes } from './insert'
import { isList } from './lists'
import { type Doc, type Node, type Props, isConst, isLocal, route, spec, wireType } from './model'

export type As = 'control' | 'indicator' | 'const'
export type Scalar = 'dbl' | 'i32' | 'cdb' | 'bool' | 'str'
const base = (kind: string) => kind.match(/^(num|bool|str|array|cluster)_(control|indicator|const)$/)?.[1]
export const asWhat = (n: Node): As | undefined => (base(n.kind) ? (n.kind.split('_')[1] as As) : undefined)
/** Of a single value; not of arrays and clusters. */
export const scalarOf = (n: Node): Scalar | undefined => (({ num: n.props.rep === 'i32' || n.props.rep === 'cdb' ? n.props.rep : 'dbl', bool: 'bool', str: 'str' }) as Record<string, Scalar>)[base(n.kind) ?? '']

/** The same value as another type, as far as it has a meaning there. */
export function valueAs(v: any, to: Scalar) {
  if (to === 'str') return v === undefined || v === null ? '' : v === true ? 'True' : v === false ? 'False' : String(v)
  if (to === 'cdb') return readComplex(typeof v === 'boolean' ? String(+v) : String(v ?? 0)) ?? '0 + 0i'
  const q = typeof v === 'string' && /[ij]\s*$/i.test(v) && readComplex(v) ? realOf(v) : v === true ? 1 : v === false ? 0 : typeof v === 'string' ? (/^\s*true\s*$/i.test(v) ? 1 : Number(v.trim().replace(',', '.')) || 0) : Number(v) || 0
  return to === 'bool' ? q !== 0 : to === 'i32' ? Math.round(q) : q
}
/** What stays when the kind changes: its look, and what it is set to. */
const kept = (p: Props, names: string[]) => Object.fromEntries(names.filter((k) => p[k] !== undefined).map((k) => [k, p[k]]))

/** Between two types, the block that turns one into the other. */
const between = (from: string, to: string) => {
  const num = (t: string) => t === 'dbl' || t === 'i32'
  const kind = from === 'cdb' && to === 'str' ? 'cpx_write' : from === 'str' && to === 'cdb' ? 'cpx_read' : num(from) && to === 'str' ? 'num_to_str' : from === 'str' && num(to) ? 'str_to_num' : from === 'bool' && num(to) ? 'bool_to_num' : undefined
  return kind && entries.find((e) => e.kind === kind)
}

/** The node as another kind in the same place. Wires that no longer have an end go; for others that carry another type a block that converts comes in between. */
function into(doc: Doc, id: string, kind: string, props: Props, types: Record<string, string>): Doc {
  const was = doc.nodes.find((n) => n.id === id)
  if (!was) return doc
  const face = spec(kind).panel
  let next: Node = { ...was, kind, props: { ...structuredClone(spec(kind).props ?? {}), ...props }, inputs: {} }
  if (!face) { const { panel: _, ...rest } = next; next = { ...rest, label: '' } }
  else {
    next.label ||= E.freshLabel(doc, next)
    const size = E.panelSize(next)
    // As large as such a thing is, but what only changes direction stays as it was.
    if (next.panel && (was.props.style !== next.props.style || base(was.kind) !== base(kind) || !base(kind))) next.panel = { ...next.panel, ...size }
  }
  // What has another height keeps its wire where it is.
  next.y = Math.round(was.y + E.lineOf(was) - E.lineOf(next))
  let d: Doc = { ...doc, nodes: doc.nodes.map((n) => (n.id === id ? next : n)) }
  // A constant has no local variables, and nothing to wait for.
  if (!face) d = E.remove(d, new Set(d.nodes.filter((n) => isLocal(n) && n.props.of === id).map((n) => n.id)))
  else if (!next.panel) d = E.named({ ...d, nodes: d.nodes.map((n) => (n.id === id ? { ...n, panel: E.panelSpot(d, n) } : n)) })
  d = E.tidy({ ...d, wires: d.wires.filter((w) => (w.from.node !== id && w.to.node !== id) || E.wireEnds(d, w)) })
  for (const w of d.wires.filter((w) => w.from.node === id || w.to.node === id)) {
    const out = w.from.node === id, to = d.nodes.find((n) => n.id === w.to.node)!
    const own = scalarOf(next) ?? (next.props.type as string | undefined), from = out ? own : types[`${w.from.node}:${w.from.port}`]
    const want = out ? wireType(to, w.to.port, 'in')?.type : own
    const wanted = want === 'rep' ? to.props.rep : want === 'N' ? 'dbl' : want
    if (!from || !wanted || takes(want === 'rep' ? wanted : want!, from)) continue
    const e = between(from, wanted), ends = E.wireEnds(d, w)
    if (!e || !ends) continue
    const line = route(ends[0], ends[1], w.bend), long = (q: number) => Math.abs(line[q + 1][0] - line[q][0]), k = line.slice(1).reduce((m, _, q) => (long(q) >= long(m) ? q : m), 0), p = { x: (line[k][0] + line[k + 1][0]) / 2, y: (line[k][1] + line[k + 1][1]) / 2 }
    const s = spec(e.kind)
    d = insert(d, w.id, e, p, from, { in: s.in[0].name, out: s.out[0].name })?.[0] ?? d
  }
  return d
}

/** A control as an indicator or a constant, and so on. */
export function turn(doc: Doc, id: string, as: As, types: Record<string, string> = {}): Doc {
  const n = doc.nodes.find((q) => q.id === id), b = n && base(n.kind)
  if (!n || !b || asWhat(n) === as) return doc
  const props: Props = kept(n.props, ['rep', ...(as === 'const' ? [] : ['skin', 'tone', 'format', 'digits', 'min', 'max', ...(b === 'num' || b === 'bool' ? ['style', 'items', 'text'] : [])])])
  if (as !== 'indicator') {
    const wire = doc.wires.find((w) => w.to.node === id), type = n.props.type ?? (wire && types[`${wire.from.node}:${wire.from.port}`])
    if (b === 'array') props.type = isList(type) ? type : '[dbl]'
    if (b === 'cluster' && isCluster(type)) props.type = type
    if (n.props.value !== undefined) props.value = n.props.value
    else if (props.type) props.value = blank(props.type)
  }
  return into(doc, id, `${b}_${as}`, props, types)
}
/** A number as a text, a Boolean as a number, and so on. */
export function retype(doc: Doc, id: string, to: Scalar, types: Record<string, string> = {}): Doc {
  const n = doc.nodes.find((q) => q.id === id), now = n && scalarOf(n)
  if (!n || !now || now === to) return doc
  const num = to === 'dbl' || to === 'i32' || to === 'cdb'
  const props: Props = { ...(num && base(n.kind) === 'num' ? n.props : kept(n.props, isConst(n) ? [] : ['skin', 'tone'])), ...(num ? { rep: to } : {}), ...(to === 'cdb' && !isConst(n) ? { style: 'numeric' } : {}), ...(n.props.value !== undefined ? { value: valueAs(n.props.value, to) } : {}) }
  return into(doc, id, `${num ? 'num' : to}_${asWhat(n)}`, props, types)
}
/** Any other control or indicator in its place, with its name. */
export function replace(doc: Doc, id: string, e: Entry, types: Record<string, string> = {}): Doc {
  const n = doc.nodes.find((q) => q.id === id)
  if (!n) return doc
  const props: Props = { ...kept(n.props, ['skin']), ...e.props }, to = scalarOf({ ...n, kind: e.kind, props })
  if (to && props.value === undefined && n.props.value !== undefined && scalarOf(n) && spec(e.kind).panel === 'control') props.value = valueAs(n.props.value, to)
  return into(doc, id, e.kind, props, types)
}
