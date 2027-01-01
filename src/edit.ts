// Changes to a program. Each takes a program and gives a new one.
import { byName, chosen, firstNames, isCluster, parts } from './clusters'
import { sizeOf } from './faces'
import { isIcon } from './icon'
import { settle as onPage } from './pages'
import { portsOf, pruned, refresh } from './subvi'
import { isCoded, isLocal, type Diagram, type Doc, type End, type Node, type Part, type Props, type Term, type Tunnel, type Wire, bendsOf, frames, hasFrames, home, isLoop, isStructure, route, rowed, same, size, spec, terms, tunnelLow, tunnelY } from './model'

let last = 0
export function newId(prefix: string) {
  last = Math.max(last + 1, Date.now() % 1e9)
  return prefix + last.toString(36)
}

export const gridStep = 10
/** How far to move so that an edge now at `at` ends on the grid. */
export const toGrid = (at: number, by: number) => Math.round((at + by) / gridStep) * gridStep - at

/** Where a block's wire line is, from its top: what goes on the grid, so that
 *  blocks of different heights stand in line. Structures go by their edge. */
export const lineOf = (n: Node) => (isStructure(n) ? 0 : isCoded(n) || rowed(n) ? 0 : size(n).h / 2)
/** How much further to move so that a wire to something that stays is straight; 0 if none nearly is. */
export function pull(d: Doc, moving: Set<string>, near = 6): number {
  let best = 0, far = near + 0.01
  for (const w of d.wires) {
    const a = moving.has(w.from.node), b = moving.has(w.to.node)
    if (a === b) continue
    const e = wireEnds(d, w)
    if (!e || e[1].x <= e[0].x) continue
    const by = (e[1].y - e[0].y) * (a ? 1 : -1)
    if (Math.abs(by) < far) { far = Math.abs(by); best = by }
  }
  return best
}

/** Where decorations are, as they are on no diagram. */
export const offDiagram = '#panel'
const clone = (d: Doc): Doc => ({ ...d, nodes: d.nodes.map((n) => ({ ...n, tunnels: n.tunnels?.map((t) => ({ ...t })) })), wires: [...d.wires] })
const find = (d: Doc, id: string | null) => d.nodes.find((n) => n.id === id)

/** The structures a diagram is in, outermost first. */
function path(d: Doc, at: Diagram): Diagram[] {
  const out: Diagram[] = []
  for (let q = at; q.parent; ) {
    out.unshift(q)
    const n = find(d, q.parent)
    if (!n) break
    q = home(n)
  }
  return out
}
export function descendants(d: Doc, ids: Set<string>): Set<string> {
  const all = new Set(ids)
  for (let n = -1; n !== all.size; ) {
    n = all.size
    for (const q of d.nodes) if (q.parent && all.has(q.parent)) all.add(q.id)
  }
  return all
}

const isArray = (t?: string) => !!t?.startsWith('[')
const free = (n: Node, y: number) => {
  const taken = (v: number) => (n.tunnels ?? []).some((t) => v > t.y - 13 && v < t.y + tunnelLow(t) + 13)
  const h = size(n).h
  y = Math.max(16, Math.min(h - 16, y))
  for (let k = 0; k < 40; k++) for (const v of [y + k * 14, y - k * 14]) if (v >= 16 && v <= h - 16 && !taken(v)) return v
  return y
}

function link(d: Doc, at: Diagram, from: End, to: End) {
  const frame = (e: End) => (isStructure(find(d, e.node)!) && at.parent === e.node ? at.frame : -1)
  // An input takes one wire; a case's output tunnel takes one in each frame.
  d.wires = d.wires.filter((w) => !(w.to.node === to.node && w.to.port === to.port && (frame(to) < 0 || w.frame === at.frame)))
  d.wires.push({ id: newId('w'), ...at, from: { node: from.node, port: from.port }, to: { node: to.node, port: to.port } })
}

