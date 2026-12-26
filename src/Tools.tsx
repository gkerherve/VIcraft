// The toolbox: what the mouse does on the diagram. "Automatic" does the usual
// thing for whatever is under it; the others always do the one thing.
import { type PointerEvent as RPointer, useEffect, useState } from 'react'
import * as E from './edit'
import { Icon } from './icons'
import { type Node, type Port, type Term, type Wire, inputs, isConst, isStructure, outputs, spec, terms, typeName } from './model'
import { brief } from './Diagram'
import { type Tool, get, say, set, setProbes, setTool, toggleBreak, use, useLive } from './store'

export const tools: [Tool, string, string, string][] = [
  ['auto', 'cursor', 'Automatic', 'Selects, moves and wires, whichever suits what you point at.'],
  ['select', 'select', 'Select and move', 'Takes hold of blocks anywhere, also at their terminals.'],
  ['wire', 'wire', 'Wire', 'Click a block, then another: they are wired at the nearest terminals. Click a wire to branch off it.'],
  ['hand', 'hand', 'Move the view', 'Drag the whole diagram.'],
  ['ask', 'ask', 'What is this?', 'Point at a block or a wire: what it is, its terminals, and their values.'],
  ['probe', 'probe', 'Probe', 'Click a wire to watch its value. Click again to stop.'],
  ['break', 'break', 'Breakpoint', 'Click a block: the program pauses just before it. Click again to take it off.'],
]

export function ToolBox() {
  const tool = use((s) => s.tool)
  return (
    <div className="zoom tools" role="toolbar" aria-label="Tools" onPointerDown={(e) => e.stopPropagation()}>
      {tools.map(([t, icon, name, help], k) => <button key={t} className={tool === t ? 'on' : ''} aria-pressed={tool === t} aria-label={name} data-tip={`${name}|${help}|${k ? `Key ${k + 1}, or Tab for the next tool. Escape goes back to Automatic.` : 'Key 1 or Escape. Tab picks a tool by hand.'}`} onClick={() => setTool(t)}><Icon name={icon} /></button>)}
    </div>
  )
}

/** What of the program is under the pointer. */
type Hit = { node?: Node; wire?: Wire; term?: Term }
export function hitOf(target: EventTarget | null): Hit {
  const el = target as Element, d = get().doc
  const at = el.closest?.('[data-term], [data-node], [data-wire]')
  if (!at) return {}
  const wire = at.getAttribute('data-wire')
  if (wire) return { wire: d.wires.find((w) => w.id === wire) }
  const id = at.getAttribute('data-node'), node = d.nodes.find((n) => n.id === id)
  const port = at.getAttribute('data-term')
  return { node, term: port && node ? terms(node).find((t) => t.port === port && t.dir === at.getAttribute('data-dir')) : undefined }
}
const nearest = (list: Term[], p: { x: number; y: number }) => list.sort((a, b) => Math.hypot(a.x - p.x, a.y - p.y) - Math.hypot(b.x - p.x, b.y - p.y))[0]

/** A press with one of the special tools. True if it is dealt with. */
export function useTool(e: RPointer, p: { x: number; y: number }, does: { grab(id: string): void; pan(): void; touch(t: Term): void }): boolean {
  const { tool, doc, wiring } = get(), hit = hitOf(e.target)
  if (tool === 'hand') return does.pan(), true
  if (tool === 'select') return hit.node && hit.term && !isStructure(hit.node) ? (does.grab(hit.node.id), true) : false
  if (tool === 'ask') return true
  if (tool === 'wire') {
    if (hit.term) return false
    if (hit.wire) {
      const ends = E.wireEnds(doc, hit.wire)
      if (ends && wiring?.dir !== 'out') does.touch(ends[0])
      return true
    }
    if (hit.node) {
      const all = terms(hit.node)
      const t = nearest(wiring ? all.filter((t) => t.dir !== wiring.dir) : all, p)
      if (t) does.touch(t)
      return true
    }
    return false
  }
  if (tool === 'probe') {
    const from = hit.wire?.from ?? (hit.term?.dir === 'in' ? doc.wires.find((w) => w.to.node === hit.term!.node && w.to.port === hit.term!.port)?.from : hit.term)
      ?? (hit.node && !isStructure(hit.node) && outputs(hit.node)[0] ? { node: hit.node.id, port: outputs(hit.node)[0].name } : undefined)
    if (from) {
      const k = `${from.node}:${from.port}`, now = get().probes
      setProbes(now.includes(k) ? now.filter((q) => q !== k) : [...now, k])
    }
    return true
  }
  if (tool === 'break') {
    const n = hit.node ?? doc.nodes.find((q) => q.id === hit.wire?.to.node)
    if (n && isConst(n)) say('A constant does nothing by itself, so the program cannot pause there. Put the breakpoint on the block it is wired to.')
    else if (n) toggleBreak(n.id)
    return true
  }
  return false
}

