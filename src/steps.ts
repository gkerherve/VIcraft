// A program changed by steps with names in them, as an AI or a lesson gives
// them: which block, wired from where to where. Each is one of the changes a
// person can make.
import * as E from './edit'
import { type Entry, among, entries } from './entries'
import { shapesOf } from './faces'
import { type Diagram, type Doc, type Node, type Props, type Term, type Tunnel, catalogue, frames, hasFrames, home, inputs, isLoop, isStructure, same, size, spec, terms } from './model'
import { partOf, portsOf, refresh } from './subvi'
import { cleanUp } from './tidy'

export interface Step {
  do: string
  block?: string
  id?: string
  in?: string
  label?: string
  props?: Props
  inputs?: Props
  panel?: Partial<{ x: number; y: number; w: number; h: number }>
  x?: number
  y?: number
  from?: string
  to?: string
  tunnel?: string
  loop?: string
  frames?: string[]
  frame?: string | number
  ids?: string[]
  value?: any
  text?: string
  at?: string
  say?: string
  /** sub_vi: its name, and the steps that draw it. */
  name?: string
  steps?: Step[]
}
/** The engine's word on the types of a program's outputs, by "node:port". */
export type Types = (d: Doc) => Promise<Record<string, string>>

const list = (names: string[]) => names.join(', ') || 'none'

export function nodeOf(d: Doc, id?: string): Node {
  const n = d.nodes.find((q) => q.id === id)
  if (n) return n
  const same = d.nodes.filter((q) => q.label && q.label.toLowerCase() === id?.toLowerCase())
  if (same.length === 1) return same[0]
  throw new Error(same.length ? `More than one block is called “${id}”: use an id (${list(same.map((q) => q.id))}).` : `There is no block “${id ?? ''}”. There are: ${list(d.nodes.map((q) => q.id))}.`)
}

/** A block by its kind, or by the name people see. */
export function blockOf(d: Doc, name?: string): { kind: string; props?: Props; entry?: Entry } {
  if (!name) throw new Error('Which “block”?')
  const low = name.toLowerCase().trim()
  const named = entries.filter((e) => e.title.toLowerCase() === low), kinds = [...new Set(named.map((e) => e.kind))]
  if (kinds.length === 1) return { kind: kinds[0], props: named[0].props, entry: named[0] }
  if (catalogue.some((s) => s.kind === low) && low !== 'subvi') return { kind: low, entry: entries.find((e) => e.kind === low) }
  const sub = Object.entries(d.subs ?? {}).find(([k, p]) => k === name || p.name.toLowerCase() === low)
  if (sub) return { kind: 'subvi', props: { sub: sub[0] } }
  if (kinds.length) throw new Error(`“${name}” is more than one block: ${list(kinds)}.`)
  const near = among(entries, name).slice(0, 8).map((e) => `${e.title} (${e.kind})`)
  throw new Error(`There is no block “${name}”.${near.length ? ` Near it: ${near.join(', ')}.` : ' Look with find_blocks.'}`)
}

/** Which of its frames: by name, or by number. */
export function frameOf(n: Node, f: string | number | undefined): number {
  if (!hasFrames(n)) return 0
  if (f === undefined || f === '') return n.show ?? 0
  const all = frames(n), k = all.findIndex((q) => q.toLowerCase() === String(f).toLowerCase())
  if (k >= 0) return k
  if (/^\d+$/.test(String(f)) && +f < all.length) return +f
  throw new Error(`“${n.id}” has no frame “${f}”. Its frames: ${list(all)}.`)
}
export function placeOf(d: Doc, name?: string): Diagram {
  if (!name) return { parent: null, frame: 0 }
  const [id, ...f] = name.split('#'), n = nodeOf(d, id)
  if (!isStructure(n)) throw new Error(`Nothing can go into “${id}”: it is no loop, case, sequence or event structure.`)
  return { parent: n.id, frame: frameOf(n, f.length ? f.join('#') : undefined) }
}
/** The structures around something, the innermost first. */
export function around(d: Doc, at: Diagram): Diagram[] {
  const out: Diagram[] = []
  for (let q = at; q.parent; q = home(d.nodes.find((n) => n.id === q.parent)!)) out.push(q)
  return out
}
/** Turns the structures around it to the frames it is in. */
export function reveal(d: Doc, at: Diagram): Doc {
  for (const q of around(d, at)) d = E.change(d, q.parent!, (n) => (hasFrames(n) && n.show !== q.frame ? { show: q.frame } : {}))
  return d
}

