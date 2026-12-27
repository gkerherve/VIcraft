// The toolbox: what the mouse does on the diagram. "Automatic" does the usual
// thing for whatever is under it; the others always do the one thing.
import { type PointerEvent as RPointer } from 'react'
import * as E from './edit'
import { Icon } from './icons'
import { type Node, type Term, type Wire, isConst, isStructure, outputs, terms } from './model'
import { type Tool, get, say, set, setProbes, setTool, toggleBreak, use } from './store'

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

/** The terminal of a block that a press at `p` means; with a wire in hand, one it can end at. */
export const nearestTo = (n: Node, p: { x: number; y: number }, wiring: Term | null): Term | null => nearest(terms(n).filter((t) => t.dir !== wiring?.dir), p) ?? null

/** A press with one of the special tools. True if it is dealt with. */
export function useTool(e: RPointer, p: { x: number; y: number }, does: { grab(id: string): void; slide(node: string, tunnel: string): void; pan(): void; touch(t: Term): void }): boolean {
  const { tool, doc, wiring } = get(), hit = hitOf(e.target)
  if (tool === 'hand') return does.pan(), true
  if (tool === 'select') {
    // Nothing starts a wire here: a terminal is part of its block or tunnel.
    if (!hit.node || !hit.term) return false
    const port = hit.term.port, t = hit.node.tunnels?.find((q) => port.startsWith(`${q.id}:`))
    if (t) does.slide(hit.node.id, t.id)
    else does.grab(hit.node.id)
    return true
  }
  if (tool === 'ask') return true
  if (tool === 'wire') {
    if (hit.term) return false
    if (hit.wire) {
      const ends = E.wireEnds(doc, hit.wire)
      if (ends && wiring?.dir !== 'out') does.touch(ends[0])
      return true
    }
    if (hit.node) {
      const t = nearestTo(hit.node, p, wiring)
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

export const toolKey = (k: string) => { const t = tools[+k - 1]; if (t) setTool(t[0]); return !!t }
/** From one tool to the next; Automatic is left out, Escape goes back to it. */
export const nextTool = (by: number) => {
  const own = tools.slice(1).map((t) => t[0]), k = own.indexOf(get().tool)
  setTool(own[k < 0 ? (by > 0 ? 0 : own.length - 1) : (k + by + own.length) % own.length])
}
export const clearTool = () => { if (get().tool !== 'auto') setTool('auto'); set({ wiring: null }) }
