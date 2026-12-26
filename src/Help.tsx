// LabVIEW's Context Help: a small window that tells what the thing under the
// pointer is, with its inputs at the left and its outputs at the right.
import { type PointerEvent as RPointer, useEffect, useState } from 'react'
import { brief } from './Diagram'
import { about } from './describe'
import { Icon } from './icons'
import { inApp, role } from './link'
import { type Node, type Port, inputs, look, outputs, spec, typeName } from './model'
import { Picture, hasPicture } from './pictures'
import { toggleHelp, use, useLive } from './store'
import { insides, portsOf } from './subvi'
import { entries } from './Toolbars'
import { hitOf } from './Tools'

type At = { node?: string; wire?: string; port?: string; /** A tool that is not on the diagram yet. */ kind?: string; sub?: string }
const nameOf = (n: Node | undefined) => (n ? n.label || n.ports?.title || spec(n.kind).title : '?')
const a = (t: string) => `${/^[aeiou]/i.test(t) ? 'an' : 'a'} ${t}`
const placeKey = `klab-help-place-${role}`
const WIDTH = 330

export function Help() {
  const [at, setAt] = useState<At>({})
  // From the right and the bottom, so that it stays at the side when the window changes.
  const [spot, setSpot] = useState<{ r: number; b: number }>(() => { try { return JSON.parse(localStorage.getItem(placeKey)!) ?? { r: role === 'diagram' && !inApp ? 214 : 14, b: 78 } } catch { return { r: role === 'diagram' && !inApp ? 214 : 14, b: 78 } } })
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
  const value = (k: string) => (live && k in live && !['board', 'serial', 'err'].includes(types[k]) ? <output> = {brief(live[k])}</output> : null)
  if (wire) {
    const k = `${wire.from.node}:${wire.from.port}`, wrong = problems.find((p) => p.wire === wire.id)?.message
    title = 'Wire'
    body = <><p><i className="line" style={{ background: look(types[k]).colour }} />Carries {types[k] ? a(typeName(types[k])) : 'nothing yet'}{value(k)}, from {nameOf(find(wire.from.node))} to {nameOf(find(wire.to.node))}.</p>{wrong && <p className="wrong">{wrong}</p>}</>
  } else if (n) {
    const s = spec(n.kind), wrong = problems.find((p) => p.node === n.id && n.id)?.message, symbol = entries.find((e) => e.kind === n.kind)?.symbol ?? s.symbol
    title = nameOf(n)
    const row = (p: Port, dir: 'in' | 'out') => {
      const w = dir === 'in' ? doc.wires.find((q) => q.to.node === n.id && q.to.port === p.name) : undefined
      const from = dir === 'out' ? `${n.id}:${p.name}` : w && `${w.from.node}:${w.from.port}`
      const type = (from && types[from]) || (p.type === 'rep' ? n.props.rep : p.type === 'given' ? n.props.type : p.type), own = n.inputs[p.name] ?? p.default
      const must = dir === 'in' && !('default' in p), l = look(type)
      return (
        <div key={dir + p.name} className={`${dir} ${at.port === dir + p.name ? 'here' : ''}`}>
          <span>{must ? <b>{p.label ?? p.name}</b> : p.label ?? p.name}{from ? value(from) : own != null && <output> ({p.choices?.[own] ?? brief(own)})</output>}<small>{typeName(type)}</small></span>
          <i className="line" style={{ background: l.colour, height: Math.min(5, l.width + 0.6) }} />
        </div>
      )
    }
    const ins = inputs(n), outs = outputs(n)
    body = (
      <>
        {!s.panel && ins.length + outs.length > 0 && <div className="ports"><div>{ins.map((p) => row(p, 'in'))}</div><strong>{n.kind === 'subvi' ? n.ports?.title ?? 'Sub-VI' : hasPicture(n.kind) ? <Picture kind={n.kind} size={44} /> : symbol}</strong><div>{outs.map((p) => row(p, 'out'))}</div></div>}
        {nameOf(n) !== s.title && n.kind !== 'subvi' && <p><small>{s.title}</small></p>}
        {about[n.kind] && <p>{about[n.kind]}</p>}
        {s.panel && n.id && <p>{role === 'panel' ? 'Double-click its name to go to it on the Block Diagram.' : 'Double-click to go to it on the Front Panel.'}</p>}
        {insides[n.kind] && <p>Double-click it on the diagram to look inside and change it.</p>}
        {n.stop && <p>The program pauses before this.</p>}
        {ins.some((p) => !('default' in p)) && !s.panel && <p><small><b>Bold</b> inputs must be wired.</small></p>}
        {wrong && <p className="wrong">{wrong}</p>}
      </>
    )
  }
  const p = keep(spot)
  return (
    <aside className="palette helper" style={{ right: p.r, bottom: p.b, width: WIDTH }} aria-label="Help" onPointerDown={(e) => e.stopPropagation()}>
      <div className="top" onPointerDown={drag}><b>{title}</b><button aria-label="Close the help" onClick={() => toggleHelp(false)}>✕</button></div>
      <div className="told">{body}</div>
    </aside>
  )
}
export function HelpButton() {
  const on = use((s) => s.help)
  return <button className={on ? 'on' : ''} aria-pressed={on} onClick={() => toggleHelp()} data-tip="Help window|Tells what you point at, with its inputs and outputs. Ctrl+H" aria-label="Help window"><Icon name="help" /></button>
}