/** "id.port": the terminal, on the side where the other end is. */
export function endOf(d: Doc, text: string | undefined, dir: 'in' | 'out', other?: Node): Term {
  if (!text) throw new Error(`A wire needs “${dir === 'out' ? 'from' : 'to'}”.`)
  const dot = text.indexOf('.'), id = dot < 0 ? text : text.slice(0, dot), port = dot < 0 ? '' : text.slice(dot + 1)
  const n = nodeOf(d, id), what = dir === 'in' ? 'input' : 'output'
  const within = other && around(d, home(other)).find((q) => q.parent === n.id)
  let all = terms(n, within ? within.frame : undefined).filter((t) => t.dir === dir)
  if (isStructure(n) && other && other !== n) all = all.filter((t) => (t.at.parent === n.id) === !!within)
  const names = all.map((t) => (t.name === t.port || isStructure(n) ? t.port : t.name))
  if (port) {
    const low = port.toLowerCase(), t = all.find((t) => t.port === port) ?? all.find((t) => t.port.toLowerCase() === low || t.name.toLowerCase() === low)
    if (!t) throw new Error(`“${id}” has no ${what} “${port}”${isStructure(n) ? (within ? ' inside' : ' outside') : ''}. Its ${what}s: ${list(names)}.`)
    return t
  }
  if (all.length === 1) return all[0]
  const must = dir === 'in' ? all.filter((t) => t.default === undefined) : []
  if (must.length === 1) return must[0]
  throw new Error(all.length ? `Which ${what} of “${id}”? It has ${list(names)}: write “${id}.${names[0]}”.` : `“${id}” has no ${what}s.`)
}

/** The tunnels a value comes through on its way to an input, the last one first. */
function ways(d: Doc, to: Term, from: Node): [Node, Tunnel][] {
  const out: [Node, Tunnel][] = [], line = around(d, home(from))
  for (let port = to.port, node = to.node, at = to.at; ; ) {
    const w = d.wires.find((w) => w.to.node === node && w.to.port === port && same(home(w), at))
    const n = w && d.nodes.find((q) => q.id === w.from.node), t = n?.tunnels?.find((t) => w!.from.port === `${t.id}:b`)
    if (!n || !t || out.length > 50) return out
    out.push([n, t])
    node = n.id
    port = `${t.id}:a`
    at = t.kind === 'in' ? home(n) : { parent: n.id, frame: line.find((q) => q.parent === n.id)?.frame ?? 0 }
  }
}
function turn(n: Node, t: Tunnel, how: string): Partial<Tunnel> | null {
  if (!isLoop(n) || t.kind === 'shift') return null
  if (t.kind === 'in') return how === 'indexing' ? { index: true } : how === 'whole' ? { index: false } : null
  return ({ last: { index: false, join: false }, indexing: { index: true, join: false }, concatenating: { index: false, join: true }, conditional: { when: true } } as Record<string, Partial<Tunnel>>)[how] ?? null
}

