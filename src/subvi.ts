// Sub-VIs: blocks that hold a program of their own. The programs are in the
// document's `subs`; a block names one by its `sub` property. All blocks with
// the same one change together.
import { blank, isCluster } from './clusters'
import { add, descendants, newId, tidy } from './edit'
import { isList } from './lists'
import inside from './insides.json' with { type: 'json' }
import { isLocal, isProp, type Doc, type Node, type Part, type Port, type Wire, home, isStructure, inputs, same, size, spec, wireType } from './model'

const isIn = (n: Node) => n.kind.endsWith('_control') || n.kind === 'wire_in'
const isOut = (n: Node) => n.kind.endsWith('_indicator') || n.kind === 'wire_out'

/** What ready-made blocks do, built from smaller ones; by kind of block.
 *  Labels are the block's own terminals. Written by scripts/examples.py. */
export const insides = inside as unknown as Record<string, Part>

export const partOf = (d: Part): Part => ({ name: d.name, nodes: d.nodes, wires: d.wires, ...(d.icon ? { icon: d.icon } : {}) })
/** Gives a sub-VI an icon, or takes it away; "" is the program itself. */
export function withIcon(d: Doc, key: string, icon: string | undefined, name?: string): Doc {
  const look = { icon, ...(name ? { name } : {}) }
  if (!key) return { ...d, ...look }
  return d.subs?.[key] ? refresh({ ...d, subs: { ...d.subs, [key]: { ...d.subs[key], ...look } } }) : d
}

/** The terminals a program has as a block: top to bottom as on its diagram. */
export function portsOf(p: Part): NonNullable<Node['ports']> {
  const list = (f: (n: Node) => boolean) => p.nodes.filter(f).sort((a, b) => a.y - b.y || a.x - b.x)
  const type = (n: Node) => (n.kind.startsWith('num') ? n.props.rep : n.kind.startsWith('bool') ? 'bool' : n.kind.startsWith('str') ? 'str' : n.props.type ?? 'any')
  return {
    title: p.name, ...(p.icon ? { icon: p.icon } : {}),
    in: list(isIn).map((n): Port => ({ name: n.id, label: n.label || spec(n.kind).title, type: type(n), ...(n.kind === 'wire_in' || n.kind === 'array_control' ? {} : { default: n.props.value }) })),
    out: list(isOut).map((n): Port => ({ name: n.id, label: n.label || spec(n.kind).title, type: type(n) })),
  }
}

/** After a sub-VI has changed: its blocks everywhere get its terminals, and
 *  wires to terminals that are gone go. */
export function refresh(d: Doc): Doc {
  const subs = d.subs ?? {}
  const own = (nodes: Node[]) => nodes.map((n) => (n.kind === 'subvi' && subs[n.props.sub] ? { ...n, ports: portsOf(subs[n.props.sub]) } : n))
  const has = (nodes: Node[]) => nodes.some((n) => n.kind === 'subvi')
  const parts = Object.fromEntries(Object.entries(subs).map(([k, p]) => {
    if (!has(p.nodes)) return [k, p]
    const q = tidy({ ...p, nodes: own(p.nodes) })
    return [k, partOf({ ...p, nodes: q.nodes, wires: q.wires })]
  }))
  return has(d.nodes) || d.subs ? tidy({ ...d, nodes: own(d.nodes), subs: parts }) : d
}

/** The sub-VIs these nodes use, directly or through others. */
export function used(d: Doc, nodes: Node[] = d.nodes, found = new Set<string>()): Set<string> {
  for (const n of nodes) {
    const k = n.kind === 'subvi' && n.props.sub
    if (!k || found.has(k)) continue
    found.add(k)
    used(d, d.subs?.[k]?.nodes ?? [], found)
  }
  return found
}
/** For saving: without the sub-VIs no block uses any more. */
export function pruned(d: Doc): Doc {
  const { subs, ...rest } = d, keep = used(d)
  return keep.size ? { ...rest, subs: Object.fromEntries(Object.entries(subs ?? {}).filter(([k]) => keep.has(k))) } : rest
}

/** Takes a program in as a sub-VI, with those it uses itself. */
export function take(d: Doc, from: Doc): [Doc, string] {
  const key = newId('v'), name = new Map(Object.keys(from.subs ?? {}).map((k) => [k, newId('v')]))
  const own = (p: Part): Part => ({ ...partOf(p), nodes: p.nodes.map((n) => (n.kind === 'subvi' ? { ...n, props: { ...n.props, sub: name.get(n.props.sub) ?? n.props.sub } } : n)) })
  const subs = { ...d.subs, [key]: own(from) }
  for (const [k, p] of Object.entries(from.subs ?? {})) subs[name.get(k)!] = own(p)
  return [refresh({ ...d, subs }), key]
}

