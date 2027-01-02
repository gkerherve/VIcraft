import { type PointerEvent as RPointer, Fragment, memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Beacon, useFound } from './Beacon'
import * as E from './edit'
import { fromLine, isList, toLine } from './lists'
import { readComplex } from './complex'
import { type Doc, isCoded, isLocal, isProp, localName, type Diagram as At, type Node, type Tunnel, type Term, type Wire, frames, hasFrames, home, isConst, isLoop, isStructure, look, route, same, size, spec, terms, tunnelY, typeName, queueOf, heldBy, rowed } from './model'
import { blank, chosen, inShort, isCluster, parts } from './clusters'
import { findOther, inApp } from './link'
import { toolsWindow } from './toolsLink'
import { Icon } from './icons'
import { Picture, hasPicture, isShape } from './pictures'
import { layWires } from './tidy'
import { type Carry, type Entry, put } from './Toolbars'
import { ToolBox, hitOf, nearestTo, useTool } from './Tools'
import { eventMenu, eventName, settings, localMenu, turnMenu } from './settings'
import { insertMenu, palette } from './Toolbars'
import { insert, takes } from './insert'
import { cleanUp } from './tidy'
import { insides } from './subvi'
import { isIcon } from './icon'
import { IconPicture } from './IconEditor'
import { Film } from './Film'
import { hasFormula } from './equation'
import { CodeNode } from './Code'
import { createSub, openInside, toggleBreak, toggleHelp, openSub, type MenuItem, edit, get, quietly, toggleGrid, set, setProbes, use, useLive, clusterAt } from './store'
import { type Pause, pauseWhen } from './store'

const key = (e: { node: string; port: string }) => `${e.node}:${e.port}`
const snap = (v: number) => Math.round(v / 2) * 2

/** Follows the pointer until it is let go. */
function follow(move: (e: PointerEvent) => void, end: () => void = () => {}) {
  const stop = () => {
    removeEventListener('pointermove', move)
    removeEventListener('pointerup', stop)
    end()
  }
  addEventListener('pointermove', move)
  addEventListener('pointerup', stop)
}

/** From the page to the diagram. The one diagram on screen sets it. */
let toWorld = (_x: number, _y: number) => ({ x: 0, y: 0 })
/** And back. */
export let toPage = (_x: number, _y: number) => ({ x: 0, y: 0 })

export function openMenu(e: { clientX: number; clientY: number; preventDefault(): void; stopPropagation(): void }, items: (MenuItem | null)[]) {
  e.preventDefault()
  e.stopPropagation()
  set({ menu: { x: e.clientX, y: e.clientY, items } })
}

/** Finishes the wire being drawn, or starts one. */
function touchTerm(t: Term) {
  const w = get().wiring
  // The end of a wire that goes nowhere: the wire is in hand again.
  if (!w && get().doc.nodes.find((n) => n.id === t.node)?.kind === 'wire_end') return carryOn(t.node)
  if (w && w.dir !== t.dir) {
    const [a, b] = w.dir === 'out' ? [w, t] : [t, w]
    set({ wiring: null, aim: null })
    edit((d) => E.connect(d, a, b, get().types[key(a)]))
  } else set({ wiring: t })
}

/** The wire in hand ends here, at nothing: it stays, broken, until it is carried on. */
const endLoose = (t: Term, at: { x: number; y: number }) => { set({ wiring: null, aim: null }); place(t, 'wire_end', {}, get().types[key(t)] ?? t.type, 'constant', at) }
/** Takes the wire that ends at nothing in hand again. */
function carryOn(id: string) {
  const d = get().doc, w = d.wires.find((q) => q.to.node === id), from = w && E.wireEnds(d, w)?.[0]
  edit((q) => E.remove(q, new Set([id])))
  if (from) set({ wiring: from, selected: new Set() })
}
/** `at`: where it is to stand, if not beside the terminal. */
function create(t: Term, what: 'constant' | 'control' | 'indicator', at?: { x: number; y: number }) {
  const type = (t.dir === 'out' ? get().types[key(t)] : undefined) ?? t.type
  if (isCluster(type) || type === 'cluster') {
    const kind = what === 'indicator' ? 'cluster_indicator' : what === 'control' ? 'cluster_control' : 'cluster_const'
    return place(t, kind, isCluster(type) && what !== 'indicator' ? { type, value: blank(type) } : {}, type, what, at)
  }
  // What has no indicator of its own is shown in words.
  if (heldBy(type) || ['variant', '[variant]', 'map[K,T]', 'set[K]'].includes(type)) return what === 'indicator' ? place(t, 'any_indicator', {}, type, what, at) : undefined
  if (type === 'K' && t.dir === 'in') return create({ ...t, type: 'str' }, what, at)
  const base = ({ i32: 'num', bool: 'bool', str: 'str' } as Record<string, string>)[type] ?? 'num'
  const list = isList(type) ? type : type.startsWith('[') ? '[dbl]' : undefined
  const kind = list && what !== 'indicator' ? (what === 'constant' ? 'array_const' : 'array_control') : what === 'constant' ? `${base}_const` : what === 'control' ? `${base}_control` : type.startsWith('[') ? 'array_indicator' : `${base}_indicator`
  const props: Record<string, any> = {}
  if (list && what !== 'indicator') props.type = list
  else if (base === 'num' && kind !== 'array_indicator') props.rep = type === 'i32' ? 'i32' : type === 'cdb' || type === 'C' ? 'cdb' : 'dbl'
  if (t.dir === 'in' && what !== 'indicator') {
    const v = get().doc.nodes.find((n) => n.id === t.node)?.inputs[t.port] ?? t.default
    if (v != null) props.value = v
  }
  place(t, kind, props, type, what, at)
}
function place(t: Term, kind: string, props: Record<string, any>, type: string, what: string, at?: { x: number; y: number }) {
  edit((d) => {
    const [next, n] = E.add(d, kind, 0, 0, { props, label: what === 'constant' || t.name === 'value' || t.name === 'tunnel' ? '' : t.name })
    const { w, h } = size(n)
    // On the same diagram as the terminal, beside it.
    Object.assign(n, t.at, at ? { x: snap(t.dir === 'in' ? at.x - w : at.x), y: snap(at.y - h / 2) } : { x: t.dir === 'in' ? t.x - w - 30 : t.x + 34, y: Math.round(t.y - h / 2) })
    set({ selected: new Set([n.id]) })
    const own = terms(n).find((q) => q.dir !== t.dir)!
    return t.dir === 'in' ? E.connect(next, own, t, type) : E.connect(next, t, own, type)
  })
}

/** Only what is known not to fit is called so. */
export function fitting(w: Term | null, t: Term, types: Record<string, string>): boolean {
  if (!w || w.dir === t.dir) return true
  const [from, to] = w.dir === 'out' ? [w, t] : [t, w], have = types[key(from)]
  // A tunnel, and a type VIcraft works out later, take anything.
  return !have || to.type === 'any' || takes(to.type, have)
}
/** The terminal the pointer is at: with a wire in hand, or the Wire tool, the nearest one of the block under it. */
function aimAt(e: RPointer) {
  const { wiring, tool, aim, placing, drawing, menu } = get()
  let to: Term | null = null
  if (!placing && !drawing && !menu && tool !== 'hand' && tool !== 'select' && !(e.buttons && !wiring)) {
    const h = hitOf(e.target)
    if (h.term && h.term.dir !== wiring?.dir) to = h.term
    else if (h.node && (wiring ? h.node.id !== wiring.node : tool === 'wire') && !(isStructure(h.node) && !wiring)) to = nearestTo(h.node, toWorld(e.clientX, e.clientY), wiring)
  }
  if (aim === to || (aim && to && aim.dir === to.dir && key(aim) === key(to))) return
  set({ aim: to })
}

