import { useEffect, useRef } from 'react'
import type { Node } from './model'
import { type Trace, useLive, widths } from './store'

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

export function Plot({ n }: { n: Node }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const chart = useLive((l) => l.charts[n.id])
  const value = useLive((l) => l.values[n.id])
  const { w, h } = n.panel!
  useEffect(() => {
    const c = canvas.current!, dpr = devicePixelRatio || 1
    const W = c.clientWidth, H = c.clientHeight
    if (c.width !== Math.round(W * dpr) || c.height !== Math.round(H * dpr)) {
      c.width = Math.round(W * dpr)
      c.height = Math.round(H * dpr)
    }
    const L = 46, R = 10, T = 8, B = 22, pw = W - L - R, ph = H - T - B
    widths[n.id] = Math.max(50, Math.round(pw * dpr))
    const g = c.getContext('2d')!
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    g.fillStyle = '#10151c'
    g.fillRect(0, 0, W, H)

    // All become curves of x and y.
    let x0 = 0, x1 = 1, lo = Infinity, hi = -Infinity
    const see = (v: number | null) => { if (v != null) { if (v < lo) lo = v; if (v > hi) hi = v } }
    let traces: Trace[] = [], dx = 1, start = 0, xy: [number[], number[]] | null = null
    if (n.kind === 'chart') {
      traces = chart ?? []
      const history = n.props.history ?? 1024
      x0 = traces[0]?.first ?? 0
      x1 = x0 + history - 1
    } else if (value?.xy) {
      xy = value.xy as [number[], number[]]
      x0 = xy[0].reduce((a, b) => Math.min(a, b), Infinity)
      x1 = xy[0].reduce((a, b) => Math.max(a, b), -Infinity)
      if (!(x1 > x0)) [x0, x1] = Number.isFinite(x0) ? [x0 - 1, x0 + 1] : [0, 1]
      xy[1].forEach(see)
    } else if (value?.plots) {
      traces = value.plots
      dx = value.dx
      start = value.x0
      x0 = start
      x1 = start + dx * Math.max(1, ...traces.map((t) => t.count - 1))
    }
    for (const t of traces) { t.lo.forEach(see); t.hi.forEach(see) }
    if (!n.props.auto) [lo, hi] = [n.props.min ?? 0, n.props.max ?? 10]
    else if (!(hi >= lo)) [lo, hi] = [0, 1]
    else { const m = (hi - lo || Math.abs(hi) || 1) * 0.06; lo -= m; hi += m }
    if (!(hi > lo)) hi = lo + 1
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
    g.save()
    g.beginPath()
    g.rect(L, T, pw, ph)
    g.clip()
    g.lineWidth = 1.4
    g.lineJoin = 'round'
    const pen = (k: number) => { g.strokeStyle = g.fillStyle = inks[k % inks.length]; g.beginPath() }
    if (xy) {
      pen(0)
      xy[0].forEach((x, k) => (k ? g.lineTo(X(x), Y(xy![1][k])) : g.moveTo(X(x), Y(xy![1][k]))))
      g.stroke()
    }
    traces.forEach((t, k) => {
      pen(k)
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
      g.stroke()
      if (t.count === 1 && t.lo[0] != null) g.fillRect(at(0) - 1.5, Y(t.lo[0]) - 1.5, 3, 3)
    })
    g.restore()
  }, [chart, value, w, h, n.props, n.kind, n.id])
  return <canvas ref={canvas} className="plot" />
}