/** Wires an output to an input, making a tunnel at each border between them. */
export function connect(doc: Doc, from: Term, to: Term, type?: string): Doc {
  const d = clone(doc)
  const up = path(d, from.at)
  const down = path(d, to.at)
  let common = 0
  while (common < up.length && common < down.length && same(up[common], down[common])) common++
  // A block that goes by names takes them from the first cluster it gets.
  const into = d.nodes.find((n) => n.id === to.node)
  if (into && byName(into.kind) && to.port === 'cluster' && isCluster(type) && !chosen(into).some(Boolean)) into.props = { ...into.props, names: firstNames(into.kind, type) }
  let cur: End = from
  let at = from.at
  let y = from.y
  const reuse = (n: Node, kind: Tunnel['kind']) => n.tunnels?.find((t) => t.kind === kind && d.wires.some((w) => same(home(w), at) && w.from.node === cur.node && w.from.port === cur.port && w.to.node === n.id && w.to.port === `${t.id}:a`))
  const tunnel = (n: Node, kind: 'in' | 'out') => {
    let t = reuse(n, kind)
    if (!t) {
      // As in LabVIEW: a For loop indexes unless told otherwise.
      t = { id: newId('t'), kind, y: free(n, y - n.y), index: n.kind === 'for' && (kind === 'out' || isArray(type)), ...(n.kind === 'event' && kind === 'out' ? { default: true } : {}) }
      n.tunnels = [...(n.tunnels ?? []), t]
    }
    if (t.index) type = kind === 'in' ? type?.slice(1, -1) : type && `[${type}]`
    link(d, at, cur, { node: n.id, port: `${t.id}:a` })
    cur = { node: n.id, port: `${t.id}:b` }
  }
  for (let k = up.length - 1; k >= common; k--) {
    const n = find(d, up[k].parent)!
    tunnel(n, 'out')
    at = home(n)
  }
  y = to.y
  for (let k = common; k < down.length; k++) {
    const n = find(d, down[k].parent)!
    tunnel(n, 'in')
    at = down[k]
  }
  link(d, at, cur, to)
  return tidy(d)
}

/** Drops wires with a missing end and tunnels nobody uses. */
export function tidy(doc: Doc): Doc {
  const d = clone(doc)
  for (;;) {
    const ok = new Map<string, { term: Term; n: Node }>()
    for (const n of d.nodes) for (let f = 0; f < frames(n).length; f++) for (const term of terms(n, f)) ok.set(`${n.id}|${term.port}|${term.at.parent}|${term.at.frame}`, { term, n })
    const good = (e: End, w: Wire) => ok.has(`${e.node}|${e.port}|${w.parent}|${w.frame}`)
    d.wires = d.wires.filter((w) => good(w.from, w) && good(w.to, w))
    let changed = false
    for (const n of d.nodes) {
      const used = n.tunnels?.filter((t) => t.kind === 'shift' || d.wires.some((w) => [w.from, w.to].some((e) => e.node === n.id && e.port.startsWith(`${t.id}:`))))
      if (used && used.length !== n.tunnels!.length) {
        n.tunnels = used
        changed = true
      }
    }
    if (!changed) return d
  }
}

/** What a selected tunnel goes by among the selected things. */
export const tunnelKey = (node: string, tunnel: string) => `${node}>${tunnel}`
const tunnelsOf = (ids: Set<string>) => [...ids].filter((k) => k.includes('>')).map((k) => k.split('>') as [string, string])

export function remove(doc: Doc, ids: Set<string>): Doc {
  for (const [n, t] of tunnelsOf(ids)) doc = changeTunnel(doc, n, t, null)
  const gone = descendants(doc, ids)
  const d = tidy({ ...doc, nodes: doc.nodes.filter((n) => !gone.has(n.id)), wires: doc.wires.filter((w) => !ids.has(w.id) && !gone.has(w.from.node) && !gone.has(w.to.node)) })
  // The loose end of a wire goes with its wire.
  return { ...d, nodes: d.nodes.filter((n) => n.kind !== 'wire_end' || d.wires.some((w) => w.to.node === n.id)) }
}

/** The innermost visible structure around a rectangle's middle. */
export function placeAt(d: Doc, x: number, y: number, not: Set<string> = new Set()): Diagram {
  let best: Node | undefined
  for (const n of d.nodes) {
    if (!isStructure(n) || not.has(n.id) || !visible(d, n)) continue
    const { w, h } = size(n)
    if (x > n.x && x < n.x + w && y > n.y && y < n.y + h && (!best || path(d, home(n)).length >= path(d, home(best)).length)) best = n
  }
  return best ? { parent: best.id, frame: hasFrames(best) ? best.show ?? 0 : 0 } : { parent: null, frame: 0 }
}
export function visible(d: Doc, n: Node | Wire): boolean {
  for (let q: Diagram = home(n); q.parent; ) {
    const s = find(d, q.parent)
    if (!s || (hasFrames(s) && (s.show ?? 0) !== q.frame)) return false
    q = home(s)
  }
  return true
}