const Terminal = memo(function Terminal({ t, n }: { t: Term; n: Node }) {
  const type = use((s) => s.types[key(t)]) ?? (t.dir === 'in' ? t.type : undefined)
  const wanted = use((s) => !!s.wiring && s.wiring.dir !== t.dir)
  const wired = use((s) => s.doc.wires.some((w) => (t.dir === 'in' ? w.to.node === t.node && w.to.port === t.port : w.from.node === t.node && w.from.port === t.port)))
  const coerced = use((s) => t.dir === 'in' && s.coerced.has(key(t)))
  const aimed = use((s) => !!s.aim && s.aim.dir === t.dir && key(s.aim) === key(t))
  // Whether the wire being drawn may end here.
  const fits = use((s) => fitting(s.wiring, t, s.types))
  const shown = n.inputs[t.port] ?? t.default
  // Beside its tunnel, where it can be hit without taking hold of the tunnel.
  const edge = t.x < n.x + size(n).w / 2 ? n.x : n.x + size(n).w, out = isStructure(n) && t.port.includes(':') && Math.abs(t.x - edge) < 9 ? 5 * Math.sign(t.x - edge) : 0
  const down = (e: RPointer) => {
    if (e.button !== 0) return
    e.stopPropagation()
    ;(e.target as Element).releasePointerCapture?.(e.pointerId)
    touchTerm(t)
  }
  const up = (e: RPointer) => {
    const w = get().wiring
    if (w && w.dir !== t.dir) {
      e.stopPropagation()
      touchTerm(t)
    }
  }
  return (
    <div className={`term ${t.dir} ${wanted ? 'wanted' : ''} ${fits ? '' : 'unfit'} ${aimed ? 'aimed' : ''} ${coerced ? 'coerced' : ''}`} data-term={t.port} data-node={t.node} data-dir={t.dir} style={{ left: t.x - 6 + out, top: t.y - 6, '--c': look(type).colour } as React.CSSProperties}
      aria-label={`${t.name}: ${typeName(type ?? '')}`}
      onPointerDown={down} onPointerUp={up}
      onContextMenu={(e) => openMenu(e, [
        { text: 'Create constant', do: () => create(t, 'constant'), off: t.dir === 'out' || !creatable(t.type) },
        { text: 'Create control', do: () => create(t, 'control'), off: t.dir === 'out' || !creatable(t.type) },
        { text: 'Create indicator', do: () => create(t, 'indicator'), off: t.dir === 'in' },
        ...tunnelMenu(n, t.port),
      ])}>
      {aimed && <div className="aim"><b>{t.name}</b><span>{typeName(type ?? '')}{t.dir === 'in' && !wired && shown != null ? ` = ${brief(shown)}` : ''}{coerced ? ', converted' : ''}</span>{!fits && <em>does not take this wire</em>}</div>}
    </div>
  )
}, (a, b) => a.n === b.n && a.t.x === b.t.x && a.t.y === b.t.y && a.t.port === b.t.port && a.t.type === b.t.type && same(a.t.at, b.t.at))
const creatable = (t: string) => ['cdb', 'K', 'dbl', 'i32', 'bool', 'str', 'N', 'E', 'T', 'L', 'any', 'rep', 'plot', 'cluster'].includes(t) || isCluster(t)

function tunnelMenu(n: Node, port: string): (MenuItem | null)[] {
  const t = n.tunnels?.find((q) => port.startsWith(`${q.id}:`))
  if (!t) return []
  const own: (MenuItem | null)[] = [null]
  const turn = (p: Partial<Tunnel>) => () => edit((d) => E.changeTunnel(d, n.id, t.id, p))
  if (isLoop(n) && t.kind === 'shift') own.push({ text: 'Add element (one turn further back)', do: turn({ more: (t.more ?? 0) + 1 }), off: (t.more ?? 0) > 8 }, ...(t.more ? [{ text: 'Remove element', do: turn({ more: t.more - 1 }) }] : []), { text: 'Replace with tunnels', do: () => edit((d) => E.shiftToTunnels(d, n.id, t.id)) })
  if (isLoop(n) && t.kind === 'out') own.push({ text: 'Last value', ticked: !t.index && !t.join, do: turn({ index: false, join: false }) }, { text: 'Indexing', ticked: !!t.index, do: turn({ index: true, join: false }) }, { text: 'Concatenating', ticked: !!t.join, do: turn({ index: false, join: true }) }, null, { text: 'Conditional', ticked: !!t.when, do: turn({ when: !t.when }) })
  if (isLoop(n) && t.kind === 'in') own.push({ text: 'Auto-indexing', ticked: !!t.index, do: turn({ index: !t.index }) })
  if (isLoop(n) && t.kind !== 'shift') own.push({ text: 'Replace with shift register', do: () => edit((d) => E.tunnelToShift(d, n.id, t.id)) })
  if ((n.kind === 'case' || n.kind === 'event') && t.kind === 'out') own.push({ text: 'Use default if unwired', ticked: !!t.default, do: () => edit((d) => E.changeTunnel(d, n.id, t.id, { default: !t.default })) })
  own.push({ text: t.kind === 'shift' ? 'Remove shift register' : 'Remove tunnel', do: () => edit((d) => E.changeTunnel(d, n.id, t.id, null)) })
  return own
}

/** Insert: what suits the wire goes into it where it was clicked. */
function putIn(w: Wire, type: string | undefined, at: { x: number; y: number }): (MenuItem | null)[] {
  if (!type) return []
  const pick = (e: Entry) => edit((d) => {
    const done = insert(d, w.id, e, at, type)
    if (done) set({ selected: new Set([done[1]]) })
    return done?.[0] ?? d
  })
  return [{ text: 'Insert', note: typeName(type), sub: () => insertMenu(type, pick) }, null]
}