const nameOf = (n: Node | undefined) => (n ? n.label || n.ports?.title || spec(n.kind).title : '?')

/** Tells about what the pointer is on, while the "?" tool is picked. */
export function Asked() {
  const [at, setAt] = useState<Hit>({})
  const doc = use((s) => s.doc), types = use((s) => s.types), problems = use((s) => s.problems)
  const live = useLive((l) => l.wires)
  useEffect(() => {
    const over = (e: PointerEvent) => { const h = hitOf(e.target); if (h.node || h.wire) setAt(h) }
    addEventListener('pointerover', over)
    return () => removeEventListener('pointerover', over)
  }, [])
  const node = doc.nodes.find((n) => n.id === at.node?.id), wire = doc.wires.find((w) => w.id === at.wire?.id)
  const find = (id: string) => doc.nodes.find((n) => n.id === id)
  if (!node && !wire) return <div className="asked"><p>Point at a block or a wire.</p></div>
  const wrong = problems.find((p) => (node ? p.node === node.id : p.wire === wire!.id))?.message
  const value = (k: string) => (live && k in live ? <output>{brief(live[k])}</output> : null)
  if (wire) {
    const k = `${wire.from.node}:${wire.from.port}`
    return <div className="asked"><h4>Wire</h4><p>Carries {types[k] ? `${/^[aeiou]/i.test(typeName(types[k])) ? 'an' : 'a'} ${typeName(types[k])}` : 'nothing yet'}, from {nameOf(find(wire.from.node))} to {nameOf(find(wire.to.node))}.</p>{live && k in live && <p>Last value: {value(k)}</p>}{wrong && <p className="wrong">{wrong}</p>}</div>
  }
  const n = node!, s = spec(n.kind)
  const row = (p: Port, dir: 'in' | 'out') => {
    const w = dir === 'in' ? doc.wires.find((q) => q.to.node === n.id && q.to.port === p.name) : undefined
    const from = dir === 'out' ? `${n.id}:${p.name}` : w && `${w.from.node}:${w.from.port}`
    const own = n.inputs[p.name] ?? p.default
    return <tr key={dir + p.name}><td>{dir === 'in' ? '→' : '←'}</td><th>{p.label ?? p.name}</th><td>{typeName((from && types[from]) || (p.type === 'rep' ? n.props.rep : p.type === 'given' ? n.props.type : p.type))}</td>
      <td>{from ? value(from) : own != null ? <output>{brief(own)}</output> : <i>not wired</i>}</td></tr>
  }
  const list = [...inputs(n).map((p) => row(p, 'in')), ...outputs(n).map((p) => row(p, 'out'))]
  const about = ({ while: 'Repeats what is inside until its stop terminal gets True.', for: 'Repeats what is inside N times.', case: 'Runs one of its frames, chosen by the value at “?”.', sequence: 'Runs its frames one after the other.', event: 'Waits for a change of a control or for the timeout, then runs the frame for it.', subvi: 'A block with a program of its own. Double-click it to open it.' } as Record<string, string>)[n.kind]
    ?? (s.panel ? `${s.panel === 'control' ? 'A control' : 'An indicator'} on the Front Panel.` : '')
  return (
    <div className="asked">
      <h4>{nameOf(n)}{nameOf(n) !== s.title && <small> {s.title}</small>}</h4>
      {about && <p>{about}</p>}
      {n.stop && <p>The program pauses before this.</p>}
      {list.length > 0 && <table><tbody>{list}</tbody></table>}
      {wrong && <p className="wrong">{wrong}</p>}
    </div>
  )
}
export const toolKey = (k: string) => { const t = tools[+k - 1]; if (t) setTool(t[0]); return !!t }
/** From one tool to the next; Automatic is left out, Escape goes back to it. */
export const nextTool = (by: number) => {
  const own = tools.slice(1).map((t) => t[0]), k = own.indexOf(get().tool)
  setTool(own[k < 0 ? (by > 0 ? 0 : own.length - 1) : (k + by + own.length) % own.length])
}
export const clearTool = () => { if (get().tool !== 'auto') setTool('auto'); set({ wiring: null }) }