/** Gives a block a new size; what stands right of it or below it in the same diagram makes room, and the structures around it grow. */
export function resize(doc: Doc, id: string, w: number, h: number): Doc {
  const d = clone(doc), n = d.nodes.find((q) => q.id === id)
  if (!n) return doc
  const old = size(n), dw = Math.max(0, w - old.w), dh = Math.max(0, h - old.h), right = n.x + old.w, bottom = n.y + old.h
  const inside = (q: Node, of: Node): boolean => { for (let p = q.parent; p; p = d.nodes.find((r) => r.id === p)?.parent ?? null) if (p === of.id) return true; return false }
  for (const q of d.nodes) {
    if (q === n || q.parent !== n.parent || q.frame !== n.frame) continue
    const s = size(q), by = { x: q.x >= right - 4 && q.y < n.y + h + 10 && q.y + s.h > n.y - 10 ? dw : 0, y: q.y >= bottom - 4 && q.x < n.x + w + 10 && q.x + s.w > n.x - 10 ? dh : 0 }
    if (!by.x && !by.y) continue
    for (const r of d.nodes) if (r === q || inside(r, q)) { r.x += by.x; r.y += by.y }
  }
  n.w = w; n.h = h
  // The loops and cases it is in become as much larger.
  for (let p = n.parent; p; ) {
    const box = d.nodes.find((q) => q.id === p)
    if (!box) break
    const s = size(box)
    box.w = s.w + dw; box.h = s.h + dh
    p = box.parent
  }
  return d
}

/** Puts nodes into the diagrams they now lie in, and wires them up again
 *  through new tunnels where a border has come between. */
export function settle(doc: Doc, ids: Set<string>): Doc {
  let d = clone(doc)
  const inside = descendants(d, ids)
  const moved = d.nodes.filter((n) => {
    if (!ids.has(n.id) || n.kind === 'decor' || (n.parent && inside.has(n.parent))) return false
    const { w, h } = size(n)
    const at = placeAt(d, n.x + w / 2, n.y + h / 2, inside)
    if (same(at, home(n))) return false
    n.parent = at.parent
    n.frame = at.frame
    return true
  })
  if (!moved.length) return doc
  const set = new Set(moved.map((n) => n.id))
  // Wires between two nodes that moved together go with them.
  for (const [k, w] of d.wires.entries()) {
    const a = moved.find((n) => n.id === w.from.node), b = moved.find((n) => n.id === w.to.node)
    if (a && b && same(home(a), home(b)) && !(w.parent === a.id || w.parent === b.id)) d.wires[k] = { ...w, ...home(a) }
  }
  const tunnelOf = (e: End, kind: 'in' | 'out') => find(d, e.node)?.tunnels?.find((t) => t.kind === kind && !t.index && e.port.startsWith(`${t.id}:`))
  const start = (w: Wire): Wire => {
    const t = tunnelOf(w.from, 'in')
    const before = t && d.wires.find((q) => q.to.node === w.from.node && q.to.port === `${t.id}:a`)
    return before ? start(before) : w
  }
  const ends = (w: Wire): Wire[] => {
    const t = tunnelOf(w.to, 'out')
    const after = t && !hasFrames(find(d, w.to.node)!) ? d.wires.filter((q) => q.from.node === w.to.node && q.from.port === `${t.id}:b`) : []
    return after.length ? after.flatMap(ends) : [w]
  }
  const redo: [Wire, Wire][] = []
  const old = new Set<string>()
  for (const w of d.wires) {
    const own = (e: End) => set.has(e.node) && w.parent !== e.node
    const a = own(w.from) && !same(home(w), home(find(d, w.from.node)!))
    const b = own(w.to) && !same(home(w), home(find(d, w.to.node)!))
    if (!a && !b) continue
    old.add(w.id)
    if (b) redo.push([start(w), w])
    else for (const e of ends(w)) {
      old.add(e.id)
      redo.push([w, e])
    }
  }
  d.wires = d.wires.filter((w) => !old.has(w.id))
  const term = (e: End, w: Wire, dir: 'in' | 'out') => {
    const n = find(d, e.node)!
    const own = w.parent === n.id
    return terms(n, own ? w.frame : undefined).find((t) => t.port === e.port && t.dir === dir && (own || t.at.parent !== n.id))
  }
  for (const [a, b] of redo) {
    const from = term(a.from, a, 'out'), to = term(b.to, b, 'in')
    if (from && to) d = connect(d, from, to)
  }
  // Tunnels the old way went through, and nothing else does, go too.
  for (;;) {
    const sides = (q: Doc, n: string, t: string) => [q.wires.some((w) => w.to.node === n && w.to.port === `${t}:a`), q.wires.some((w) => w.from.node === n && w.from.port === `${t}:b`)]
    const spent = d.wires.filter((w) => [w.from, w.to].some((e) => {
      const [t, side] = e.port.split(':')
      if (side !== 'a' && side !== 'b') return false
      const before = sides(doc, e.node, t), now = sides(d, e.node, t)
      return before[0] && before[1] && !(now[0] && now[1])
    }))
    if (!spent.length) return tidy(d)
    d.wires = d.wires.filter((w) => !spent.includes(w))
  }
}