const WireView = memo(function WireView({ w, a, b }: { w: Wire; a: Term; b: Term }) {
  const type = use((s) => s.types[key(w.from)])
  const broken = use((s) => s.problems.find((p) => p.wire === w.id)?.message)
  const chosen = use((s) => s.selected.has(w.id))
  const probe = use((s) => s.probes.indexOf(key(w.from)))
  const value = useLive((l) => l.wires?.[key(w.from)])
  const pause = use((s) => s.pauses[key(w.from)]), retain = use((s) => s.retain)
  const held = useLive((l) => l.because === key(w.from) && !!l.paused)
  const lit = use((s) => (s.highlight || s.paused) && s.running)
  const film = use((s) => s.highlight && s.running)
  const pts = route(a, b, w.bend)
  const d = 'M' + pts.map((p) => p.join(' ')).join('L')
  const { colour, width } = look(type)
  const mid = pts[Math.floor((pts.length - 1) / 2)]
  const end = pts[Math.floor((pts.length - 1) / 2) + 1]
  const at = [(mid[0] + end[0]) / 2, (mid[1] + end[1]) / 2]
  const down = (e: RPointer, part: number) => {
    if (e.button !== 0 || get().placing || get().drawing) return
    e.stopPropagation()
    // A wire being drawn from an input joins this one.
    const from = get().wiring
    if (from?.dir === 'in') return touchTerm(a)
    set({ selected: new Set(e.shiftKey ? [...get().selected, w.id] : [w.id]) })
    // Each straight part moves across its own direction.
    const first = get().doc, p = toWorld(e.clientX, e.clientY), step = `wire${Math.random()}`
    let moved = false
    follow((m) => {
      const q = toWorld(m.clientX, m.clientY), by = snap(part % 2 ? q.x - p.x : q.y - p.y)
      if (!moved && Math.abs(by) < 4) return
      moved = true
      edit(() => E.movePart(first, w.id, part, by), step)
    })
  }
  return (
    <g data-wire={w.id} className={`wire ${chosen ? 'chosen' : ''}`} onContextMenu={(e) => openMenu(e, [
      ...putIn(w, type, toWorld(e.clientX, e.clientY)),
      // As in LabVIEW: what the wire carries, shown on the front panel. Also for a broken wire.
      { text: 'Create an indicator', off: !E.wireEnds(get().doc, w), do: ((at) => () => { const from = E.wireEnds(get().doc, w)?.[0]; if (from) create(from, 'indicator', at) })(toWorld(e.clientX, e.clientY)) },
      { text: 'Probe', ticked: probe >= 0, do: () => setProbes(probe >= 0 ? get().probes.filter((p) => p !== key(w.from)) : [...get().probes, key(w.from)]) },
      ...pauseMenu(key(w.from), type),
      { text: 'Clean up wire', off: !w.bend, do: () => edit((q) => layWires(E.cleanWire(q, w.id))) },
      { text: 'Delete wire', do: () => edit((q) => E.remove(q, new Set([w.id]))) },
    ])}>
      <title>{broken ?? typeName(type ?? '') + (retain && value !== undefined && !isLink(type) ? ` = ${brief(value)}` : '')}</title>
      {pts.slice(1).map((p, k) => <path key={k} d={`M${pts[k].join(' ')}L${p.join(' ')}`} className={`hit ${k % 2 ? 'upright' : ''}`} onPointerDown={(e) => down(e, k)} />)}
      {broken ? <><path d={d} className="broken" /><text x={at[0]} y={at[1] + 5} className="cross">✕</text></> : <path d={d} stroke={colour} strokeWidth={width} className={type?.includes('{') ? 'cluster' : `of-${(type ?? '').replace(/[[\]]/g, '')}`} />}
      {!broken && <path d={d} className="shine" strokeWidth={Math.max(0.8, width * 0.35)} />}
      {probe >= 0 && <g transform={`translate(${at[0]} ${at[1]})`}><circle r="8" className="probe" /><text y="3.5" className="probe-n">{probe + 1}</text></g>}
      {pause && <g transform={`translate(${at[0] + (probe >= 0 ? 20 : 0)} ${at[1]})`} className={held ? 'pause-when held' : 'pause-when'}><circle r="8" /><path d="M-2.500 -3.500V3.500M2.500 -3.500V3.500" /></g>}
      {lit && value !== undefined && !isLink(type) && value !== 'no error' && !film && <text x={a.x + 4} y={a.y - 5} className="value">{brief(value)}</text>}
      {film && !broken && <Film from={key(w.from)} d={d} colour={colour} text={said} />}
    </g>
  )
}, (p, q) => p.w === q.w && p.a.x === q.a.x && p.a.y === q.a.y && p.b.x === q.b.x && p.b.y === q.b.y)

const isLink = (t?: string) => ['board', 'serial', 'task'].includes(t ?? '') || !!queueOf(t)
/** As LabVIEW's conditional probe: pause when the value is such. */
function pauseMenu(wire: string, type?: string) {
  const now = () => get().pauses[wire], is = (op: Pause['op']) => now()?.op === op
  const plain = (text: string, op: Pause['op']) => ({ text, ticked: is(op), do: () => pauseWhen(wire, is(op) ? null : { op }) })
  const num = (text: string, op: Pause['op']) => ({ text, ticked: is(op), field: { value: is(op) ? (now().value as number) : 0, number: true, give: (value: number) => pauseWhen(wire, { op, value }) } })
  const list = type === 'dbl' || type === 'i32' ? [num('Greater than', 'gt'), num('Less than', 'lt'), num('Equal to', 'eq'), ...(type === 'dbl' ? [plain('Not a number', 'nan')] : [])]
    : type === 'cdb' || heldBy(type) ? [] : type === 'bool' ? [plain('TRUE', 'true'), plain('FALSE', 'false')] : type === 'err' ? [plain('An error', 'error')]
    : type === 'str' ? [{ text: 'Text contains', ticked: is('has'), field: { value: is('has') ? String(now().value) : '', give: (value: string) => pauseWhen(wire, value ? { op: 'has', value } : null) } }] : []
  return list.length ? [{ text: 'Pause when the value is…', ticked: !!now(), sub: () => [...list, { text: 'Never', off: !now(), do: () => pauseWhen(wire, null) }] }] : []
}

/** Beside a dot: nothing for a connection or an empty error. */
const said = (v: any) => (v === null || v === undefined || v === 'no error' || (typeof v === 'object' && !Array.isArray(v)) ? '' : brief(v))
export function brief(v: any): string {
  if (typeof v === 'number') return Number.isInteger(v) ? String(v) : String(+v.toPrecision(5))
  if (Array.isArray(v)) return `[${v.slice(0, 4).map(brief).join(', ')}${v.length > 4 ? ', …' : ''}]`
  return typeof v === 'string' ? (v.length > 24 ? v.slice(0, 24) + '…' : v) : v === true ? 'TRUE' : v === false ? 'FALSE' : '–'
}

function useNodeState(id: string) {
  const chosen = use((s) => s.selected.has(id))
  const wrong = use((s) => s.problems.find((p) => p.node === id)?.message)
  const lit = useLive((l) => !!l.lit?.includes(id) && l.running)
  const at = useLive((l) => l.at === id && l.running && !!l.paused)
  return { chosen, wrong, className: `${at ? 'at' : ''} ` + `${chosen ? 'chosen' : ''} ${wrong ? 'wrong' : ''} ${lit ? 'lit' : ''}` }
}

const tags: Record<string, string> = { dbl: 'DBL', i32: 'I32' }