export const rename = (d: Doc, key: string, name: string): Doc => refresh({ ...d, subs: { ...d.subs, [key]: { ...d.subs![key], name } } })

/** Turns the chosen nodes into one block: every wire that comes in gets a
 *  control in the new sub-VI, every one that goes out an indicator. Controls
 *  and indicators that are themselves chosen stay on the front panel. */
export function create(doc: Doc, chosen: Set<string>, types: Record<string, string>): [Doc, string] {
  const picked = doc.nodes.filter((n) => chosen.has(n.id))
  const inner = descendants(doc, new Set(picked.map((n) => n.id)))
  const top = picked.filter((n) => !spec(n.kind).panel && !(n.parent && inner.has(n.parent)))
  if (!top.length) throw new Error('First select the blocks that are to become a sub-VI: drag a box around them, or click them with Shift held down.')
  const at = home(top[0])
  if (top.some((n) => !same(home(n), at))) throw new Error('The selected blocks must all be in the same structure.')
  const all = descendants(doc, new Set(top.map((n) => n.id)))
  const local = doc.nodes.find((n) => all.has(n.id) && isLocal(n))
  if (local) throw new Error(`The ${isProp(local) ? 'Property Node' : 'local variable'} “${local.label}” cannot go into a sub-VI: the control it stands for stays outside. Wire its value to a block instead.`)
  const stuck = doc.nodes.find((n) => all.has(n.id) && spec(n.kind).panel)
  if (stuck) throw new Error(`“${stuck.label}” is inside the selected structure. It would leave the Front Panel, so move it out of the structure first, or select only the blocks around it.`)

  const x0 = Math.min(...top.map((n) => n.x)), y0 = Math.min(...top.map((n) => n.y))
  const x1 = Math.max(...top.map((n) => n.x + size(n).w))
  const dx = 180 - x0, dy = 60 - y0
  const names = Object.values(doc.subs ?? {}).map((p) => p.name)
  let k = 1
  while (names.includes(`Sub-VI ${k}`)) k++
  const own = (w: Wire) => all.has(w.from.node) && all.has(w.to.node)
  let sub: Doc = {
    name: `Sub-VI ${k}`, subs: doc.subs,
    nodes: doc.nodes.filter((n) => all.has(n.id)).map((n) => ({ ...n, x: n.x + dx, y: n.y + dy, ...(same(home(n), at) ? { parent: null, frame: 0 } : {}) })),
    wires: doc.wires.filter(own).map((w) => ({ ...w, bend: undefined, auto: undefined, ...(same(home(w), at) ? { parent: null, frame: 0 } : {}) })),
  }
  const label = (id: string, port: string, dir: 'in' | 'out') => {
    const n = doc.nodes.find((q) => q.id === id)!
    if (spec(n.kind).panel) return n.label
    if (isStructure(n)) return dir === 'in' ? 'Input' : 'Output'
    return wireType(n, port, dir)?.label ?? port
  }
  const terminal = (dir: 'in' | 'out', type: string | undefined, text: string, value: any, x: number, y: number) => {
    const t = type ?? '[dbl]', base = ({ dbl: 'num', i32: 'num', bool: 'bool', str: 'str' } as Record<string, string>)[t]
    const kind = base ? `${base}_${dir === 'in' ? 'control' : 'indicator'}` : isCluster(t) ? `cluster_${dir === 'in' ? 'control' : 'indicator'}` : dir === 'out' && t.startsWith('[') ? 'array_indicator' : dir === 'in' ? isList(t) ? 'array_control' : 'wire_in' : 'wire_out'
    let name = text
    for (let i = 2; sub.nodes.some((n) => n.label === name); i++) name = `${text} ${i}`
    const [next, n] = add(sub, kind, x, y, { label: name, props: { ...(base === 'num' ? { rep: t } : {}), ...(kind === 'wire_in' || kind === 'array_control' ? { type: t } : kind === 'cluster_control' ? { type: t, value: blank(t) } : {}), ...(dir === 'in' && value !== undefined ? { value } : {}) } })
    Object.assign(n, { parent: null, frame: 0 })
    sub = next
    return n.id
  }
  const yOf = (id: string) => doc.nodes.find((n) => n.id === id)!
  const mid = (id: string, port: string, dir: 'in' | 'out') => {
    const n = yOf(id), q = n.tunnels?.find((t) => port.startsWith(`${t.id}:`))
    if (q) return n.y + q.y
    const list = dir === 'in' ? inputs(n) : []
    return n.y + (list.length ? (size(n).h * (list.findIndex((p) => p.name === port) + 0.5)) / list.length : size(n).h / 2)
  }
  const block = newId('n'), out: Wire[] = []
  const known = new Map<string, string>()
  let lastIn = -1e9, lastOut = -1e9
  const crossing = doc.wires.filter((w) => !own(w) && same(home(w), at) && all.has(w.from.node) !== all.has(w.to.node))
    .sort((a, b) => (all.has(a.to.node) && all.has(b.to.node) ? mid(a.to.node, a.to.port, 'in') - mid(b.to.node, b.to.port, 'in') : all.has(a.from.node) && all.has(b.from.node) ? mid(a.from.node, a.from.port, 'out') - mid(b.from.node, b.from.port, 'out') : 0))
  for (const w of crossing) {
    const key = `${w.from.node}:${w.from.port}`, enters = all.has(w.to.node)
    let id = known.get(key)
    const fresh = !id
    if (!id) {
      const y = (enters ? mid(w.to.node, w.to.port, 'in') : mid(w.from.node, w.from.port, 'out')) + dy - 13
      if (enters) lastIn = Math.max(y, lastIn + 50)
      else lastOut = Math.max(y, lastOut + 50)
      const from = doc.nodes.find((n) => n.id === w.from.node)!
      id = enters
        ? terminal('in', types[key], spec(from.kind).panel ? from.label : label(w.to.node, w.to.port, 'in'), from.props.value, 40, lastIn)
        : terminal('out', types[key], label(w.from.node, w.from.port, 'out'), undefined, x1 + dx + 90, lastOut)
      known.set(key, id)
    }
    if (enters) {
      sub = { ...sub, wires: [...sub.wires, { id: newId('w'), parent: null, frame: 0, from: { node: id, port: 'value' }, to: w.to }] }
      if (fresh) out.push({ id: newId('w'), ...at, from: w.from, to: { node: block, port: id } })
    } else {
      if (fresh) sub = { ...sub, wires: [...sub.wires, { id: newId('w'), parent: null, frame: 0, from: w.from, to: { node: id, port: 'value' } }] }
      out.push({ id: newId('w'), ...at, from: { node: block, port: id }, to: w.to })
    }
  }
  const key = newId('v')
  const part: Part = { name: sub.name, nodes: sub.nodes, wires: sub.wires }
  const node: Node = { id: block, kind: 'subvi', x: 0, y: 0, ...at, label: '', props: { sub: key }, inputs: {}, ports: portsOf(part) }
  const y1 = Math.max(...top.map((n) => n.y + size(n).h))
  // In the middle, but clear of what is wired to it, where there is room.
  const ends = out.map((w) => doc.nodes.find((n) => n.id === (w.to.node === block ? w.from.node : w.to.node))!).filter((n) => n.id !== at.parent)
  const after = Math.max(-1e9, ...ends.filter((n) => n.x < x1 && out.some((w) => w.from.node === n.id)).map((n) => n.x + size(n).w + 30))
  const before = Math.min(1e9, ...ends.filter((n) => out.some((w) => w.to.node === n.id)).map((n) => n.x - size(node).w - 30))
  const middle = (x0 + x1 - size(node).w) / 2
  node.x = Math.round(after <= before ? Math.max(after, Math.min(before, middle)) : middle)
  node.y = Math.round((y0 + y1 - size(node).h) / 2)
  return [refresh({
    ...doc, subs: { ...doc.subs, [key]: part },
    nodes: [...doc.nodes.filter((n) => !all.has(n.id)), node],
    wires: [...doc.wires.filter((w) => !all.has(w.from.node) && !all.has(w.to.node)), ...out],
  }), block]
}

/** Makes a ready-made block a sub-VI of its own, wired as it was. */
export function own(d: Doc, id: string, sub: Doc): Doc {
  let key = `own-${id}`
  while (d.subs?.[key] || sub.subs?.[key]) key += '-'
  const part = partOf(sub), p = portsOf(part)
  const to = (list: Port[], name: string) => list.find((q) => q.label === name)?.name ?? name
  return refresh({
    ...d, subs: { ...d.subs, ...sub.subs, [key]: part },
    nodes: d.nodes.map((n) => (n.id === id ? { ...n, kind: 'subvi', props: { sub: key }, ports: p, inputs: Object.fromEntries(Object.entries(n.inputs).map(([k, v]) => [to(p.in, k), v])) } : n)),
    wires: d.wires.map((w) => (w.to.node === id ? { ...w, to: { node: id, port: to(p.in, w.to.port) } } : w)).map((w) => (w.from.node === id ? { ...w, from: { node: id, port: to(p.out, w.from.port) } } : w)),
  })
}