/** Local variables are called what they stand for is called. */
export function named(d: Doc): Doc {
  if (!d.nodes.some(isLocal)) return d
  const name = new Map(d.nodes.filter((n) => spec(n.kind).panel).map((n) => [n.id, n.label])), now = (n: Node) => name.get(n.props.of) ?? ''
  return d.nodes.some((n) => isLocal(n) && n.label !== now(n)) ? { ...d, nodes: d.nodes.map((n) => (isLocal(n) && n.label !== now(n) ? { ...n, label: now(n) } : n)) } : d
}
/** A local variable below the terminal of what it stands for. */
export function addLocal(d: Doc, id: string, kind: 'local_read' | 'local_write' | 'prop_get' | 'prop_set', more: Props = {}): [Doc, Node] {
  const of = d.nodes.find((n) => n.id === id)!, [next, n] = add(d, kind, of.x, of.y + 50, { label: of.label, props: { of: id, ...more } })
  return [next, n]
}
export function add(doc: Doc, kind: string, x: number, y: number, more: Partial<Node> = {}): [Doc, Node] {
  const s = spec(kind)
  const n: Node = { id: newId('n'), kind, x: Math.round(x), y: Math.round(y), label: '', frame: 0, parent: null, inputs: {}, ...more, props: { ...structuredClone(s.props ?? {}), ...more.props } }
  if (isCoded(n) && !n.w) Object.assign(n, size(n))
  if (kind === 'subvi' && doc.subs?.[n.props.sub]) n.ports = portsOf(doc.subs[n.props.sub])
  Object.assign(n, kind === 'decor' ? { parent: offDiagram } : placeAt(doc, n.x + size(n).w / 2, n.y + size(n).h / 2))
  if ((s.panel || s.group === 'Sub-VIs') && !n.label) n.label = freshLabel(doc, n)
  // It wears what all the others wear.
  if (s.panel && n.props.skin === undefined) {
    const worn = new Set(doc.nodes.filter((q) => q.panel).map((q) => q.props.skin ?? ''))
    if (worn.size === 1 && !worn.has('')) n.props.skin = [...worn][0]
  }
  if (s.panel && !n.panel) n.panel = panelSpot(doc, n)
  return [{ ...doc, nodes: [...doc.nodes, n] }, n]
}
export function freshLabel(d: Doc, n: Node) {
  const own = ({ stamp: 'Time', stamped: 'Time', hands: 'Clock', colour: 'Colour', swatch: 'Colour', enum: 'Choice', pages: 'Tab Control', pathshown: 'Path', table: 'Table', lights: 'LEDs', columns: 'Bars', lines: 'List' } as Record<string, string>)[n.props.style]
  const base = own ?? ({ wire_in: 'Input', wire_out: 'Output', img_view: 'Image', num_control: 'Numeric', bool_control: String(n.props.style).startsWith('stop') ? 'Stop' : 'Boolean', str_control: ['path', 'folder'].includes(n.props.style) ? (n.props.style === 'path' ? 'File' : 'Folder') : 'String', num_indicator: 'Numeric', bool_indicator: 'LED', decor: 'Decoration', str_indicator: 'String', array_indicator: 'Array', array_control: 'Array', cluster_control: 'Cluster', cluster_indicator: 'Cluster', chart: 'Waveform Chart', graph: 'Waveform Graph', xy_graph: n.props.view === 'polar' ? 'Polar Graph' : 'XY Graph', intensity_graph: ({ contour: 'Contour Graph', surface: '3D Surface', waterfall: 'Waterfall' } as Props)[n.props.view] ?? 'Intensity Graph', stat_graph: ({ box: 'Box Plot', violin: 'Violin Plot', columns: 'Column Chart', rows: 'Bar Chart', radar: 'Radar Chart', pie: 'Pie Chart', donut: 'Ring Chart' } as Props)[n.props.view] ?? 'Histogram' } as Props)[n.kind]
  const used = new Set(d.nodes.map((q) => q.label))
  if (!used.has(base)) return base
  let k = 2
  while (used.has(`${base} ${k}`)) k++
  return `${base} ${k}`
}
export function panelSize(n: Node): { w: number; h: number } {
  if (n.kind === 'chart' || n.kind.endsWith('graph')) return { w: 420, h: 240 }
  if (n.kind === 'img_view') return { w: 420, h: 340 }
  if (n.kind === 'any_indicator') return { w: 200, h: 130 }
  if (n.kind === 'array_control') return { w: 130, h: 170 }
  if (n.kind.startsWith('cluster_')) return { w: 230, h: 40 + 34 * Math.max(3, parts(n.props.type).length) }
  const shape = sizeOf(n.kind, n.props.style ?? 'shown')
  if (shape) return { w: shape.w, h: shape.h }
  return { w: 120, h: 64 }
}
/** The first free place on the front panel. */
export function panelSpot(d: Doc, n: Node) {
  const { w, h } = panelSize(n)
  const taken = d.nodes.flatMap((q) => (q.panel ? [q.panel] : []))
  for (let y = 20; ; y += 20)
    for (let x = 20; x + w <= 660; x += 20) if (!taken.some((r) => x < r.x + r.w + 10 && x + w + 10 > r.x && y < r.y + r.h + 10 && y + h + 10 > r.y)) return { x, y, w, h }
}