const NodeView = memo(function NodeView({ n, grab }: { n: Node; grab: (e: RPointer, id: string, how?: 'size') => void }) {
  const st = useNodeState(n.id)
  const type = use((s) => s.types[`${n.id}:value`] ?? s.types[key(s.doc.wires.find((w) => w.to.node === n.id)?.from ?? { node: '', port: '' })])
  const s = spec(n.kind)
  const { w, h } = size(n)
  const box = { left: n.x, top: n.y, width: w, height: h }
  const menu = (e: React.MouseEvent) => {
    if (!get().selected.has(n.id)) set({ selected: new Set([n.id]) })
    const own = settings(n)
    openMenu(e, [...nodeMenu(n), ...turnMenu(n), ...own, ...(own.length ? [null] : []), ...(isConst(n) ? [] : [{ text: 'Breakpoint', ticked: !!n.stop, do: () => toggleBreak(n.id) }]), ...(s.panel ? [{ text: 'Find on the Front Panel', do: () => findOther(n.id) }, ...localMenu(n)] : isLocal(n) && n.props.of ? [{ text: 'Find on the Front Panel', do: () => findOther(n.props.of) }] : []), null, ...(s.panel ? [] : [{ text: 'Create sub-VI from selection', do: createSub }]), { text: 'What is this?', do: () => toggleHelp(true) }, { text: 'Duplicate', do: copySelected }, { text: 'Delete', do: deleteSelected }])
  }
  const common = { 'data-node': n.id, style: box, onPointerDown: (e: RPointer) => grab(e, n.id), onContextMenu: menu, title: st.wrong ?? (n.label ? `${n.label} (${s.title})` : s.title) }
  let body
  if (n.kind === 'wire_end') body = <div {...common} className={`node loose-end ${st.className}`} title="This wire ends at nothing. Click to carry it on." onDoubleClick={() => carryOn(n.id)} />
  else if (s.panel) {
    const t = n.props.rep ? n.props.rep : n.props.type ?? type ?? { bool_control: 'bool', bool_indicator: 'bool', str_control: 'str', str_indicator: 'str' }[n.kind] ?? 'dbl'
    const c = look(t).colour
    body = <div {...common} onDoubleClick={() => get().tool === 'auto' || get().tool === 'select' ? findOther(n.id) : undefined} className={`node panel-term ${s.panel} ${st.className}`} style={{ ...box, borderColor: c, ['--tone' as string]: c }}>{n.kind === 'chart' || n.kind.endsWith('graph') ? <svg viewBox="0 0 30 16" width="30" height="16" fill="none" stroke="currentColor" strokeWidth="2.800" strokeLinecap="round" aria-hidden="true"><path d="M3 8Q9 -4 15 8T27 8" /></svg> : t.startsWith('[') ? `[${tags[t.slice(1, -1)] ?? '·'}]` : tags[t] ?? { bool: 'TF', str: 'abc' }[t as string] ?? '⊞'}</div>
  } else if (isConst(n)) body = <Constant n={n} common={common} className={st.className} />
  else if (isLocal(n)) body = <div {...common} onDoubleClick={() => { if (n.props.of && ['auto', 'select'].includes(get().tool)) findOther(n.props.of) }} className={`node local ${/_(read|get)$/.test(n.kind) ? 'reads' : ''} ${isProp(n) ? 'prop' : ''} ${st.className}`} style={{ ...box, color: look(type).colour }}><i>{isProp(n) ? '⚙' : '⌂'}</i><span>{localName(n)}</span></div>
  else if (isCoded(n)) body = <CodeNode n={n} common={common} className={st.className} wrong={st.wrong} resize={(e) => grab(e, n.id, 'size')} />
  else if (rowed(n)) body = <ByName n={n} common={common} className={st.className} />
  else if (n.kind === 'subvi') body = <div {...common} title={st.wrong ?? `${n.ports?.title ?? 'Sub-VI'}: double-click to open`} className={`node fn subvi ${st.className}`} onDoubleClick={() => openSub(n.props.sub)}>{isIcon(n.ports?.icon) ? <IconPicture icon={n.ports.icon} size={size(n).w - 6} /> : <b>{n.ports?.title ?? '?'}</b>}</div>
  else {
    const device = s.group === 'Arduino' || s.group === 'Raspberry Pi' || s.group === 'Serial' || s.group === 'NI-DAQmx'
    body = <div {...common} onDoubleClick={() => { if (get().tool !== 'auto' && get().tool !== 'select') return; if (hasFormula(n.kind)) set({ equation: n.id }); else if (insides[n.kind]) openInside(n.id); else toggleHelp(true) }} className={`node fn ${device ? 'device' : ''} ${isShape(n.kind) ? 'shape' : ''} ${st.className}`}>{hasPicture(n.kind) ? <Picture kind={n.kind} size={size(n).w - 6} stretch={isShape(n.kind)} /> : <b>{s.symbol}</b>}</div>
  }
  // Any block can have words above it that say what it is for.
  const caption = s.panel || s.group === 'Sub-VIs' ? n.label : (!/^(local|prop)_/.test(n.kind) && n.label) || (n.kind.endsWith('_open') ? n.props.port.replace(/^\/dev\/(cu\.)?/, '') : '')
  return <>{caption && <div className="caption" style={{ left: n.x, top: n.y - 17 }}>{caption}</div>}{body}{n.stop && <Stop x={n.x} y={n.y} />}{terms(n).map((t) => <Terminal key={t.dir + t.port} t={t} n={n} />)}</>
})

/** The names of elements, each beside its terminal and in the colour of its type. */
function ByName({ n, common, className }: { n: Node; common: any; className: string }) {
  const type = use((s) => clusterAt(s, n.id)), all = parts(type), put = n.kind === 'bundle_name'
  return (
    <div {...common} className={`node by-name ${className}`}>
      {put && <span className="whole">cluster</span>}
      {chosen(n).map((name, k) => { const p = all.find((q) => q.name === name); return <span key={k} className={p || !type ? '' : 'gone'} style={{ color: p ? look(p.type).colour : undefined }}>{name || '?'}</span> })}
    </div>
  )
}

const Stop = ({ x, y }: { x: number; y: number }) => <div className="stop-mark" style={{ left: x - 6, top: y - 6 }} />

function nodeMenu(n: Node): (MenuItem | null)[] {
  if (n.kind === 'subvi') return [{ text: 'Open sub-VI', do: () => openSub(n.props.sub) }, { text: 'Edit icon and name…', do: () => set({ iconOf: n.props.sub }) }, null]
  if (insides[n.kind]) return [{ text: 'Look inside', do: () => openInside(n.id) }, null]
  return []
}

function Constant({ n, common, className }: { n: Node; common: any; className: string }) {
  const array = n.kind === 'array_const', group = n.kind === 'cluster_const', from = useRef([0, 0])
  const c = look(array || group ? n.props.type : n.kind === 'num_const' ? n.props.rep : n.kind === 'bool_const' ? 'bool' : 'str').colour
  const [text, setText] = useState<string | null>(null)
  const props = { ...common, className: `node const ${className}`, style: { ...common.style, borderColor: c, color: c } }
  if (n.kind === 'bool_const') return <div {...props} data-tip={`${n.props.value ? 'True' : 'False'}|Click to change it`} onPointerDownCapture={(e) => { from.current = [e.clientX, e.clientY] }}
    onClick={(e) => { if (!e.shiftKey && ['auto', 'select'].includes(get().tool) && Math.hypot(e.clientX - from.current[0], e.clientY - from.current[1]) < 4) edit((d) => E.setProps(d, n.id, { value: !n.props.value })) }}>{n.props.value ? 'T' : 'F'}</div>
  if (group) return <div {...props} title="Right-click to change its elements"><span>{'{ '}{inShort(n.props.type, n.props.value)}{' }'}</span></div>
  if (text === null) return <div {...props} onDoubleClick={() => setText(array ? toLine(n.props.value) : String(n.props.value ?? ''))}>{array ? <span>[{toLine(n.props.value)}]</span> : n.kind === 'str_const' ? visibleText(String(n.props.value)) || ' ' : n.props.value}</div>
  const done = () => {
    let value: any = array ? fromLine(n.props.type, text) ?? n.props.value : n.kind === 'str_const' ? text.replace(/\\n/g, '\n').replace(/\\r/g, '\r').replace(/\\t/g, '\t') : Number(text.replace(',', '.'))
    if (n.kind === 'num_const' && n.props.rep === 'cdb') value = readComplex(text) ?? n.props.value
    else if (n.kind === 'num_const' && (Number.isNaN(value) || !text.trim())) value = n.props.value
    if (n.props.rep === 'i32') value = Math.round(value)
    setText(null)
    if (value !== n.props.value) edit((d) => E.setProps(d, n.id, { value }))
  }
  return <input {...props} style={{ ...props.style, width: Math.max(60, common.style.width) }} onPointerDown={(e) => e.stopPropagation()} autoFocus onFocus={(e) => e.target.select()} value={n.kind === 'str_const' ? visibleText(text) : text}
    onChange={(e) => setText(e.target.value)} onBlur={done} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter') done(); if (e.key === 'Escape') setText(null) }} />
}
export const visibleText = (s: string) => s.replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')