async function wire(d: Doc, s: Step, types: Types): Promise<[Doc, string[]]> {
  const node = (t?: string) => (t ? nodeOf(d, t.split('.')[0]) : undefined)
  const from = endOf(d, s.from, 'out', node(s.to)), to = endOf(d, s.to, 'in', node(s.from))
  const a = around(d, from.at), b = around(d, to.at), source = nodeOf(d, from.node)
  const split = a.find((p) => b.some((q) => q.parent === p.parent && q.frame !== p.frame))
  if (split) throw new Error(`“${s.from}” and “${s.to}” are in different frames of “${split.parent}”: no wire can join them.`)
  const type = same(from.at, to.at) ? undefined : (await types(d))[`${from.node}:${from.port}`]
  // The input has its value from another frame already: this frame gives its own to the same tunnel.
  let end = to
  for (const [n, t] of ways(d, to, source)) {
    const p = hasFrames(n) && t.kind === 'out' && a.find((q) => q.parent === n.id)
    if (p && !d.wires.some((w) => w.to.node === n.id && w.to.port === `${t.id}:a` && w.frame === p.frame)) end = terms(n, p.frame).find((q) => q.port === `${t.id}:a` && q.dir === 'in')!
  }
  const had = new Set(d.nodes.flatMap((n) => n.tunnels?.map((t) => `${n.id}.${t.id}`) ?? []))
  d = E.connect(d, from, end, type)
  if (s.tunnel) {
    const on = ways(d, to, source).flatMap(([n, t]) => { const p = turn(n, t, s.tunnel!); return p ? [[n.id, t.id, p] as const] : [] })
    if (!on.length) throw new Error(`No loop’s border on the way from “${s.from}” to “${s.to}” can be “${s.tunnel}”.`)
    for (const [n, t, p] of on) d = E.changeTunnel(d, n, t, p)
  }
  const made = d.nodes.flatMap((n) => (n.tunnels ?? []).filter((t) => !had.has(`${n.id}.${t.id}`)).map((t) => `tunnel ${n.id}.${t.id}${isLoop(n) ? ` (${t.join ? 'concatenating' : t.index ? 'indexing' : t.kind === 'in' ? 'whole' : 'last value'}${t.when ? ', conditional' : ''})` : ''}`))
  return [reveal(d, a.length > b.length ? from.at : to.at), made]
}

const room = 40
/** A structure becomes large enough for what is in it, and what stands beside it makes way. */
function grow(d: Doc, id: string): Doc {
  const n = d.nodes.find((q) => q.id === id)!, { w, h } = size(n), kids = d.nodes.filter((q) => q.parent === id)
  const nw = Math.max(w, ...kids.map((q) => q.x + size(q).w + room + 20 - n.x)), nh = Math.max(h, ...kids.map((q) => q.y + size(q).h + room - n.y))
  if (nw > w || nh > h) {
    const by = new Map<string, [number, number]>()
    for (const q of d.nodes) if (q.id !== id && same(home(q), home(n))) {
      const dx = q.x >= n.x + w ? nw - w : 0, dy = !dx && q.y >= n.y + h ? nh - h : 0
      if (dx || dy) for (const m of E.descendants(d, new Set([q.id]))) by.set(m, [dx, dy])
    }
    d = E.follow(d, { ...d, nodes: d.nodes.map((q) => (q.id === id ? { ...q, w: nw, h: nh } : by.has(q.id) ? { ...q, x: q.x + by.get(q.id)![0], y: q.y + by.get(q.id)![1] } : q)) })
  }
  return n.parent ? grow(d, n.parent) : d
}
/** A free place for a block, in rows from the top left. */
function spot(d: Doc, at: Diagram, me: { w: number; h: number }) {
  const all = d.nodes.filter((n) => same(home(n), at)).map((n) => ({ x: n.x, y: n.y, ...size(n) }))
  const s = at.parent ? d.nodes.find((n) => n.id === at.parent)! : null
  const x0 = s ? s.x + 60 : 40, y0 = s ? s.y + 45 : 60, wide = Math.max(s ? size(s).w - 110 : 900, me.w)
  for (let y = y0; ; y += 15) for (let x = x0; x + me.w <= x0 + wide; x += 15)
    if (!all.some((r) => x < r.x + r.w + 30 && x + me.w + 30 > r.x && y < r.y + r.h + 30 && y + me.h + 30 > r.y)) return { x, y }
}

