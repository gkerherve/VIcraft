// A picture on the front panel: zoom with the wheel, read the pixel under the
// pointer, and drag a box: the region that the program can read.
import { type PointerEvent as RPointer, useEffect, useRef, useState } from 'react'
import { type View, fitted, regionOf, toPicture, unpack } from './images'
import type { Node } from './model'
import { playing } from './link'
import { heard } from './panelEvents'
import { edit, get, refresh, set, setRegion, use, useLive, widths } from './store'
import * as E from './edit'

type Spot = { x: number; y: number }
export function ImageView({ n }: { n: Node }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const val = useLive((l) => l.values[n.id]), now = useLive((l) => l.looks?.[n.id]?.region)
  const { w, h } = n.panel!, theme = use((s) => s.theme)
  const [zoom, setZoom] = useState<View | null>(null)
  const [mouse, setMouse] = useState<Spot | null>(null)
  const [from, setFrom] = useState<Spot | null>(null)
  const moving = useRef<{ at: Spot; view: View } | null>(null)
  const made = useRef<{ id: number; c: HTMLCanvasElement; d: Uint8ClampedArray } | null>(null)
  const region: number[] = Array.isArray(now) ? now : (n.props.region ?? [])
  const good = !!val?.w && !!val.px
  if (good && made.current?.id !== val.id) {
    const c = document.createElement('canvas')
    c.width = val.sw; c.height = val.sh
    const d = unpack(val.px, val.sw, val.sh, val.n)
    c.getContext('2d')!.putImageData(new ImageData(d as Uint8ClampedArray<ArrayBuffer>, val.sw, val.sh), 0, 0)
    made.current = { id: val.id, c, d }
  }
  const size = () => ({ W: canvas.current!.clientWidth, H: canvas.current!.clientHeight })
  const view = (): View => zoom ?? fitted(val.w, val.h, size().W, size().H)
  useEffect(() => {
    const c = canvas.current!, dpr = devicePixelRatio || 1, { W, H } = size()
    if (c.width !== Math.round(W * dpr) || c.height !== Math.round(H * dpr)) { c.width = Math.round(W * dpr); c.height = Math.round(H * dpr) }
    const g = c.getContext('2d')!
    g.setTransform(dpr, 0, 0, dpr, 0, 0)
    g.clearRect(0, 0, W, H)
    g.font = '11px system-ui, sans-serif'
    if (!good) {
      g.fillStyle = getComputedStyle(c).color
      g.textAlign = 'center'
      return g.fillText('No picture yet', W / 2, H / 2)
    }
    const v = view()
    g.imageSmoothingEnabled = v.k < 2
    g.drawImage(made.current!.c, v.x, v.y, val.w * v.k, val.h * v.k)
    const r = from && mouse ? regionOf(toPicture(v, from), toPicture(v, mouse), val.w, val.h) : region
    if (r?.length === 4 && r[2] && r[3]) {
      g.strokeStyle = '#000a'; g.lineWidth = 3
      g.strokeRect(v.x + r[0] * v.k, v.y + r[1] * v.k, r[2] * v.k, r[3] * v.k)
      g.strokeStyle = '#ffd60a'; g.lineWidth = 1.5
      g.strokeRect(v.x + r[0] * v.k, v.y + r[1] * v.k, r[2] * v.k, r[3] * v.k)
    }
    // The size of the picture, or the pixel under the pointer.
    let text = `${val.w} × ${val.h}`
    if (from && r?.length === 4) text = `x ${r[0]}  y ${r[1]}  ${r[2]} × ${r[3]}`
    else if (mouse) {
      const p = toPicture(v, mouse), x = Math.floor(p.x), y = Math.floor(p.y)
      if (x >= 0 && y >= 0 && x < val.w && y < val.h) {
        const at = (Math.min(val.sh - 1, Math.floor((y * val.sh) / val.h)) * val.sw + Math.min(val.sw - 1, Math.floor((x * val.sw) / val.w))) * 4, d = made.current!.d
        text = `x ${x}  y ${y}  ${val.n === 3 ? `RGB ${d[at]} ${d[at + 1]} ${d[at + 2]}` : `shade ${Math.round(val.hi > 255 ? val.lo + (d[at] / 255) * (val.hi - val.lo) : d[at])}`}`
      }
    }
    const long = g.measureText(text).width + 10
    g.fillStyle = '#000a'
    g.fillRect(3, H - 19, long, 16)
    g.fillStyle = '#fff'
    g.textAlign = 'left'
    g.fillText(text, 8, H - 7)
  }, [val, w, h, zoom, mouse, from, theme, region.join()])
  // Zoomed in, it wants the picture finer, up to every pixel.
  useEffect(() => {
    const want = Math.round(Math.min(2048, Math.max(64, w * (devicePixelRatio || 1) * (zoom && good ? zoom.k / fitted(val.w, val.h, w, h).k : 1))))
    if (Math.abs((widths[n.id] ?? 0) - want) > want / 5) { widths[n.id] = want; if (good && val.sw < val.w) requestAnimationFrame(() => refresh(n.id)) }
  }, [w, h, zoom, good])
  const movable = use((s) => !s.running && s.selected.has(n.id))
  const place = (e: { clientX: number; clientY: number }): Spot => { const c = canvas.current!, r = c.getBoundingClientRect(), s = c.clientWidth / r.width; return { x: (e.clientX - r.left) * s, y: (e.clientY - r.top) * s } }
  const give = (r: number[]) => { if (get().running || playing) setRegion(n.id, r); else edit((d) => E.setProps(d, n.id, { region: r })) }
  const down = (e: RPointer) => {
    if (e.button > 1) return
    const p = place(e)
    // As with a graph: the first press selects, a selected one is moved. With no picture there is nothing to mark.
    if (!get().running && !playing && (get().selected.has(n.id) && !e.altKey || !good)) return
    e.stopPropagation()
    if (!get().running) set({ selected: new Set([n.id]) })
    if (!good) return
    e.currentTarget.setPointerCapture(e.pointerId)
    if (e.shiftKey || e.button === 1) moving.current = { at: p, view: view() }
    else if (!heard(get(), n.id, 'mouse_down', 'mouse_move')) setFrom(p)
  }
  const move = (e: RPointer) => {
    const p = place(e), m = moving.current
    if (m) return setZoom({ ...m.view, x: m.view.x + p.x - m.at.x, y: m.view.y + p.y - m.at.y })
    setMouse(p)
  }
  const up = (e: RPointer) => {
    const a = from, b = place(e)
    moving.current = null
    setFrom(null)
    if (!a || !good || Math.abs(a.x - b.x) < 4 || Math.abs(a.y - b.y) < 4) return
    const r = regionOf(toPicture(view(), a), toPicture(view(), b), val.w, val.h)
    if (r[2] && r[3]) give(r)
  }
  const latest = useRef({ val, view, good })
  latest.current = { val, view, good }
  // React listens to the wheel passively, which would let the panel scroll.
  useEffect(() => {
    const c = canvas.current!
    const wheel = (e: WheelEvent) => {
      const { val, view, good } = latest.current
      if (!good || !e.deltaY || heard(get(), n.id, 'mouse_wheel')) return
      e.preventDefault()
      const p = place(e), v = view(), all = fitted(val.w, val.h, c.clientWidth, c.clientHeight)
      const k = Math.min(60, v.k * Math.exp(-Math.max(-60, Math.min(60, e.deltaY)) * 0.004))
      setZoom(k <= all.k ? null : { k, x: p.x - ((p.x - v.x) * k) / v.k, y: p.y - ((p.y - v.y) * k) / v.k })
    }
    c.addEventListener('wheel', wheel, { passive: false })
    return () => c.removeEventListener('wheel', wheel)
  }, [])
  const tip = movable ? 'Drag to move it. Hold Alt and drag to mark a region.' : good ? 'Drag a box: the region that the program reads. Wheel: zoom. Shift and drag: move the picture. Double-click: all of it.' : undefined
  return <canvas ref={canvas} role="img" aria-label={good ? `${n.label}: picture of ${val.w} × ${val.h} pixels` : `${n.label}: no picture yet`} className={`plot view ${movable ? 'movable' : ''}`} title={tip} onPointerDown={down} onPointerUp={up} onPointerMove={move} onPointerLeave={() => setMouse(null)}
    onDoubleClick={(e) => { if (zoom) { e.preventDefault(); setZoom(null) } }} />
}