/** Put on the front panel: its terminal goes below all there is on the diagram. */
export function addOnPanel(doc: Doc, kind: string, props: Props | undefined, x?: number, y?: number): [Doc, Node] {
  const top = doc.nodes.filter((n) => !n.parent)
  const under = top.length ? Math.max(...top.map((n) => n.y + size(n).h)) + 40 : 60, left = top.length ? Math.min(...top.map((n) => n.x)) : 40
  const [d, n] = add(doc, kind, left, under, { props })
  if (x === undefined || y === undefined) return [d, n]
  // Put down on a Tab Control it lives on the page in front.
  const nodes = onPage(d.nodes.map((q) => (q.id === n.id ? { ...n, panel: { ...n.panel!, x, y } } : q)), new Set([n.id]))
  return [{ ...d, nodes }, nodes.find((q) => q.id === n.id)!]
}

/** Moves nodes on the diagram, with what is in them; they may enter or leave a structure. */
export function nudge(doc: Doc, ids: Set<string>, dx: number, dy: number): Doc {
  for (const [id, t] of tunnelsOf(ids)) { const q = doc.nodes.find((n) => n.id === id)?.tunnels?.find((q) => q.id === t); if (q && dy) doc = slideTunnel(doc, id, t, q.y + dy) }
  const own = new Set(doc.nodes.filter((n) => ids.has(n.id)).map((n) => n.id))
  if (!own.size) return doc
  const all = descendants(doc, own)
  return settle(follow(doc, { ...doc, nodes: doc.nodes.map((n) => (all.has(n.id) ? { ...n, x: n.x + dx, y: n.y + dy } : n)) }), own)
}
/** The same on the front panel, where nothing goes past the top left corner. */
export function nudgePanel(doc: Doc, ids: Set<string>, dx: number, dy: number): Doc {
  const own = doc.nodes.filter((n) => ids.has(n.id) && n.panel)
  if (!own.length) return doc
  dx = Math.max(dx, -Math.min(...own.map((n) => n.panel!.x)))
  dy = Math.max(dy, -Math.min(...own.map((n) => n.panel!.y)))
  return { ...doc, nodes: doc.nodes.map((n) => (own.includes(n) ? { ...n, panel: { ...n.panel!, x: n.panel!.x + dx, y: n.panel!.y + dy } } : n)) }
}

/** A structure drawn around nodes takes them in. */
export function addStructure(doc: Doc, kind: string, r: { x: number; y: number; w: number; h: number }): [Doc, Node] {
  const [d, n] = add(doc, kind, r.x, r.y, { w: Math.max(120, Math.round(r.w)), h: Math.max(90, Math.round(r.h)), tunnels: [], show: kind === 'case' ? 1 : undefined })
  const { w, h } = size(n)
  const taken = new Set(doc.nodes.filter((q) => same(home(q), home(n)) && q.x > n.x && q.y > n.y && q.x + size(q).w < n.x + w && q.y + size(q).h < n.y + h).map((q) => q.id))
  return [settle(d, taken), n]
}

export const change = (d: Doc, id: string, f: Partial<Node> | ((n: Node) => Partial<Node>)): Doc => ({ ...d, nodes: d.nodes.map((n) => (n.id === id ? { ...n, ...(typeof f === 'function' ? f(n) : f) } : n)) })
export const setProps = (d: Doc, id: string, p: Props) => change(d, id, (n) => ({ props: { ...n.props, ...p } }))

