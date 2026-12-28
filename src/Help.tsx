// LabVIEW's Context Help: a small window that tells what the thing under the
// pointer is, with its inputs at the left and its outputs at the right.
import { type PointerEvent as RPointer, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { brief, fitting } from './Diagram'
import { about } from './describe'
import { Icon } from './icons'
import { inApp, onMac, role } from './link'
import { type Node, type Port, inputs, look, outputs, pin, spec, typeName } from './model'
import { Picture, hasPicture, isShape } from './pictures'
import { toggleHelp, use, useLive } from './store'
import { insides, portsOf } from './subvi'
import { entries } from './Toolbars'
import { hitOf } from './Tools'
import { tellHelp } from './toolsLink'

type At = { node?: string; wire?: string; port?: string; /** A tool that is not on the diagram yet. */ kind?: string; sub?: string }
const nameOf = (n: Node | undefined) => (n ? n.label || n.ports?.title || spec(n.kind).title : '?')
const a = (t: string) => `${/^[aeiou]/i.test(t) ? 'an' : 'a'} ${t}`
const placeKey = `klab-help-place-${role}`
const WIDTH = 330
/** The height of one name with its type, and the room for the wires. */
const ROW = 31, WIRE = 34

export function Help() {
  const [at, setAt] = useState<At>({})
  // From the right and the bottom, so that it stays at the side when the window changes.
  const [spot, setSpot] = useState<{ r: number; b: number }>(() => { try { return JSON.parse(localStorage.getItem(placeKey)!) ?? { r: role === 'diagram' ? 214 : 14, b: 78 } } catch { return { r: role === 'diagram' ? 214 : 14, b: 78 } } })
  const doc = use((s) => s.doc), types = use((s) => s.types), problems = use((s) => s.problems)
  const live = useLive((l) => l.wires)
  useEffect(() => {
    const over = (e: PointerEvent) => {
      const el = e.target as Element, tool = el.closest?.('[data-kind]'), widget = el.closest?.('[data-widget]')
      if (tool) return setAt({ kind: tool.getAttribute('data-kind')!, sub: tool.getAttribute('data-sub') ?? undefined })
      if (widget) return setAt({ node: widget.getAttribute('data-widget')! })
      const h = hitOf(el)
      if (h.node || h.wire) setAt({ node: h.node?.id, wire: h.wire?.id, port: h.term && h.term.dir + h.term.port })
    }
    // A tool in the palette's own window.
    const far = (e: Event) => setAt((e as CustomEvent<At>).detail)
    addEventListener('pointerover', over)
    addEventListener('klab-over', far)
    return () => { removeEventListener('pointerover', over); removeEventListener('klab-over', far) }
  }, [])
  // The terminal that is lit on the diagram, also while a wire is on its way to it.
  const aim = use((s) => s.aim), wiring = use((s) => s.wiring)
  useEffect(() => { if (aim) setAt({ node: aim.node, port: aim.dir + aim.port }) }, [aim])
  const keep = (p: { r: number; b: number }) => ({ r: Math.max(0, Math.min(innerWidth - 90, p.r)), b: Math.max(0, Math.min(innerHeight - 70, p.b)) })
  const drag = (e: RPointer<HTMLElement>) => {
    if (e.button !== 0 || (e.target as Element).closest('button')) return
    const el = e.currentTarget, x = e.clientX, y = e.clientY, from = spot
    el.setPointerCapture(e.pointerId)
    el.onpointermove = (m) => setSpot(keep({ r: from.r + x - m.clientX, b: from.b + y - m.clientY }))
    el.onpointerup = () => { el.onpointermove = null; el.onpointerup = null; setSpot((p) => (localStorage.setItem(placeKey, JSON.stringify(p)), p)) }
  }

  const find = (id?: string) => doc.nodes.find((n) => n.id === id)
  const wire = doc.wires.find((w) => w.id === at.wire)
  const part = at.sub ? doc.subs?.[at.sub] : undefined
  const n = find(at.node) ?? (at.kind ? ({ id: '', kind: at.kind, x: 0, y: 0, label: '', parent: null, frame: 0, inputs: {}, props: { ...spec(at.kind).props }, ports: part && portsOf(part) } as Node) : undefined)
  let title = 'Help', body = <p>Point at a block, a wire or a tool.</p>
  const value = (k: string) => (live && k in live && !['board', 'serial', 'task', 'err'].includes(types[k]) ? <output> = {brief(live[k])}</output> : null)
  if (wire) {
    const k = `${wire.from.node}:${wire.from.port}`, wrong = problems.find((p) => p.wire === wire.id)?.message
    title = 'Wire'
    body = <><p><i className="line" style={{ background: look(types[k]).colour }} />Carries {types[k] ? a(typeName(types[k])) : 'nothing yet'}{value(k)}, from {nameOf(find(wire.from.node))} to {nameOf(find(wire.to.node))}.</p>{wrong && <p className="wrong">{wrong}</p>}</>
  } else if (n) {
    const s = spec(n.kind), wrong = problems.find((p) => p.node === n.id && n.id)?.message, symbol = entries.find((e) => e.kind === n.kind)?.symbol ?? s.symbol
    title = nameOf(n)
    const source = (p: Port, dir: 'in' | 'out') => {
      const w = dir === 'in' ? doc.wires.find((q) => q.to.node === n.id && q.to.port === p.name) : undefined
      return dir === 'out' ? `${n.id}:${p.name}` : w && `${w.from.node}:${w.from.port}`
    }
    const typeOf = (p: Port, dir: 'in' | 'out') => types[source(p, dir) ?? ''] || (p.type === 'rep' ? n.props.rep : p.type === 'given' ? n.props.type : p.type)
    const row = (p: Port, dir: 'in' | 'out') => {
      const from = source(p, dir)
      const type = typeOf(p, dir), own = n.inputs[p.name] ?? p.default
      const must = dir === 'in' && !('default' in p)
      return (
        <div key={dir + p.name} className={`${dir} ${at.port === dir + p.name ? 'here' : ''}`}>
          <span>{must ? <b>{p.label ?? p.name}</b> : p.label ?? p.name}{from ? value(from) : own != null && <output> ({p.choices?.[own] ?? brief(own)})</output>}<small>{typeName(type)}</small></span>
        </div>
      )
    }
    const ins = inputs(n), outs = outputs(n), most = Math.max(ins.length, outs.length)
    // The block is a square as on the diagram; the wires go from the names to its side.
    const high = Math.max(64, most * ROW), side = Math.max(58, most * 11)
    const lines = (ports: Port[], dir: 'in' | 'out') => (
      <svg width={WIRE} height={high} viewBox={`0 0 ${WIRE} ${high}`} fill="none" aria-hidden="true">
        {ports.map((q, k) => {
          const l = look(typeOf(q, dir)), from = (high - ports.length * ROW) / 2 + ROW * (k + 0.5), to = (high - side) / 2 + pin(side, k, ports.length, isShape(n.kind))
          // The outer ones turn nearest to the block, so that none crosses another.
          const half = Math.max(1, Math.floor((ports.length - 1) / 2)), turn = WIRE - 6 - Math.min(k, ports.length - 1 - k) * Math.min(8, (WIRE - 12) / half)
          const x = (v: number) => (dir === 'in' ? v : WIRE - v)
          const here = at.port === dir + q.name
          return <g key={q.name}>{here && <path d={`M${x(0)} ${from}H${x(turn)}V${to}H${x(WIRE)}`} className="glow" strokeWidth={10} strokeLinejoin="round" />}<path d={`M${x(0)} ${from}H${x(turn)}V${to}H${x(WIRE)}`} stroke={l.colour} strokeWidth={Math.min(5, l.width + 0.6)} strokeLinejoin="round" /></g>
        })}
      </svg>
    )
    const lit = aim && aim.node === n.id ? aim : null, carried = wiring && (types[`${wiring.node}:${wiring.port}`] ?? wiring.type), fits = !lit || fitting(wiring, lit, types)
    body = (
      <>
        {!s.panel && ins.length + outs.length > 0 && <div className="ports"><div>{ins.map((p) => row(p, 'in'))}</div>{lines(ins, 'in')}<strong className={isShape(n.kind) ? 'shape' : ''} style={{ width: side, height: side }}>{n.kind === 'subvi' ? n.ports?.title ?? 'Sub-VI' : hasPicture(n.kind) ? <Picture kind={n.kind} size={isShape(n.kind) ? side : side - 8} /> : symbol}</strong>{lines(outs, 'out')}<div>{outs.map((p) => row(p, 'out'))}</div></div>}
        {carried && lit && <p className={fits ? '' : 'wrong'}>{fits ? 'Your wire' : 'This does not fit: your wire'} {wiring!.dir === 'out' ? 'carries' : 'wants'} {a(typeName(carried))}.</p>}
        {nameOf(n) !== s.title && n.kind !== 'subvi' && <p><small>{s.title}</small></p>}
        {about[n.kind] && <p>{about[n.kind]}</p>}
        {s.panel && n.id && <p>{role === 'panel' ? 'Double-click it to go to its place on the Block Diagram.' : 'Double-click to go to it on the Front Panel.'}</p>}
        {insides[n.kind] && <p>Double-click it on the diagram to look inside and change it.</p>}
        {n.stop && <p>The program pauses before this.</p>}
        {ins.some((p) => !('default' in p)) && !s.panel && <p><small><b>Bold</b> inputs must be wired.</small></p>}
        {wrong && <p className="wrong">{wrong}</p>}
      </>
    )
  }
  // In the app it is a window of its own: this only makes what that shows.
  const made = useRef<HTMLDivElement>(null), last = useRef<{ at?: At; text?: string }>({})
  useLayoutEffect(() => {
    if (!made.current) return
    const html = made.current.innerHTML, fresh = last.current.at !== at && !!(at.node || at.wire || at.kind)
    if (!fresh && last.current.text === title + html) return
    last.current = { at, text: title + html }
    tellHelp({ from: role, fresh, title, html })
  })
  if (inApp) return <div ref={made} hidden>{body}</div>
  const p = keep(spot)
  return (
    <aside className="palette helper" style={{ right: p.r, bottom: p.b, width: WIDTH }} aria-label="Help" onPointerDown={(e) => e.stopPropagation()}>
      <div className="top" onPointerDown={drag}><b>{title}</b><button aria-label="Close the help" onClick={() => toggleHelp(false)}>✕</button></div>
      <div className="told">{body}</div>
    </aside>
  )
}
export function HelpButton() {
  if (onMac) return null
  return <HelpButtonHere />
}
function HelpButtonHere() {
  const on = use((s) => s.help)
  return <button className={on ? 'on' : ''} aria-pressed={on} onClick={() => toggleHelp()} data-tip="Help window|Tells what you point at, with its inputs and outputs. Ctrl+H" aria-label="Help window"><Icon name="help" /></button>
}