function values(n: Node, given: Props): Props {
  const ports = inputs(n)
  return Object.fromEntries(Object.entries(given).map(([k, v]) => {
    const p = ports.find((q) => q.name === k) ?? ports.find((q) => [q.name, q.label].some((t) => t?.toLowerCase() === k.toLowerCase()))
    if (!p) throw new Error(`“${n.id}” has no input “${k}”. Its inputs: ${list(ports.map((q) => q.label ?? q.name))}.`)
    if (p.default === undefined) throw new Error(`“${p.label ?? p.name}” of “${n.id}” takes no value, only a wire: add a constant or a control for it.`)
    return [p.name, v]
  }))
}
function checkProps(kind: string, p: Props) {
  const shapes = p.style !== undefined ? shapesOf(kind) : undefined
  if (shapes && !shapes.some((q) => q.style === p.style)) throw new Error(`There is no style “${p.style}” for ${kind}. There are: ${list(shapes.map((q) => q.style))}.`)
}

function add(d: Doc, s: Step, plan?: Doc): Doc {
  const { kind, props } = blockOf(d, s.block), at = placeOf(d, s.in), id = s.id ?? E.newId('n')
  if (!/^[\w-]+$/.test(id)) throw new Error(`“${id}” cannot be an id: use letters, digits, - and _.`)
  if (d.nodes.some((n) => n.id === id)) throw new Error(`There is a block “${id}” already.`)
  const box = isStructure({ kind })
  const all = { ...props, ...s.props }
  checkProps(kind, all)
  const [next, n] = E.add(d, kind, 0, 0, { id, props: all, ...(s.label ? { label: s.label } : {}), ...(box ? { w: 460, h: 280, tunnels: [], show: kind === 'case' ? 1 : hasFrames({ kind }) ? 0 : undefined } : {}) })
  Object.assign(n, at)
  if (s.inputs) n.inputs = values(n, s.inputs)
  if (n.panel) Object.assign(n.panel, s.panel)
  const there = plan?.nodes.find((q) => q.id === id)
  if (there) Object.assign(n, { x: there.x, y: there.y }, box ? { w: there.w, h: there.h } : {})
  else Object.assign(n, s.x !== undefined && s.y !== undefined ? { x: s.x, y: s.y } : spot(d, at, size(n)))
  const out = reveal(next, at)
  return at.parent && !there ? grow(out, at.parent) : out
}

/** Does one step. `plan` is how the program will be in the end: blocks go to
 *  their places in it. Gives the program, and what there is to say about it. */