/** One more input or output of a block with a text of its own. */
export function addName(d: Doc, id: string, side: 'ins' | 'outs'): Doc {
  return change(d, id, (n) => {
    const all: string[] = n.props[side] ?? [], taken = new Set([...n.props.ins ?? [], ...n.props.outs ?? []])
    const name = (side === 'ins' ? [...'xabcdefgh'] : [...'yzuvw']).find((q) => !taken.has(q)) ?? `${side === 'ins' ? 'x' : 'y'}${all.length + 1}`
    const from = all.length
    return { props: { ...n.props, [side]: [...all, name], ...(side === 'outs' && n.props.types ? { types: [...n.props.types.slice(0, from), 'dbl'] } : {}) } }
  })
}
/** Takes one away; the wires of those after it move up. */
export function dropName(d: Doc, id: string, side: 'ins' | 'outs', k: number): Doc {
  const end = side === 'ins' ? 'to' : 'from', word = side === 'ins' ? 'in' : 'out'
  const row = (w: Wire) => (w[end].node === id && w[end].port.startsWith(`${word} `) ? +w[end].port.slice(word.length + 1) : -1)
  const wires = d.wires.filter((w) => row(w) !== k).map((w) => (row(w) > k ? { ...w, [end]: { node: id, port: `${word} ${row(w) - 1}` } } : w))
  const less = (l?: string[]) => l?.filter((_, j) => j !== k)
  return tidy(change({ ...d, wires }, id, (n) => ({ props: { ...n.props, [side]: less(n.props[side]), ...(side === 'outs' && n.props.types ? { types: less(n.props.types) } : {}) } })))
}

export function addShift(d: Doc, id: string, y?: number): Doc {
  return change(d, id, (n) => ({ tunnels: [...(n.tunnels ?? []), { id: newId('s'), kind: 'shift' as const, y: free(n, y ?? 46) }] }))
}
export function changeTunnel(d: Doc, id: string, t: string, p: Partial<Tunnel> | null): Doc {
  return tidy(change(d, id, (n) => ({ tunnels: n.tunnels?.flatMap((q) => (q.id !== t ? [q] : p ? [{ ...q, ...p }] : [])) })))
}
/** A plain tunnel becomes a shift register, with its wires, and back. */
export function tunnelToShift(d: Doc, id: string, t: string): Doc {
  const q = d.nodes.find((n) => n.id === id)?.tunnels?.find((q) => q.id === t)
  if (!q || q.kind === 'shift') return d
  const names: Props = q.kind === 'in' ? { a: 'init', b: 'get' } : { a: 'put', b: 'out' }
  const turn = (e: End): End => (e.node === id && e.port.startsWith(`${t}:`) ? { ...e, port: `${t}:${names[e.port.split(':')[1]]}` } : e)
  return changeTunnel({ ...d, wires: d.wires.map((w) => ({ ...w, from: turn(w.from), to: turn(w.to) })), nodes: d.nodes.map((n) => n.id === id ? { ...n, tunnels: n.tunnels!.map((x) => (x.id === t ? { ...x, kind: 'shift' as const, index: false } : x)) } : n) }, id, t, {})
}

/** A shift register becomes a tunnel in and one out, with its wires. */
export function shiftToTunnels(d: Doc, id: string, t: string): Doc {
  const n = d.nodes.find((n) => n.id === id), q = n?.tunnels?.find((q) => q.id === t)
  if (q?.kind !== 'shift') return d
  const two = newId('t'), names: Record<string, string> = { init: `${t}:a`, get: `${t}:b`, put: `${two}:a`, out: `${two}:b` }
  const turn = (e: End): End => (e.node === id && e.port.startsWith(`${t}:`) ? { ...e, port: names[e.port.split(':')[1]] ?? e.port } : e)
  return tidy({ ...d, wires: d.wires.map((w) => ({ ...w, from: turn(w.from), to: turn(w.to) })), nodes: d.nodes.map((x) => (x.id === id ? { ...x, tunnels: x.tunnels!.flatMap((r) => (r.id === t ? [{ id: t, kind: 'in' as const, y: r.y }, { id: two, kind: 'out' as const, y: r.y }] : [r])) } : x)) })
}

/** Moves a tunnel along its border, not onto another one. */
export function slideTunnel(d: Doc, id: string, t: string, y: number): Doc {
  const n = d.nodes.find((n) => n.id === id), q = n?.tunnels?.find((q) => q.id === t)
  if (!n || !q) return d
  y = Math.round(tunnelY(n, { ...q, y }))
  const near = (p: Tunnel) => p.id !== t && (p.kind === q.kind || p.kind === 'shift' || q.kind === 'shift') && y > p.y - tunnelLow(q) - 13 && y < p.y + tunnelLow(p) + 13
  return y === q.y || n.tunnels!.some(near) || (n.kind === 'case' && q.kind === 'in' && Math.abs(y - size(n).h / 2) < 16) ? d : changeTunnel(d, id, t, { y })
}