function Structure({ n, grab, children }: { n: Node; grab: (e: RPointer, id: string, how?: 'size') => void; children: React.ReactNode }) {
  const st = useNodeState(n.id)
  const turns = useLive((l) => l.loops[n.id])
  const going = useLive((l) => l.running && !!l.going?.includes(n.id)), held = use((s) => s.paused)
  const { w, h } = size(n)
  const menu = (e: React.MouseEvent) => {
    const y = toWorld(e.clientX, e.clientY).y - n.y
    openMenu(e, [
      ...(n.kind === 'event' ? [{ text: 'This frame waits for', sub: () => eventMenu(get().doc.nodes.find((q) => q.id === n.id) ?? n) }] : []), ...settings(n),
      ...(n.kind !== 'case' && n.kind !== 'event' ? [{ text: isLoop(n) ? 'Add shift register' : 'Add register (carries a value to the next frames)', do: () => edit((d) => E.addShift(d, n.id, y)) }] : []),
      ...(isLoop(n) ? [] : [
        { text: 'Add frame', do: () => edit((d) => E.addFrame(d, n.id)) },
        { text: 'Delete this frame', off: frames(n).length < 2, do: () => edit((d) => E.removeFrame(d, n.id, n.show ?? 0)) },
      ]),
      { text: 'Breakpoint', ticked: !!n.stop, do: () => toggleBreak(n.id) }, null, { text: 'Delete with contents', do: () => edit((d) => E.remove(d, new Set([n.id]))) },
    ])
  }
  const edge = (style: React.CSSProperties, k: string) => <div key={k} data-node={n.id} className="edge" style={style} onPointerDown={(e) => grab(e, n.id)} onContextMenu={menu} />
  const list = frames(n), f = n.show ?? 0
  const event = use((s) => (n.kind === 'event' ? eventName(list[f], (id) => s.doc.nodes.find((q) => q.id === id)?.label) : ''))
  // As in LabVIEW, a click turns the stop terminal round.
  const turn = () => { if (!get().wiring && !get().placing && !get().drawing) edit((d) => E.setProps(d, n.id, { go_on: !n.props.go_on })) }
  const show = (k: number) => quietly((d) => E.change(d, n.id, { show: (k + list.length) % list.length }))
  return (
    <>
      <div className={`structure ${n.kind} ${st.className} ${going ? 'going' : ''}`} style={{ left: n.x - 4, top: n.y - 4, width: w + 8, height: h + 8 }} title={st.wrong} />
      {n.label && <div className="caption" style={{ left: n.x, top: n.y - 23 }}>{n.label}</div>}
      {edge({ left: n.x - 5, top: n.y - 5, width: w + 10, height: 12 }, 't')}
      {edge({ left: n.x - 5, top: n.y + h - 7, width: w + 10, height: 12 }, 'b')}
      {edge({ left: n.x - 5, top: n.y, width: 12, height: h }, 'l')}
      {edge({ left: n.x + w - 7, top: n.y, width: 12, height: h }, 'r')}
      {isLoop(n) && <div className="loop-i" style={{ left: n.x + 10, top: n.y + h - 31 }} title={turns === undefined ? 'Iteration' : `${turns} turns`}>i</div>}
      {going && <div className={`loop-going ${held ? 'held' : ''}`} style={{ left: n.x + 40, top: n.y + h - 31 }} title={held ? 'Paused' : 'This loop is running'}><Icon name="round" /></div>}
      {isLoop(n) && turns !== undefined && <div className={`turns ${going ? 'going' : ''}`} style={{ left: n.x + 12, top: n.y + h + 7 }}>{turns.toLocaleString('en')} turns</div>}
      {n.kind === 'for' && <div className="loop-n" style={{ left: n.x + 10, top: n.y + 9 }}>N</div>}
      {n.kind === 'while' && <button className={`loop-stop ${n.props.go_on ? 'on' : ''}`} style={{ left: n.x + w - 32, top: n.y + h - 31 }} data-tip={n.props.go_on ? 'Continue if true|Click to change to: stop if true' : 'Stop if true|Click to change to: continue if true'} aria-label={n.props.go_on ? 'Continue if true' : 'Stop if true'}
        onPointerDown={(e) => { if (!get().wiring && !get().placing && !get().drawing) e.stopPropagation() }} onClick={turn} onContextMenu={(e) => openMenu(e, [{ text: 'Stop if true', ticked: !n.props.go_on, do: () => n.props.go_on && turn() }, { text: 'Continue if true', ticked: !!n.props.go_on, do: () => n.props.go_on || turn() }])}>
        {n.props.go_on ? <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M12.8 9.500A5 5 0 1 1 11.500 4.400" fill="none" stroke="#138a3c" strokeWidth="2.200" /><path d="M9.300 5.800h5V.8z" fill="#138a3c" /></svg> : <span />}</button>}
      {n.kind === 'case' && <div className="selector" style={{ left: n.x - 8, top: n.y + h / 2 - 8 }}>?</div>}
      {n.kind === 'event' && <><div className="timeout" style={{ left: n.x - 8, top: n.y + 12 }}>⧗</div>
        {terms(n).filter((t) => t.dir === 'out' && !t.port.endsWith(':b')).map((t) => <div key={t.port} className="given" style={{ left: n.x + 9, top: t.y - 8 }}>{t.port.split(':')[0]}</div>)}</>}
      {hasFrames(n) && (
        <div className="frame-bar" style={{ left: n.x + w / 2, top: n.y - 13 }} onPointerDown={(e) => e.stopPropagation()}>
          <button onClick={() => show(f - 1)}>‹</button>
          {n.kind === 'event' ? <button className="event-name" title="What this frame waits for" onClick={(e) => openMenu(e, eventMenu(n))}>{f}: {event} ▾</button> : n.kind === 'sequence' ? <span>{f} of 0..{list.length - 1}</span> : <input value={list[f] ?? ''} size={Math.max(6, (list[f] ?? '').length)} onKeyDown={(e) => e.stopPropagation()} title="The values this frame is for: 1, 2, 5..9, Default"
            onChange={(e) => { const v = e.target.value; edit((d) => E.setProps(d, n.id, { frames: list.map((q, k) => (k === f ? v : q)) }), `frame${n.id}${f}`) }} />}
          <button onClick={() => show(f + 1)}>›</button>
        </div>
      )}
      {children}
      {n.stop && <Stop x={n.x} y={n.y} />}
      {(n.tunnels ?? []).map((t) => <TunnelView key={t.id} n={n} id={t.id} />)}
      {terms(n).map((t) => <Terminal key={t.dir + t.port} t={t} n={n} />)}
      <div className="corner" style={{ left: n.x + w - 6, top: n.y + h - 6 }} onPointerDown={(e) => grab(e, n.id, 'size')} />
    </>
  )
}

/** Takes hold of a tunnel: a click selects it, a move takes it along its border. */
function slide(e: RPointer, node: string, id: string) {
  const n = get().doc.nodes.find((q) => q.id === node)!, y = tunnelY(n, n.tunnels!.find((q) => q.id === id)!), from = toWorld(e.clientX, e.clientY).y
  let moved = false
  set({ selected: new Set([E.tunnelKey(node, id)]) })
  follow((m) => {
    moved ||= Math.abs(m.clientY - e.clientY) > 3
    if (moved && !get().running) edit((d) => { const q = E.slideTunnel(d, node, id, y + toWorld(m.clientX, m.clientY).y - from); return m.altKey ? q : E.straightTunnel(q, node, id) }, `tunnel${id}`)
  }, () => {})
}

function TunnelView({ n, id }: { n: Node; id: string }) {
  const t = n.tunnels!.find((q) => q.id === id)!
  const type = use((s) => s.types[`${n.id}:${id}:${t.kind === 'shift' ? 'get' : 'b'}`])
  const whole = use((s) => (n.kind !== 'case' && n.kind !== 'event') || t.kind === 'in' || t.default || frames(n).every((_, f) => s.doc.wires.some((w) => w.parent === n.id && w.frame === f && w.to.port === `${id}:a`)))
  const y = n.y + tunnelY(n, t), c = look(type).colour, w = size(n).w
  const chosen = use((s) => s.selected.has(E.tunnelKey(n.id, id))) ? 'chosen' : ''
  const menu = (e: React.MouseEvent) => openMenu(e, tunnelMenu(n, `${id}:`).slice(1))
  const hold = { onPointerDown: (e: RPointer) => { if (e.button === 0) { e.stopPropagation(); slide(e, n.id, id) } }, onContextMenu: menu, 'data-tunnel': id, 'data-node': n.id }, tip = 'Drag it up or down. Right-click for its kinds.'
  if (t.kind === 'shift') return <>{[w - 8, ...Array(1 + (t.more ?? 0)).fill(-8)].map((x, k) => <div key={k} className={`shift ${chosen}`} style={{ left: n.x + x, top: y - 9 + 18 * Math.max(0, k - 1), borderColor: c, color: c }} {...hold} title={`Shift register${k > 1 ? `: ${k} turns ago` : ''}. ${tip}`}>{k ? '▼' : '▲'}</div>)}</>
  const x = n.x + (t.kind === 'in' ? -6 : w - 6), kind = t.index ? 'indexing' : t.join ? 'concatenating' : isLoop(n) && t.kind === 'out' ? 'last value' : ''
  return <>
    <div className={`tunnel ${t.index || t.join ? 'index' : ''} ${whole ? '' : 'part'} ${chosen}`} style={{ left: x, top: y - 6, borderColor: c, background: whole && !t.index && !t.join ? c : undefined, color: c }} {...hold} title={`Tunnel${kind && `: ${kind}`}${t.when ? ', conditional' : ''}. ${tip}`}>{t.index ? '[]' : t.join ? '+' : ''}</div>
    {t.when && <div className={`tunnel when ${chosen}`} style={{ left: x, top: y + 8 }} {...hold} title="Only turns with True here count">?</div>}
  </>
}

/** One diagram: its structures with what is in them, wires, then nodes. */
function Layer({ at, nodes, wires, grab }: { at: At; nodes: Node[]; wires: Wire[]; grab: (e: RPointer, id: string, how?: 'size') => void }) {
  const own = nodes.filter((n) => same(home(n), at))
  const ends = useMemo(() => {
    const m = new Map<string, Term>()
    const owner = at.parent ? nodes.find((n) => n.id === at.parent) : undefined
    for (const n of [...own, ...(owner ? [owner] : [])]) for (const t of terms(n, at.frame)) if (same(t.at, at)) m.set(t.dir + key(t), t)
    return m
  }, [nodes, at.parent, at.frame])
  return (
    <>
      {own.filter(isStructure).map((n) => (
        <Structure key={n.id} n={n} grab={grab}>
          <Layer at={{ parent: n.id, frame: hasFrames(n) ? n.show ?? 0 : 0 }} nodes={nodes} wires={wires} grab={grab} />
        </Structure>
      ))}
      <svg className="wires">
        {wires.filter((w) => same(home(w), at)).map((w) => {
          const a = ends.get('out' + key(w.from)), b = ends.get('in' + key(w.to))
          return a && b ? <WireView key={w.id} w={w} a={a} b={b} /> : null
        })}
      </svg>
      {own.filter((n) => !isStructure(n)).map((n) => <Fragment key={n.id}><NodeView n={n} grab={grab} /></Fragment>)}
    </>
  )
}

export function deleteSelected() {
  const ids = get().selected
  if (!ids.size) return
  edit((d) => E.remove(d, ids))
  set({ selected: new Set() })
}
export function copySelected() {
  edit((d) => {
    const [next, ids] = E.duplicate(d, new Set([...get().selected].filter((id) => d.nodes.some((n) => n.id === id))))
    set({ selected: ids })
    return ids.size ? next : d
  })
}

/** Where something is that must be found: a block with its name, or the middle of a wire. */
function spot(d: Doc, id: string) {
  const n = d.nodes.find((q) => q.id === id)
  if (n) return { x: n.x, y: n.y - 17, w: size(n).w, h: size(n).h + 17 }
  const w = d.wires.find((q) => q.id === id), e = w && E.wireEnds(d, w)
  if (!e) return
  const p = route(e[0], e[1], w.bend), k = Math.floor((p.length - 1) / 2)
  return { x: (p[k][0] + p[k + 1][0]) / 2 - 12, y: (p[k][1] + p[k + 1][1]) / 2 - 12, w: 24, h: 24 }
}

/** The wire being drawn, or the box around a new structure or selection. */
type Rubber = { x: number; y: number; w: number; h: number; draws: boolean }

export function DiagramView() {
  const doc = use((s) => s.doc)
  const wiring = use((s) => s.wiring)
  const drawing = use((s) => s.drawing)
  const tool = use((s) => s.tool), placing = use((s) => s.placing), grid = use((s) => s.grid)
  const host = useRef<HTMLDivElement>(null)
  const [view, setView] = useState({ x: 20, y: 20, k: 1 })
  const [mouse, setMouse] = useState({ x: 0, y: 0 })
  const [rubber, setRubber] = useState<Rubber | null>(null)
  const viewNow = useRef(view)
  viewNow.current = view

  useLayoutEffect(() => {
    toWorld = (x, y) => {
      const r = host.current!.getBoundingClientRect(), v = viewNow.current
      return { x: (x - r.left - v.x) / v.k, y: (y - r.top - v.y) / v.k }
    }
    toPage = (x, y) => {
      const r = host.current!.getBoundingClientRect(), v = viewNow.current
      return { x: x * v.k + v.x + r.left, y: y * v.k + v.y + r.top }
    }
    const el = host.current!
    const wheel = (e: WheelEvent) => {
      e.preventDefault()
      const r = el.getBoundingClientRect()
      setView((v) => {
        if (!e.ctrlKey && !e.metaKey) return { ...v, x: v.x - e.deltaX, y: v.y - e.deltaY }
        const k = Math.max(0.25, Math.min(3, v.k * Math.exp(-e.deltaY * 0.01)))
        const mx = e.clientX - r.left, my = e.clientY - r.top
        return { k, x: mx - ((mx - v.x) * k) / v.k, y: my - ((my - v.y) * k) / v.k }
      })
    }
    el.addEventListener('wheel', wheel, { passive: false })
    return () => el.removeEventListener('wheel', wheel)
  }, [])
  const fit = (all = get().doc.nodes) => {
    all = all.filter((n) => n.kind !== 'decor')
    const r = host.current!.getBoundingClientRect()
    if (!all.length || !r.width) return setView({ x: 20, y: 20, k: 1 })
    const x0 = Math.min(...all.map((n) => n.x)), y0 = Math.min(...all.map((n) => n.y)) - 20
    const x1 = Math.max(...all.map((n) => n.x + size(n).w)), y1 = Math.max(...all.map((n) => n.y + size(n).h)) + 20
    // Not under the palette, if that is at the right.
    const p = document.querySelector('.palette:not(.helper)')?.getBoundingClientRect(), room = p && p.left > r.left + r.width / 2 ? p.left - r.left + 10 : r.width
    const k = Math.min(1, (room - 40) / (x1 - x0), (r.height - 40) / (y1 - y0))
    setView({ k, x: 20 - x0 * k, y: 20 - y0 * k })
  }
  /** About the middle of the window; 0 shows all of the program. */
  const zoom = (by: number) => {
    if (!by) return fit()
    const r = host.current!.getBoundingClientRect(), mx = r.width / 2, my = r.height / 2
    setView((v) => { const k = Math.max(0.25, Math.min(3, v.k * by)); return { k, x: mx - ((mx - v.x) * k) / v.k, y: my - ((my - v.y) * k) / v.k } })
  }
  const found = useFound(), lit = found.id ? spot(doc, found.id) : undefined
  useEffect(() => {
    const f = (e: Event) => zoom((e as CustomEvent<number>).detail)
    // Found from the front panel: into view, if it is not already.
    const go = (e: Event) => {
      const n = spot(get().doc, (e as CustomEvent<string>).detail)
      if (!n) return
      const whole = host.current!.getBoundingClientRect(), s = n
      // Above the list of problems, if that is there.
      const r = { width: whole.width, height: Math.max(160, Math.min(whole.bottom, document.querySelector('.notice')?.getBoundingClientRect().top ?? Infinity) - whole.top) }
      setView((v) => {
        const x = v.x + (n.x + s.w / 2) * v.k, y = v.y + (n.y + s.h / 2) * v.k
        return x > 60 && x < r.width - 60 && y > 60 && y < r.height - 60 ? v : { ...v, x: v.x + r.width / 2 - x, y: v.y + r.height / 2 - y }
      })
    }
    const see = (e: Event) => fit((e as CustomEvent<Node[]>).detail)
    addEventListener('klab-zoom', f)
    addEventListener('klab-see', see)
    addEventListener('klab-found', go)
    return () => { removeEventListener('klab-zoom', f); removeEventListener('klab-see', see); removeEventListener('klab-found', go) }
  }, [])
  // A tool dragged here from the palette's own window.
  useEffect(() => {
    const carry = (e: Event) => {
      const { e: tool, x, y, drop } = (e as CustomEvent<Carry>).detail, p = toWorld(x, y), r = host.current!.getBoundingClientRect()
      const on = x > r.left && x < r.right && y > r.top && y < r.bottom
      if (isStructure(tool)) return set({ wiring: null, placing: null, drawing: on ? tool.kind : null })
      // Dropped from the palette's own window: one, and the hand is empty.
      if (on && drop) return put(tool, p), set({ placing: null })
      setMouse(p)
      if (!on || get().placing?.title !== tool.title) set({ wiring: null, drawing: null, placing: on ? tool : null })
    }
    addEventListener('klab-carry', carry)
    return () => removeEventListener('klab-carry', carry)
  }, [])
  // A program just opened: show all of it.
  const saved = use((s) => s.saved)
  useEffect(() => fit(), [saved.nodes.length && saved.nodes[0].id])

  const grab = useRef((e: RPointer, id: string, how?: 'size') => {
    if (e.button !== 0 || get().drawing || get().placing) return
    e.stopPropagation()
    // A wire in hand goes to the terminal that is lit.
    const { wiring: held, aim } = get()
    if (held && aim?.node === id && aim.dir !== held.dir) return touchTerm(aim)
    let ids = get().selected
    if (e.shiftKey) {
      ids = new Set(ids)
      if (!ids.delete(id)) ids.add(id)
    } else if (!ids.has(id)) ids = new Set([id])
    set({ selected: ids, wiring: null })
    const from = toWorld(e.clientX, e.clientY)
    let first = get().doc, took = id, all = ids
    let moving = E.descendants(first, new Set(first.nodes.filter((n) => ids.has(n.id)).map((n) => n.id)))
    const copies = e.shiftKey && how !== 'size'
    const step = `drag${Math.random()}`
    let moved = false
    follow((m) => {
      const p = toWorld(m.clientX, m.clientY)
      if (!moved && Math.abs(p.x - from.x) + Math.abs(p.y - from.y) < 4) return
      // The one taken hold of lands on the grid; the others keep their places beside it.
      // Shift and drag: the blocks stay, and copies of them come along.
      if (!moved && copies) {
        const of = [...new Set([...get().selected, id])].filter((q) => first.nodes.some((n) => n.id === q))
        const [next, made] = E.duplicate(first, new Set(of), 0)
        took = [...made][of.indexOf(id)] ?? id
        all = made
        first = next
        edit(() => next, step)
        moving = E.descendants(first, made)
        set({ selected: made })
      }
      const held = first.nodes.find((q) => q.id === took)!, far = how === 'size' ? { x: held.x + size(held).w, y: held.y + size(held).h } : held
      const on = get().grid && !m.altKey
      const dx = on ? E.toGrid(far.x, p.x - from.x) : snap(p.x - from.x), line = how === 'size' ? 0 : E.lineOf(held)
      let dy = on ? E.toGrid(far.y + line, p.y - from.y) : snap(p.y - from.y)
      moved = true
      if (how === 'size') edit((d) => E.follow(first, E.change(d, id, () => { const n = first.nodes.find((q) => q.id === id)!; const s = size(n); return { w: Math.max(100, s.w + dx), h: Math.max(60, s.h + dy) } })), step)
      else {
        const put = (d: Doc) => ({ ...d, nodes: d.nodes.map((n) => { const o = moving.has(n.id) && first.nodes.find((q) => q.id === n.id); return o ? { ...n, x: o.x + dx, y: o.y + dy } : n }) })
        // A wire that is nearly straight becomes so; Alt leaves it.
        if (!m.altKey) dy += E.pull(put(first), moving)
        edit((d) => E.follow(first, put(d)), step)
      }
    }, () => {
      if (moved) edit((d) => layWires(how === 'size' ? d : E.settle(d, all)), step)
    })
  }).current

  const down = (e: RPointer) => {
    const p = toWorld(e.clientX, e.clientY)
    if (e.button === 1) {
      const v = view
      return follow((m) => setView({ ...v, x: v.x + m.clientX - e.clientX, y: v.y + m.clientY - e.clientY }), () => {})
    }
    if (e.button !== 0) return
    ;(document.activeElement as HTMLElement | null)?.blur()
    if (placing) return put(placing, p)
    // A click on an empty place ends the wire there: it stays, broken, as in LabVIEW.
    if (wiring) return wiring.dir === 'out' ? endLoose(wiring, p) : set({ wiring: null })
    const kind = drawing
    let box: Rubber = { x: p.x, y: p.y, w: 0, h: 0, draws: !!kind }
    follow((m) => {
      const q = toWorld(m.clientX, m.clientY)
      box = { ...box, x: Math.min(p.x, q.x), y: Math.min(p.y, q.y), w: Math.abs(q.x - p.x), h: Math.abs(q.y - p.y) }
      setRubber(box)
    }, () => {
      setRubber(null)
      if (kind) {
        if (box.w < 20) box = { ...box, w: 320, h: 220 }
        if (get().grid) {
          const x = box.x + E.toGrid(box.x, 0), y = box.y + E.toGrid(box.y, 0)
          box = { ...box, x, y, w: box.w + E.toGrid(x + box.w, 0), h: box.h + E.toGrid(y + box.h, 0) }
        }
        edit((d) => { const [next, n] = E.addStructure(d, kind, box); set({ selected: new Set([n.id]), drawing: null }); return next })
        return
      }
      const d = get().doc
      const inBox = (n: Node) => n.x < box.x + box.w && n.x + size(n).w > box.x && n.y < box.y + box.h && n.y + size(n).h > box.y
      const whole = (n: Node) => n.x > box.x && n.y > box.y && n.x + size(n).w < box.x + box.w && n.y + size(n).h < box.y + box.h
      set({ selected: new Set(box.w + box.h < 5 ? [] : d.nodes.filter((n) => E.visible(d, n) && (isStructure(n) ? whole(n) : inBox(n))).map((n) => n.id)) })
    })
  }
  const line = wiring && (wiring.dir === 'out' ? route(wiring, mouse) : route(mouse, wiring))
  return (
    <div ref={host} className={`diagram tool-${tool} ${grid ? 'grid' : ''} ${drawing ? 'drawing' : ''} ${wiring || placing ? 'wiring' : ''}`} onPointerDown={down}
      onPointerMove={(e) => { if (wiring || placing) setMouse(toWorld(e.clientX, e.clientY)); aimAt(e) }}
      onPointerLeave={() => { if (get().aim) set({ aim: null }) }}
      onPointerUp={(e) => { const { wiring: held, aim } = get(); if (held && aim && aim.dir !== held.dir && e.button === 0) return touchTerm(aim); if (get().placing && e.button === 0) put(get().placing!, toWorld(e.clientX, e.clientY)) }}
      onPointerDownCapture={(e) => {
        const p = toWorld(e.clientX, e.clientY)
        setMouse(p)
        if (tool === 'auto' || e.button !== 0 || placing || drawing || (e.target as Element).closest('.zoom, input, textarea, .frame-bar')) return
        if (useTool(e, p, { grab: (id) => grab(e, id), slide: (node, t) => slide(e, node, t), touch: touchTerm, pan: () => { const v = view; follow((m) => setView({ ...v, x: v.x + m.clientX - e.clientX, y: v.y + m.clientY - e.clientY }), () => {}) } })) e.stopPropagation()
      }}
      onContextMenu={(e) => {
        // The first right click lets go of what is held.
        if (drawing || placing) return e.preventDefault(), set({ wiring: null, drawing: null, placing: null })
        const at = toWorld(e.clientX, e.clientY)
        // With a wire in hand: what can end it here.
        if (wiring) {
          const held = wiring, end = (what: 'constant' | 'control' | 'indicator') => () => { set({ wiring: null }); create(held, what, at) }
          return openMenu(e, [
            ...(held.dir === 'out' ? [{ text: 'Create an indicator here', do: end('indicator') }] : [{ text: 'Create a control here', off: !creatable(held.type), do: end('control') }, { text: 'Create a constant here', off: !creatable(held.type), do: end('constant') }]),
            ...(held.dir === 'out' ? [{ text: 'End the wire here', do: () => endLoose(held, at) }] : []),
            null, { text: 'Let go of the wire', do: () => set({ wiring: null }) },
          ])
        }
        // In the app the palette itself comes to the pointer, as a window that may reach beyond this one. With Shift: the menu, here.
        if (inApp && !e.shiftKey) { e.preventDefault(); return void toolsWindow('summon') }
        openMenu(e, [
          ...palette(false, (q) => { if (!isStructure({ kind: q.kind })) return put(q, at); edit((d) => { const [next, n] = E.addStructure(d, q.kind, { x: at.x, y: at.y, w: 320, h: 220 }); set({ selected: new Set([n.id]) }); return next }) }), null,
          { text: 'Create sub-VI from selection', off: !get().selected.size, do: createSub }, { text: 'Select all', do: () => set({ selected: new Set(get().doc.nodes.map((n) => n.id)) }) },
          { text: 'Clean up the diagram', do: () => { edit(cleanUp); requestAnimationFrame(() => fit()) } }, { text: 'Show all of the program', do: () => fit() }, { text: 'Snap to grid', ticked: grid, do: toggleGrid },
        ])
      }}
      style={{ backgroundPosition: `${view.x}px ${view.y}px`, backgroundSize: Array(2).fill(`${E.gridStep * (view.k < 0.6 ? 2 : 1) * view.k}px`).join(' ') }}>
      <div className="world" style={{ transform: `translate(${view.x}px,${view.y}px) scale(${view.k})`, ['--z' as string]: 1 / view.k }}>
        <Layer at={{ parent: null, frame: 0 }} nodes={doc.nodes} wires={doc.wires} grab={grab} />
        {lit && <Beacon key={found.turn} x={lit.x} y={lit.y} w={lit.w} h={lit.h} k={view.k} />}
        {line && <svg className="wires rubber"><path d={'M' + line.map((p) => p.join(' ')).join('L')} /></svg>}
        {placing && <div className="ghost" style={{ left: mouse.x - 18, top: mouse.y - 14, color: placing.colour, borderColor: placing.colour }}>{hasPicture(placing.title) || hasPicture(placing.kind) ? <Picture kind={placing.kind} title={placing.title} /> : placing.symbol}</div>}
        {rubber && <div className={`box ${rubber.draws ? 'draws' : ''}`} style={{ left: rubber.x, top: rubber.y, width: rubber.w, height: rubber.h }} />}
      </div>
      <div className="zoom" onPointerDown={(e) => e.stopPropagation()}>
        <button onClick={() => zoom(1 / 1.25)} data-tip="Zoom out|Ctrl+−" aria-label="Zoom out">−</button>
        <button className="percent" onClick={() => zoom(1 / view.k)} data-tip="Actual size" aria-label="Actual size">{Math.round(view.k * 100)}%</button>
        <button onClick={() => zoom(1.25)} data-tip="Zoom in|Ctrl+=. Also: pinch, or Ctrl and the mouse wheel." aria-label="Zoom in">+</button>
        <button onClick={() => fit()} data-tip="Show all of the program|Ctrl+0" aria-label="Show all"><Icon name="fit" /></button>
      </div>
      <ToolBox />
      
      {!doc.nodes.length && <p className="hint">Right-click for everything you can put here, or pick it from the floating palette (Ctrl+K).</p>}
      {drawing && <p className="hint">Drag a box for the {spec(drawing).title}. What is inside it goes into it.</p>}
    </div>
  )
}