export async function apply(d: Doc, s: Step, types: Types, plan?: Doc): Promise<[Doc, string[]]> {
  switch (s.do) {
    case 'add': return [add(d, s, plan), []]
    case 'wire': return wire(d, s, types)
    case 'sub_vi': {
      // A small program of its own, drawn by its own steps; its controls and indicators are its terminals.
      const name = (s.name ?? s.label ?? '').trim()
      if (!name) throw new Error('A sub-VI needs a “name”.')
      if (!Array.isArray(s.steps) || !s.steps.length) throw new Error('A sub-VI needs “steps” that draw it.')
      let p: Doc = { name, nodes: [], wires: [], subs: d.subs }
      for (const [k, q] of s.steps.entries()) {
        if (['run', 'stop', 'use', 'sub_vi'].includes(q.do)) throw new Error(`In the sub-VI “${name}”, step ${k + 1}: “${q.do}” belongs to the main list of steps.`)
        try {
          p = (await apply(p, q, types))[0]
        } catch (e) {
          throw new Error(`In the sub-VI “${name}”, step ${k + 1} (${brief(q)}): ${e instanceof Error ? e.message : e}`)
        }
      }
      p = cleanUp(p)
      const low = name.toLowerCase()
      const key = Object.entries(d.subs ?? {}).find(([, q]) => q.name.toLowerCase() === low)?.[0] ?? E.newId('v')
      const next = refresh({ ...d, subs: { ...d.subs, [key]: partOf(p) } })
      const ports = portsOf(next.subs![key])
      return [next, [`Sub-VI “${name}”: place it with {"do": "add", "block": "${name}"}. Inputs: ${list(ports.in.map((q) => q.label ?? q.name))}. Outputs: ${list(ports.out.map((q) => q.label ?? q.name))}.`]]
    }
    case 'set': {
      const n = nodeOf(d, s.id)
      if (s.props) checkProps(n.kind, s.props)
      const next = E.change(d, n.id, (q) => {
        const props = { ...q.props, ...s.props }
        return { props, ...(s.label !== undefined ? { label: s.label } : {}), ...(s.inputs ? { inputs: { ...q.inputs, ...values({ ...q, props }, s.inputs) } } : {}), ...(s.panel && q.panel ? { panel: { ...q.panel, ...s.panel } } : {}) }
      })
      return [E.tidy(next), []]
    }
    case 'shift_register': {
      const n = nodeOf(d, s.loop ?? s.in), id = s.id ?? E.newId('s')
      if (!isLoop(n) && n.kind !== 'sequence') throw new Error(`“${n.id}” is no loop.`)
      if (!/^[\w-]+$/.test(id) || n.tunnels?.some((t) => t.id === id)) throw new Error(`“${id}” cannot be its id: use a new one of letters, digits, - and _.`)
      const next = E.addShift(d, n.id)
      return [E.change(next, n.id, (q) => ({ tunnels: q.tunnels!.map((t, k) => (k === q.tunnels!.length - 1 ? { ...t, id } : t)) })), [`${n.id}.${id}:init, :get, :put, :out`]]
    }
    case 'tunnel': {
      const [head, own] = (s.id ?? '').split('.'), n = nodeOf(d, head)
      for (const id of [...(s.ids ?? []), ...(own ? [own] : [])].map((t) => t.split('.').at(-1)!)) {
        const t = n.tunnels?.find((q) => q.id === id), p = t && turn(n, t, s.tunnel ?? '')
        if (!p) throw new Error(t ? `This tunnel cannot be “${s.tunnel}”.` : `“${n.id}” has no tunnel “${id}”. Its tunnels: ${list(n.tunnels?.map((q) => q.id) ?? [])}.`)
        d = E.changeTunnel(d, n.id, id, p)
      }
      return [d, []]
    }
    case 'frames': {
      const n = nodeOf(d, s.id), next = (s.frames ?? []).map(String)
      if (!hasFrames(n)) throw new Error(`“${n.id}” has no frames.`)
      if (!next.length) throw new Error('“frames” is the list of their names.')
      const lost = d.nodes.find((q) => q.parent === n.id && q.frame >= next.length)
      if (lost) throw new Error(`“${lost.id}” is in a frame that would go: delete it first.`)
      return [E.tidy(E.change(d, n.id, { props: { ...n.props, frames: next }, show: Math.min(n.show ?? 0, next.length - 1) })), []]
    }
    case 'show_frame': { const n = nodeOf(d, s.id); return [reveal(d, { parent: n.id, frame: frameOf(n, s.frame) }), []] }
    case 'delete': {
      const ids = [...(s.ids ?? []), ...(s.id ? [s.id] : [])].map((t) => (d.wires.some((w) => w.id === t) ? t : t.includes('.') ? E.tunnelKey(nodeOf(d, t.split('.')[0]).id, t.split('.')[1]) : nodeOf(d, t).id))
      if (!ids.length) throw new Error('What is to go? Give “ids”.')
      return [E.remove(d, new Set(ids)), []]
    }
    case 'move': {
      const n = nodeOf(d, s.id)
      return [E.nudge(d, new Set([n.id]), Math.round((s.x ?? n.x) - n.x), Math.round((s.y ?? n.y) - n.y)), []]
    }
    case 'clean_up': return [cleanUp(d), []]
    case 'use': {
      const n = nodeOf(d, s.id)
      if (spec(n.kind).panel !== 'control') throw new Error(`“${n.id}” is no control.`)
      return [d, []]
    }
    case 'say': case 'run': case 'stop': return [d, []]
  }
  throw new Error(`There is no step “${s.do}”.`)
}

