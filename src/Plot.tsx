import { type PointerEvent as RPointer, useEffect, useRef, useState } from 'react'
import type { Node } from './model'
import { get, refresh, set, type Trace, use, useLive, widths } from './store'

const inks = ['#ff9d2e', '#4fb3ff', '#5fd38a', '#ff6fb1', '#e6d04a', '#b48cff']

/** Round steps for an axis. */
export function ticks(lo: number, hi: number, about: number): number[] {
  const raw = (hi - lo) / about
  if (!(raw > 0) || !Number.isFinite(raw)) return [lo]
  const p = 10 ** Math.floor(Math.log10(raw))
  const step = p * [1, 2, 5, 10].find((m) => m * p >= raw)!
  const out = []
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) out.push(+(k * step).toPrecision(12))
  return out
}
const tag = (v: number) => (v !== 0 && (Math.abs(v) >= 1e6 || Math.abs(v) < 1e-3) ? v.toExponential(1) : String(+v.toPrecision(6)))

type Box = { x0: number; x1: number; lo: number; hi: number }
const list = (s: unknown) => String(s ?? '').split(',').map((q) => q.trim())

/** Drag a box to zoom, wheel to zoom about the pointer, double-click for all. */
export function Plot({ n }: { n: Node }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const chart = useLive((l) => l.charts[n.id])
  const value = useLive((l) => l.values[n.id])
  const { w, h } = n.panel!
  const [zoom, setZoom] = useState<Box | null>(null)
  const [mouse, setMouse] = useState<{ x: number; y: number } | null>(null)
  const [from, setFrom] = useState<{ x: number; y: number } | null>(null)
  /** What the last picture showed and where. */
  const seen = useRef<Box & { L: number; T: number; pw: number; ph: number }>(null)
  useEffect(() => {
    const c = canvas.current!, dpr = devicePixelRatio || 1
    const W = c.clientWidth, H = c.clientHeight
    if (c.width !== Math.round(W * dpr) || c.height !== Math.round(H * dpr)) {
      c.width = Math.round(W * dpr)
      c.height = Math.round(H * dpr)
    }
    const xname = n.props.xlabel, yname = n.props.ylabel
    const L = yname ? 62 : 46, R = 10, T = 8, B = xname ? 38 : 22, pw = W - L - R, ph = H - T - B
    const g = c.getContext('2d')!
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    g.fillStyle = '#10151c'
    g.fillRect(0, 0, W, H)

    // All become curves of x and y.
    let x0 = 0, x1 = 1, lo = Infinity, hi = -Infinity
    const see = (v: number | null) => { if (v != null) { if (v < lo) lo = v; if (v > hi) hi = v } }
    let traces: Trace[] = [], dx = 1, start = 0, xy: [number[], number[]][] | null = null
    if (n.kind === 'chart') {
      traces = chart ?? []
      const history = n.props.history ?? 1024
      x0 = traces[0]?.first ?? 0
      x1 = x0 + history - 1
    } else if (value?.xy) {
      xy = value.xy as [number[], number[]][]
      x0 = Infinity
      x1 = -Infinity
      for (const [xs] of xy) for (const x of xs) if (x != null) { if (x < x0) x0 = x; if (x > x1) x1 = x }
      if (!(x1 > x0)) [x0, x1] = Number.isFinite(x0) ? [x0 - 1, x0 + 1] : [0, 1]
      // Room for the dots at both ends.
      else if (/point|both/.test(n.props.looks ?? '')) { const m = (x1 - x0) * 0.02; x0 -= m; x1 += m }
      for (const [, ys] of xy) ys.forEach(see)
    } else if (value?.plots) {
      traces = value.plots
      dx = value.dx
      start = value.x0
      x0 = start
      x1 = start + dx * Math.max(1, ...traces.map((t) => t.count - 1))
    }
    for (const t of traces) { t.lo.forEach(see); t.hi.forEach(see) }
    const bars = String(n.props.looks ?? '').includes('bar')
    if (!n.props.auto) [lo, hi] = [n.props.min ?? 0, n.props.max ?? 10]
    else if (!(hi >= lo)) [lo, hi] = [0, 1]
    else {
      // Bars stand on zero and need room at both ends.
      if (bars) { lo = Math.min(lo, 0); hi = Math.max(hi, 0); const m = (x1 - x0) * 0.03; x0 -= m; x1 += m }
      const m = (hi - lo || Math.abs(hi) || 1) * 0.06
      if (!bars || lo < 0) lo -= m
      hi += m
    }
    if (!(hi > lo)) hi = lo + 1
    // The engine thins curves out to the picture's width: more when zoomed.
    const all = x1 - x0
    if (zoom) ({ x0, x1, lo, hi } = zoom)
    widths[n.id] = Math.max(50, Math.round(Math.min(4e5, pw * dpr * (zoom ? Math.max(1, all / (x1 - x0)) : 1))))
    seen.current = { x0, x1, lo, hi, L, T, pw, ph }
    const X = (v: number) => L + ((v - x0) / (x1 - x0)) * pw
    const Y = (v: number) => T + ph - ((v - lo) / (hi - lo)) * ph

    g.font = '11px system-ui, sans-serif'
    g.lineWidth = 1
    g.strokeStyle = '#26303c'
    g.fillStyle = '#9fb0c3'
    g.textAlign = 'right'
    g.textBaseline = 'middle'
    g.beginPath()
    for (const v of ticks(lo, hi, Math.max(2, ph / 40))) { const y = Math.round(Y(v)) + 0.5; g.moveTo(L, y); g.lineTo(L + pw, y); g.fillText(tag(v), L - 6, y) }
    g.textAlign = 'center'
    g.textBaseline = 'top'
    for (const v of ticks(x0, x1, Math.max(2, pw / 80))) { const x = Math.round(X(v)) + 0.5; g.moveTo(x, T); g.lineTo(x, T + ph); g.fillText(tag(v), x, T + ph + 5) }
    g.stroke()
    if (xname) g.fillText(xname, L + pw / 2, H - 15)
    if (yname) {
      g.save()
      g.translate(4, T + ph / 2)
      g.rotate(-Math.PI / 2)
      g.fillText(yname, 0, 0)
      g.restore()
    }
    g.save()
    g.beginPath()
    g.rect(L, T, pw, ph)
    g.clip()
    g.lineWidth = 1.4
    g.lineJoin = 'round'
    const pen = (k: number) => { g.strokeStyle = g.fillStyle = inks[k % inks.length]; g.beginPath() }
    const looks = list(n.props.looks)
    const look = (k: number) => looks[k] ?? looks[looks.length - 1]
    const dot = (x: number, y: number) => { g.beginPath(); g.arc(x, y, 3.6, 0, 7); g.fill(); g.lineWidth = 1; g.strokeStyle = '#10151c'; g.stroke() }
    xy?.forEach(([xs, ys], k) => {
      pen(k)
      if (look(k).includes('bar')) {
        let gap = Infinity
        for (let j = 1; j < xs.length; j++) gap = Math.min(gap, Math.abs(xs[j] - xs[j - 1]) || Infinity)
        const wide = Math.max(1, Number.isFinite(gap) ? (gap / (x1 - x0)) * pw * 0.9 : 20)
        xs.forEach((x, j) => { if (x != null && ys[j] != null) g.fillRect(X(x) - wide / 2, Math.min(Y(ys[j]), Y(0)), wide, Math.abs(Y(ys[j]) - Y(0))) })
        return
      }
      if (!look(k).includes('point')) {
        let on = false
        xs.forEach((x, j) => {
          if (x == null || ys[j] == null) return void (on = false)
          if (on) g.lineTo(X(x), Y(ys[j])); else g.moveTo(X(x), Y(ys[j]))
          on = true
        })
        g.stroke()
      }
      if (look(k).includes('point') || look(k) === 'both') xs.forEach((x, j) => { if (x != null && ys[j] != null) dot(X(x), Y(ys[j])) })
    })
    traces.forEach((t, k) => {
      pen(k)
      const points = look(k).includes('point')
      const at = (j: number) => X(n.kind === 'chart' ? (j ? Math.floor(t.first / t.step) * t.step + j * t.step : t.first) : start + dx * j * t.step)
      let on = false
      t.lo.forEach((v, j) => {
        if (v == null) return void (on = false)
        const x = at(j)
        if (on) g.lineTo(x, Y(v)); else g.moveTo(x, Y(v))
        const top = t.hi[j]
        if (top != null) g.lineTo(x, Y(top))
        on = true
      })
      if (!points) g.stroke()
      if (points || look(k) === 'both') t.lo.forEach((v, j) => { if (v != null) dot(at(j), Y(v)) })
      if (t.count === 1 && t.lo[0] != null) g.fillRect(at(0) - 1.5, Y(t.lo[0]) - 1.5, 3, 3)
    })
    if (from && mouse) {
      g.fillStyle = '#4fb3ff30'
      g.strokeStyle = '#4fb3ff'
      g.lineWidth = 1
      g.fillRect(from.x, from.y, mouse.x - from.x, mouse.y - from.y)
      g.strokeRect(from.x, from.y, mouse.x - from.x, mouse.y - from.y)
    } else if (mouse && mouse.x > L && mouse.x < L + pw && mouse.y > T && mouse.y < T + ph) {
      g.strokeStyle = '#ffffff50'
      g.lineWidth = 1
      g.setLineDash([3, 3])
      g.beginPath()
      g.moveTo(mouse.x, T); g.lineTo(mouse.x, T + ph)
      g.moveTo(L, mouse.y); g.lineTo(L + pw, mouse.y)
      g.stroke()
      g.setLineDash([])
      const text = `${tag(+(x0 + ((mouse.x - L) / pw) * (x1 - x0)).toPrecision(5))},  ${tag(+(lo + ((T + ph - mouse.y) / ph) * (hi - lo)).toPrecision(4))}`
      g.textAlign = 'left'
      g.textBaseline = 'bottom'
      g.fillStyle = '#dfe8f2'
      g.fillText(text, L + 6, T + ph - 5)
    }
    // Names, at the top right.
    const names = list(n.props.names), count = xy?.length ?? traces.length
    if (count > 1 || names[0]) {
      g.textAlign = 'left'
      g.textBaseline = 'middle'
      const texts = Array.from({ length: Math.min(count, 12) }, (_, k) => names[k] || `Plot ${k}`)
      const wide = Math.max(0, ...texts.map((t) => g.measureText(t).width))
      g.fillStyle = '#10151cc0'
      g.fillRect(L + pw - wide - 34, T + 3, wide + 31, texts.length * 15 + 5)
      texts.forEach((t, k) => {
        const y = T + 13 + k * 15
        g.fillStyle = inks[k % inks.length]
        g.fillRect(L + pw - wide - 28, y - 1.5, 14, 3)
        g.fillStyle = '#c8d4e0'
        g.fillText(t, L + pw - wide - 9, y)
      })
    }
    g.restore()
  }, [chart, value, w, h, n.props, n.kind, n.id, zoom, mouse, from])

  const movable = use((s) => !s.running && s.selected.has(n.id))
  const place = (e: { clientX: number; clientY: number }) => {
    const r = canvas.current!.getBoundingClientRect(), s = canvas.current!.clientWidth / r.width
    return { x: (e.clientX - r.left) * s, y: (e.clientY - r.top) * s }
  }
  const look = (b: Box | null) => { setZoom(b); requestAnimationFrame(refresh) }
  const down = (e: RPointer) => {
    if (e.button !== 0) return
    // One that is selected is moved like any other thing; the first press selects it.
    if (!get().running && get().selected.has(n.id)) return
    e.stopPropagation()
    if (!get().running) set({ selected: new Set([n.id]) })
    e.currentTarget.setPointerCapture(e.pointerId)
    setFrom(place(e))
  }
  const up = (e: RPointer) => {
    const a = from, b = place(e), s = seen.current
    setFrom(null)
    if (!a || !s || Math.abs(a.x - b.x) < 6 || Math.abs(a.y - b.y) < 6) return
    const fx = (x: number) => s.x0 + (Math.min(Math.max(x - s.L, 0), s.pw) / s.pw) * (s.x1 - s.x0)
    const fy = (y: number) => s.lo + (Math.min(Math.max(s.T + s.ph - y, 0), s.ph) / s.ph) * (s.hi - s.lo)
    const box = { x0: fx(Math.min(a.x, b.x)), x1: fx(Math.max(a.x, b.x)), lo: fy(Math.max(a.y, b.y)), hi: fy(Math.min(a.y, b.y)) }
    if (box.x1 > box.x0 && box.hi > box.lo) look(box)
  }
  // React listens to the wheel passively, which would let the panel scroll.
  useEffect(() => {
    const c = canvas.current!
    const wheel = (e: WheelEvent) => {
      const s = seen.current, p = place(e)
      if (!s || !e.deltaY) return
      e.preventDefault()
      const f = Math.exp(Math.max(-60, Math.min(60, e.deltaY)) * 0.004)
      const x = s.x0 + ((p.x - s.L) / s.pw) * (s.x1 - s.x0), y = s.lo + ((s.T + s.ph - p.y) / s.ph) * (s.hi - s.lo)
      look({ x0: x - (x - s.x0) * f, x1: x + (s.x1 - x) * f, lo: y - (y - s.lo) * f, hi: y + (s.hi - y) * f })
    }
    c.addEventListener('wheel', wheel, { passive: false })
    return () => c.removeEventListener('wheel', wheel)
  }, [])
  return <canvas ref={canvas} className={`plot ${movable ? 'movable' : ''}`} title={zoom ? 'Double-click to see all' : movable ? 'Drag to move it. The wheel zooms.' : 'Drag a box or use the wheel to zoom'} onPointerDown={down} onPointerUp={up}
    onPointerMove={(e) => setMouse(place(e))} onPointerLeave={() => setMouse(null)} onDoubleClick={() => look(null)} />
}