export function addFrame(d: Doc, id: string): Doc {
  return change(d, id, (n) => {
    const list = frames(n)
    if (n.kind === 'sequence') return { props: { ...n.props, frames: [...list, ''].map((_, k) => String(k)) }, show: list.length }
    if (n.kind === 'event') return { props: { ...n.props, frames: [...list, ''] }, show: list.length }
    const nums = list.flatMap((l) => l.match(/-?\d+/g) ?? []).map(Number)
    const label = !list.includes('True') ? (list.includes('False') ? 'True' : nums.length ? String(Math.max(...nums) + 1) : `"${list.length}"`) : 'Default'
    return { props: { ...n.props, frames: [...list, label] }, show: list.length }
  })
}
export function removeFrame(d: Doc, id: string, f: number): Doc {
  const n = d.nodes.find((q) => q.id === id)!
  if (frames(n).length < 2) return d
  const gone = descendants(d, new Set(d.nodes.filter((q) => q.parent === id && q.frame === f).map((q) => q.id)))
  const shift = <T extends Diagram>(q: T): T => (q.parent === id && q.frame > f ? { ...q, frame: q.frame - 1 } : q)
  // An event frame's own terminals are named after its number.
  const port = (w: Wire): Wire => {
    const m = n.kind === 'event' && w.from.node === id && w.from.port.match(/^([a-z]+):(\d+)$/)
    return m && +m[2] > f ? { ...w, from: { node: id, port: `${m[1]}:${+m[2] - 1}` } } : w
  }
  return tidy({
    ...d,
    nodes: d.nodes.filter((q) => !gone.has(q.id)).map(shift).map((q) => (q.id === id ? { ...q, props: { ...q.props, frames: frames(q).filter((_, k) => k !== f).map((l, k) => (q.kind === 'sequence' ? String(k) : l)) }, show: Math.max(0, f - 1) } : q)),
    wires: d.wires.filter((w) => !(w.parent === id && w.frame === f) && !(w.parent && gone.has(w.parent))).map(shift).map(port),
  })
}

export function duplicate(d: Doc, ids: Set<string>, by = 20): [Doc, Set<string>] {
  const all = descendants(d, ids)
  const name = new Map([...all].map((id) => [id, newId('n')]))
  const nodes = d.nodes.filter((n) => all.has(n.id)).map((n) => ({ ...structuredClone(n), id: name.get(n.id)!, parent: n.parent && (name.get(n.parent) ?? n.parent), x: n.x + by, y: n.y + by, panel: undefined as Node['panel'] }))
  let out: Doc = { ...d, nodes: [...d.nodes] }
  for (const n of nodes) {
    // An event structure listens to the copies of the controls it is copied with.
    if (n.kind === 'event') n.props.frames = n.props.frames.map((l: string) => l.replace(/([a-z_]+):([^,]+)/g, (all, what, c) => (what === 'user' ? all : `${what}:${name.get(c.trim()) ?? c}`)))
    if (spec(n.kind).panel) {
      n.label = freshLabel(out, n)
      n.panel = panelSpot(out, n)
    }
    out.nodes.push(n)
  }
  const wires = d.wires.filter((w) => all.has(w.from.node) && all.has(w.to.node)).map((w) => ({ ...w, id: newId('w'), bend: w.bend?.map((v) => v + by), parent: w.parent && (name.get(w.parent) ?? w.parent), from: { ...w.from, node: name.get(w.from.node)! }, to: { ...w.to, node: name.get(w.to.node)! } }))
  out = tidy({ ...out, wires: [...out.wires, ...wires] })
  return [out, new Set([...ids].flatMap((id) => name.get(id) ?? []))]
}

/** The two terminals of a wire. */
export function wireEnds(d: Doc, w: Wire): [Term, Term] | null {
  const at = (e: End, dir: 'in' | 'out') => {
    const n = find(d, e.node)
    const own = w.parent === e.node
    return n && terms(n, own ? w.frame : undefined).find((t) => t.port === e.port && t.dir === dir && (own || t.at.parent !== n.id))
  }
  const a = at(w.from, 'out'), b = at(w.to, 'in')
  return a && b ? [a, b] : null
}
const near = 4
/** Leaves out turns that no longer turn. */
function straighten(a: Term, b: Term, bend: number[]): number[] {
  const v = [...bend]
  for (let again = true; again; ) {
    again = false
    for (let k = 1; k < v.length && !again; k += 2) {
      const before = k > 1 ? v[k - 2] : a.y, after = k + 2 < v.length ? v[k + 2] : b.y
      if (Math.abs(v[k] - before) < near) v.splice(k - 1, 2)
      else if (Math.abs(v[k] - after) < near || Math.abs(v[k - 1] - v[k + 1]) < near) v.splice(k, 2)
      else continue
      again = true
    }
  }
  return v
}
/** Moves part `k` of a wire by `by`, with the parts of its branches that lie
 *  on it. An end part moves too: a short piece then joins it to its node. */