/** All steps on a copy: finds mistakes before anything is done. */
export async function rehearse(d: Doc, steps: Step[], types: Types): Promise<Doc> {
  for (const [k, s] of steps.entries()) {
    try {
      d = (await apply(d, s, types))[0]
    } catch (e) {
      throw new Error(`Step ${k + 1} (${brief(s)}) would fail: ${e instanceof Error ? e.message : e} Nothing was done.`)
    }
  }
  return d
}
export const brief = (s: Step) => [s.do, s.block, s.id ?? s.loop, s.from && `${s.from} → ${s.to}`].filter(Boolean).join(' ')

/** What a step does, for someone who watches it done by hand. */
export function told(d: Doc, s: Step): string {
  const name = (id?: string) => { const n = d.nodes.find((q) => q.id === id?.split('.')[0]); return n ? n.label || spec(n.kind).title : id ?? '' }
  switch (s.do) {
    case 'add': {
      const { kind, entry } = blockOf(d, s.block), title = entry?.title ?? spec(kind).title, group = entry?.group ?? spec(kind).group
      if (isStructure({ kind })) return `Right-click ▸ ${group} ▸ ${title}, then drag a box for it.`
      return `Right-click ▸ ${group} ▸ ${title}${spec(kind).panel ? '. It also appears on the front panel.' : '.'}`
    }
    case 'wire': return `Click the end of ${name(s.from)}, then the end of ${name(s.to)}: a wire joins them.`
    case 'set': return `Right-click ${name(s.id)}: its settings are in the menu.`
    case 'shift_register': return `Right-click the border of ${name(s.loop ?? s.in)} ▸ Add shift register.`
    case 'tunnel': return 'Right-click a tunnel to choose what goes through it.'
    case 'frames': case 'show_frame': return 'The bar at the top shows one frame at a time.'
    case 'delete': return 'Click it, then press Delete.'
    case 'move': return `Drag ${name(s.id)} to its new place.`
    case 'clean_up': return 'Clean up sets everything out neatly.'
    case 'sub_vi': return `Select blocks, then Edit ▸ Create sub-VI: “${s.name ?? ''}” becomes one block with a program of its own.`
    case 'run': return 'Start runs the program.'
    case 'stop': return 'Stop ends it.'
    case 'use': return `Set ${name(s.id)} on the front panel${typeof s.value === 'boolean' ? '' : ` to ${s.value}`}.`
  }
  return s.text ?? ''
}

/** What running it would do in the world. */
export function reach(d: Doc): string[] {
  const all = [...d.nodes, ...Object.values(d.subs ?? {}).flatMap((p) => p.nodes)]
  return [...new Set(all.flatMap((n) => n.kind === 'pi_open' && n.props.port !== 'Simulated Pi' ? ['uses the pins of this Raspberry Pi'] : (n.kind === 'arduino_open' || n.kind === 'serial_open') && !['Simulated', 'Loopback'].includes(n.props.port) ? [`uses the device at ${n.props.port}`] : n.kind === 'visa_open' && (n.inputs.instrument ?? n.props.port) !== 'SimInstrument' ? [`uses the instrument ${n.inputs.instrument ?? n.props.port ?? 'whose name is wired in'}`] : /^(tcp_|udp_|http_)/.test(n.kind) ? ['uses the network'] : n.kind === 'python_node' ? ['runs Python'] : n.kind === 'dll_node' ? [`calls a library${n.inputs.library ? ` (${n.inputs.library})` : ''}`] : n.kind === 'sys_exec' ? [`runs commands on this computer${n.inputs.command ? ` (${n.inputs.command})` : ''}`] : n.kind === 'file_delete' ? ['deletes files'] : /^file_(write|row|copy|move|folder_new|config_write|config_remove|tdms_write|wav_write)/.test(n.kind) ? ['writes to files'] : []))]
}
