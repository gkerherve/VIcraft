// A graph on the front panel: what the mouse does with it. draw.ts draws it.
import { heard } from './panelEvents'
import { type PointerEvent as RPointer, useEffect, useRef, useState } from 'react'
import { type Box, type Seen, draw, value } from './draw'
import type { Node } from './model'
import { get, refresh, set, setCursor, use, useLive, widths } from './store'

type Spot = { x: number; y: number }
/** Drag a box to zoom, wheel to zoom about the pointer, double-click for all.
 *  A surface is turned by dragging. */
export function Plot({ n }: { n: Node }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const chart = useLive((l) => l.charts[n.id])
  const val = useLive((l) => l.values[n.id])
  const { w, h } = n.panel!, theme = use((s) => s.theme)
  const [zoom, setZoom] = useState<Box | null>(null)
  const [mouse, setMouse] = useState<Spot | null>(null)
  const [from, setFrom] = useState<Spot | null>(null)
  const start = { a: -0.65, b: 0.6 }
  const [spin, setSpin] = useState(start)
  const turn = useRef<(Spot & { a: number; b: number }) | null>(null)
  /** The cursor being dragged. */
  const held = useRef(-1)
  const dragTo = (p: Spot) => { const s = seen.current; if (s?.x) { const x = value(s.x, (Math.min(Math.max(p.x, s.L), s.L + s.pw) - s.L) / s.pw); if (Number.isFinite(x)) setCursor(n.id, held.current, x) } }
  /** What the last picture showed and where. */
  const seen = useRef<Seen>(null)
  const turns = n.kind === 'intensity_graph' && ['surface', 'waterfall'].includes(n.props.view)
  useEffect(() => {
    const c = canvas.current!, dpr = devicePixelRatio || 1, W = c.clientWidth, H = c.clientHeight
    if (c.width !== Math.round(W * dpr) || c.height !== Math.round(H * dpr)) {
      c.width = Math.round(W * dpr)
      c.height = Math.round(H * dpr)
    }
    const g = c.getContext('2d')!
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    let s: Seen
    // A picture that goes wrong must not take the whole window with it.
    try { s = seen.current = draw(g, W, H, n, chart, val, { zoom, mouse, from, spin }) } catch (e) { return console.error('graph', n.label, e) }
    // The engine thins curves out to the picture's width: more when zoomed.
    // Of a histogram it wants to know the bins.
    const want = n.kind === 'stat_graph' ? Math.max(1, Math.min(1000, n.props.bins ?? 20)) : Math.max(50, Math.round(Math.min(4e5, s.pw * dpr * s.fine)))
    if (widths[n.id] !== want) { widths[n.id] = want; if (n.kind === 'stat_graph') requestAnimationFrame(() => refresh()) }
  }, [chart, val, w, h, n.props, n.kind, n.id, zoom, mouse, from, spin, theme])
  // Other axes make the old piece meaningless.
  const { xlog, ylog, view } = n.props
  useEffect(() => setZoom(null), [xlog, ylog, view])

  const movable = use((s) => !s.running && s.selected.has(n.id))
  const place = (e: { clientX: number; clientY: number }): Spot => {
    const r = canvas.current!.getBoundingClientRect(), s = canvas.current!.clientWidth / r.width
    return { x: (e.clientX - r.left) * s, y: (e.clientY - r.top) * s }
  }
  const look = (b: Box | null) => { setZoom(b); requestAnimationFrame(() => refresh()) }
  /** The piece between two spots, in the axes' own numbers. */
  const piece = (a: Spot, b: Spot): Box | null => {
    const s = seen.current
    if (!s?.x || !s.y) return null
    const X = [a, b].map((q) => value(s.x!, (q.x - s.L) / s.pw)).sort((p, q) => p - q), Y = [a, b].map((q) => value(s.y!, (s.T + s.ph - q.y) / s.ph)).sort((p, q) => p - q)
    return X[1] > X[0] && Y[1] > Y[0] && [...X, ...Y].every(Number.isFinite) ? { x0: X[0], x1: X[1], lo: Y[0], hi: Y[1] } : null
  }
  const down = (e: RPointer) => {
    if (e.button !== 0) return
    // One that is selected is moved like any other thing; the first press selects it.
    if (!get().running && get().selected.has(n.id) && !(turns && e.altKey)) return
    e.stopPropagation()
    if (!get().running) set({ selected: new Set([n.id]) })
    e.currentTarget.setPointerCapture(e.pointerId)
    const p = place(e)
    // A cursor's line is taken before a box is drawn.
    held.current = get().running ? (seen.current?.cursors ?? []).findIndex((c) => Math.abs(c.x - p.x) < 6) : -1
    if (held.current >= 0) return
    if (turns) turn.current = { ...p, ...spin }
    else if (seen.current?.x && !heard(get(), n.id, 'mouse_down', 'mouse_move')) setFrom(p)
  }
  const move = (e: RPointer) => {
    const p = place(e), t = turn.current
    if (held.current >= 0 && e.buttons) return dragTo(p)
    if (t) return setSpin({ a: t.a + (p.x - t.x) * 0.01, b: Math.max(0.05, Math.min(1.5, t.b + (p.y - t.y) * 0.01)) })
    setMouse(p)
  }
  const up = (e: RPointer) => {
    const a = from, b = place(e), s = seen.current
    turn.current = null
    if (held.current >= 0) { dragTo(b); held.current = -1; return }
    setFrom(null)
    if (!a || !s || Math.abs(a.x - b.x) < 6 || Math.abs(a.y - b.y) < 6) return
    const inside = (q: Spot) => ({ x: Math.min(Math.max(q.x, s.L), s.L + s.pw), y: Math.min(Math.max(q.y, s.T), s.T + s.ph) })
    const box = piece(inside(a), inside(b))
    if (box) look(box)
  }
  // React listens to the wheel passively, which would let the panel scroll.
  useEffect(() => {
    const c = canvas.current!
    const wheel = (e: WheelEvent) => {
      const s = seen.current, p = place(e)
      if (!s?.x || !e.deltaY || heard(get(), n.id, 'mouse_wheel')) return
      e.preventDefault()
      const f = Math.exp(Math.max(-60, Math.min(60, e.deltaY)) * 0.004)
      const box = piece({ x: p.x - (p.x - s.L) * f, y: p.y - (p.y - s.T) * f }, { x: p.x + (s.L + s.pw - p.x) * f, y: p.y + (s.T + s.ph - p.y) * f })
      if (box) look(box)
    }
    c.addEventListener('wheel', wheel, { passive: false })
    return () => c.removeEventListener('wheel', wheel)
  }, [])
  const tip = zoom ? 'Double-click to see all' : movable ? 'Drag to move it.' : turns ? 'Drag to turn it. Double-click to turn it back.' : seen.current?.x ? 'Drag a box or use the wheel to zoom' : undefined
  return <canvas ref={canvas} className={`plot ${movable ? 'movable' : ''}`} title={tip} onPointerDown={down} onPointerUp={up}
    onPointerMove={move} onPointerLeave={() => setMouse(null)} onDoubleClick={(e) => {
      // First back to all of it; when it shows that, the double click goes to the diagram.
      if (zoom || spin.a !== start.a || spin.b !== start.b) { e.preventDefault(); look(null); setSpin(start) }
    }} />
}