export function movePart(d: Doc, id: string, k: number, by: number): Doc {
  const w0 = d.wires.find((w) => w.id === id), e0 = w0 && wireEnds(d, w0)
  if (!w0 || !e0) return d
  const line = (w: Wire, e: [Term, Term], i: number) => {
    const p = route(e[0], e[1], w.bend), x = i % 2
    const s = [p[i][x], p[i + 1][x]].sort((m, n) => m - n)
    return { at: p[i][1 - x], from: s[0], to: s[1], parts: p.length - 1 }
  }
  const own = line(w0, e0, k)
  let to = own.at + by
  // It catches on the ends' own height, so that a wire is easily made straight.
  if (k % 2 === 0) for (const t of e0) if (Math.abs(t.y - to) < near) to = t.y
  return { ...d, wires: d.wires.map((w) => {
    if (w.from.node !== w0.from.node || w.from.port !== w0.from.port || !same(home(w), home(w0))) return w
    const e = wireEnds(d, w)
    if (!e) return w
    const parts = line(w, e, 0).parts
    let i = w.id === id ? k : -1
    for (let q = k % 2; i < 0 && q < parts; q += 2) {
      const l = line(w, e, q)
      if (Math.abs(l.at - own.at) < 1 && Math.min(l.to, own.to) - Math.max(l.from, own.from) > 1) i = q
    }
    if (i < 0) return w
    const v = [...bendsOf(e[0], e[1], w.bend)]
    if (parts === 1) v.push(e[0].x + 10, to, e[1].x - 10)
    else if (i === 0) v.unshift(e[0].x + 10, to)
    else if (i === parts - 1) v.push(to, e[1].x - 10)
    // A single turn stays between the two ends.
    else v[i - 1] = parts === 3 ? Math.max(e[0].x + 6, Math.min(e[1].x - 6, to)) : to
    return { ...w, auto: undefined, bend: straighten(e[0], e[1], v) }
  }) }
}
/** After nodes have moved: a wire's own bends go along with its ends. */
export function follow(was: Doc, now: Doc): Doc {
  if (!was.wires.some((w) => w.bend)) return now
  return { ...now, wires: now.wires.map((w) => {
    const w0 = was.wires.find((q) => q.id === w.id)
    if (!w0?.bend) return w
    const a = wireEnds(was, w0), b = wireEnds(now, w)
    if (!a || !b) return w
    const [p, q] = [0, 1].map((k) => ({ x: b[k].x - a[k].x, y: b[k].y - a[k].y }))
    if (p.x === q.x && p.y === q.y) return { ...w, bend: w0.bend.map((v, k) => v + (k % 2 ? p.y : p.x)) }
    if (w0.bend.length < 3) return { ...w, bend: w0.bend }
    return { ...w, bend: w0.bend.map((v, k) => v + (k === 0 ? p.x : k === w0.bend!.length - 1 ? q.x : 0)) }
  }) }
}
export const cleanWire = (d: Doc, id: string): Doc => ({ ...d, wires: d.wires.map((w) => (w.id === id ? { ...w, bend: undefined, auto: undefined } : w)) })

export const hasLoop = (d: Doc, at: Diagram) => path(d, at).some((q) => isLoop(find(d, q.parent)!))

export function write(d: Doc): string {
  return JSON.stringify({ format: 'vicraft', version: 1, ...pruned(d) }, null, 1)
}
export function read(text: string): Doc {
  const v = JSON.parse(text)
  if (!['vicraft', 'klab'].includes(v?.format) || !Array.isArray(v.nodes) || !Array.isArray(v.wires)) throw new Error('This is not a VIcraft program.')
  if (v.version > 1) throw new Error('This program was made by a newer VIcraft.')
  const part = (p: any): Part => ({ name: p.name ?? 'Untitled', wires: p.wires, ...(isIcon(p.icon) ? { icon: p.icon } : {}), nodes: p.nodes.map((n: Partial<Node>) => ({ parent: null, frame: 0, label: '', props: {}, inputs: {}, ...n })) })
  if (!v.subs) return named(part(v))
  return named(refresh({ ...part(v), subs: Object.fromEntries(Object.entries(v.subs).map(([k, p]) => [k, part(p)])) }))
}

/** A tunnel at nearly the height of what it is wired to goes there. */
export function straightTunnel(d: Doc, id: string, t: string): Doc {
  let best = 0, far = 6.01
  for (const w of d.wires) {
    const a = w.from.node === id && w.from.port.startsWith(`${t}:`), b = w.to.node === id && w.to.port.startsWith(`${t}:`)
    const e = a !== b ? wireEnds(d, w) : null
    if (!e) continue
    const by = (e[1].y - e[0].y) * (a ? 1 : -1)
    if (Math.abs(by) < far) { far = Math.abs(by); best = by }
  }
  const n = d.nodes.find((q) => q.id === id), q = n?.tunnels?.find((q) => q.id === t)
  return best && n && q ? slideTunnel(d, id, t, tunnelY(n, q) + best) : d
}
