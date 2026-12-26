// Probes: the values on the wires watched, each in full. In the app they have a
// window of their own; in a browser they float over the diagram.
import { useEffect, useRef, useState } from 'react'
import { inApp, role } from './link'
import { spec, wireType } from './model'
import { type ProbeRow, hearProbeAsks, probeWindow, tellProbes } from './probeLink'
import { ProbeList } from './ProbeList'
import { get, setProbes, use, useLive } from './store'

let runs = 0
export function Probes() {
  const probes = use((s) => s.probes), nodes = use((s) => s.doc.nodes), types = use((s) => s.types), running = use((s) => s.running), theme = use((s) => s.theme)
  const wires = useLive((l) => l.wires)
  const run = useRef(runs)
  const was = useRef(false)
  if (running && !was.current) run.current = ++runs
  was.current = running
  const rows = probes.map((key, k): ProbeRow => {
    const cut = key.indexOf(':'), n = nodes.find((q) => q.id === key.slice(0, cut)), port = key.slice(cut + 1)
    return { key, n: k + 1, name: n ? n.label || n.ports?.title || spec(n.kind).title : 'This wire is gone', port: n && !spec(n.kind).panel ? wireType(n, port, 'out')?.label ?? port.replace(/^.*:/, '') : '', type: types[key] ?? '', value: wires?.[key] }
  })
  const news = { theme, running, run: run.current, rows }, now = useRef(news), last = useRef(0), late = useRef(0)
  now.current = news
  useEffect(() => { if (inApp && role === 'diagram') void hearProbeAsks((m) => {
    if (m.do === 'hello') { if (get().probes.length) void tellProbes(now.current) }
    else if (m.do === 'remove') setProbes(get().probes.filter((q) => q !== m.key))
    else setProbes([])
  }) }, [])
  const some = probes.length > 0
  useEffect(() => { if (inApp && (some || last.current)) void probeWindow(some ? 'show' : 'hide') }, [some, probes.length])
  // Ten times a second is as much as can be read.
  useEffect(() => {
    if (!inApp || (!some && !last.current)) return
    clearTimeout(late.current)
    const go = () => { last.current = performance.now(); void tellProbes(now.current) }
    const left = last.current + 100 - performance.now()
    if (left <= 0) go()
    else late.current = window.setTimeout(go, left)
  })
  const [at, setAt] = useState({ x: innerWidth - 380, y: 90 })
  if (!some || inApp) return null
  return (
    <aside className="probes" style={{ left: Math.max(0, Math.min(at.x, innerWidth - 120)), top: Math.max(0, Math.min(at.y, innerHeight - 60)) }} aria-label="Probes">
      <h4 onPointerDown={(e) => {
        if ((e.target as Element).closest('button')) return
        const el = e.currentTarget, dx = e.clientX - at.x, dy = e.clientY - at.y
        el.setPointerCapture(e.pointerId)
        el.onpointermove = (m) => setAt({ x: m.clientX - dx, y: m.clientY - dy })
        el.onpointerup = () => { el.onpointermove = el.onpointerup = null }
      }}>Probes<button aria-label="Remove all probes" onClick={() => setProbes([])}>✕</button></h4>
      <ProbeList rows={rows} run={run.current} remove={(k) => setProbes(probes.filter((q) => q !== k))} />
    </aside>
  )
}
