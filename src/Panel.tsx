import { type PointerEvent as RPointer, useRef, useState } from 'react'
import { brief, copySelected, deleteSelected, openMenu } from './Diagram'
import { type Node, spec } from './model'
import { pickPath } from './api'
import { inApp, windows } from './link'
import { Plot, ticks } from './Plot'
import { edit, get, set, setValue, use, useLive } from './store'

const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v))

function useValue(n: Node) {
  const running = use((s) => s.running)
  const now = useLive((l) => l.values[n.id])
  // A control shows what is set; an indicator what came last.
  if (spec(n.kind).panel === 'control') return running && now !== undefined ? now : n.props.value
  return now
}
/** Keeps within the range, and on a sensible number of digits. */
function fit(n: Node, v: number) {
  const { min = 0, max = 10, rep } = n.props
  v = clamp(v, min, max)
  return rep === 'i32' ? Math.round(v) : +v.toPrecision(4)
}

function Number_({ n, value }: { n: Node; value: number | undefined }) {
  const [text, setText] = useState<string | null>(null)
  const control = n.kind === 'num_control'
  const shown = value === undefined ? '0' : typeof value === 'number' ? String(+value.toPrecision(7)) : String(value)
  const step = n.props.rep === 'i32' ? 1 : 10 ** Math.floor(Math.log10(Math.max(1e-9, (n.props.max - n.props.min) / 20)))
  const give = (v: number) => setValue(n.id, n.props.rep === 'i32' ? Math.round(v) : +v.toPrecision(12))
  const done = () => {
    const v = Number(text?.replace(',', '.'))
    if (text?.trim() && !Number.isNaN(v)) give(v)
    setText(null)
  }
  if (!control) return <output className="number">{shown}</output>
  return (
    <div className="number control">
      <input value={text ?? shown} onChange={(e) => setText(e.target.value)} onBlur={done} aria-label={n.label}
        onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter') done(); const d = { ArrowUp: 1, ArrowDown: -1 }[e.key]; if (d) { e.preventDefault(); setText(null); give((value ?? 0) + d * step) } }} />
      <span><button tabIndex={-1} onClick={() => give((value ?? 0) + step)}>▲</button><button tabIndex={-1} onClick={() => give((value ?? 0) - step)}>▼</button></span>
    </div>
  )
}

const turn = (f: number) => ((-225 + 270 * f) * Math.PI) / 180
function Dial({ n, value }: { n: Node; value: number }) {
  const { min = 0, max = 10 } = n.props
  const control = n.kind === 'num_control'
  const f = clamp((value - min) / (max - min) || 0, 0, 1)
  const box = useRef<SVGSVGElement>(null)
  const drag = (e: RPointer) => {
    if (!control || e.button !== 0) return
    e.currentTarget.setPointerCapture(e.pointerId)
    move(e)
  }
  const move = (e: RPointer) => {
    if (!control || !(e.buttons & 1)) return
    const r = box.current!.getBoundingClientRect()
    let a = (Math.atan2(e.clientY - r.top - r.height / 2, e.clientX - r.left - r.width / 2) * 180) / Math.PI + 225
    if (a >= 315) a -= 360
    // Past either end it stays there instead of jumping to the other.
    const to = clamp(a / 270, 0, 1)
    if (Math.abs(to - f) < 0.6) setValue(n.id, fit(n, min + to * (max - min)))
  }
  const p = (r: number, t: number) => `${50 + r * Math.cos(turn(t))} ${50 + r * Math.sin(turn(t))}`
  return (
    <svg ref={box} viewBox="0 0 100 96" className={`dial ${control ? 'control' : ''}`} onPointerDown={drag} onPointerMove={move} role={control ? 'slider' : 'meter'} aria-label={n.label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value}>
      <path d={`M${p(38, 0)}A38 38 0 1 1 ${p(38, 1)}`} className="track" />
      <path d={`M${p(38, 0)}A38 38 0 ${f > 2 / 3 ? 1 : 0} 1 ${p(38, f)}`} className="fill" />
      {ticks(min, max, 5).map((v) => { const t = (v - min) / (max - min); return <g key={v}><path d={`M${p(42, t)}L${p(45, t)}`} className="tick" /><text x={50 + 28 * Math.cos(turn(t))} y={52 + 28 * Math.sin(turn(t))}>{control ? '' : v}</text></g> })}
      {control ? <><circle cx="50" cy="50" r="29" className="cap" /><path d={`M${p(14, f)}L${p(26, f)}`} className="mark" /></> : <><path d={`M50 50L${p(33, f)}`} className="needle" /><circle cx="50" cy="50" r="4" className="hub" /></>}
    </svg>
  )
}

function Bar({ n, value }: { n: Node; value: number }) {
  const { min = 0, max = 10, style } = n.props
  const control = n.kind === 'num_control', upright = style !== 'slider'
  const f = clamp((value - min) / (max - min) || 0, 0, 1)
  const rail = useRef<HTMLDivElement>(null)
  const move = (e: RPointer) => {
    if (!control || !(e.buttons & 1)) return
    e.currentTarget.setPointerCapture(e.pointerId)
    const r = rail.current!.getBoundingClientRect()
    const to = upright ? (r.bottom - e.clientY) / r.height : (e.clientX - r.left) / r.width
    setValue(n.id, fit(n, min + clamp(to, 0, 1) * (max - min)))
  }
  const pc = `${f * 100}%`
  return (
    <div className={`bar ${upright ? 'upright' : ''} ${style} ${control ? 'control' : ''}`} onPointerDown={move} onPointerMove={move} role={control ? 'slider' : 'meter'} aria-label={n.label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value}>
      <div className="rail" ref={rail}><div className="level" style={upright ? { height: pc } : { width: pc }} />{control && <div className="thumb" style={upright ? { bottom: pc } : { left: pc }} />}</div>
      <div className="scale">{ticks(min, max, 5).map((v) => <span key={v} style={{ [upright ? 'bottom' : 'left']: `${((v - min) / (max - min)) * 100}%` }}>{v}</span>)}</div>
    </div>
  )
}

function Bool({ n, value }: { n: Node; value: boolean }) {
  const { style, action } = n.props
  if (n.kind === 'bool_indicator') return <div className={`led ${value ? 'on' : ''}`} role="status" aria-label={`${n.label}: ${value ? 'on' : 'off'}`} />
  const latch = action === 'latch'
  if (style === 'switch') return <button role="switch" aria-checked={!!value} aria-label={n.label} className={`switch ${value ? 'on' : ''}`} onClick={() => setValue(n.id, latch || !value, latch)}><i /></button>
  return <button className={`push ${style} ${value ? 'on' : ''}`} aria-pressed={!!value} onClick={() => setValue(n.id, latch || !value, latch)}>{style === 'stop' ? 'STOP' : n.props.text || 'OK'}</button>
}

function Table({ value }: { value: any }) {
  const list: any[] = Array.isArray(value) ? value : []
  return <div className="array">{list.length ? list.map((v, k) => <div key={k}><i>{k}</i><span>{brief(v)}</span></div>) : <em>empty</em>}</div>
}

function Face({ n }: { n: Node }) {
  const v = useValue(n)
  const num = typeof v === 'number' ? v : 0
  switch (n.kind) {
    case 'num_control':
    case 'num_indicator':
      if (n.props.style === 'numeric') return <Number_ n={n} value={v} />
      return <>{['knob', 'gauge'].includes(n.props.style) ? <Dial n={n} value={num} /> : <Bar n={n} value={num} />}<Number_ n={n} value={v} /></>
    case 'bool_control':
    case 'bool_indicator':
      return <Bool n={n} value={!!v} />
    case 'str_control':
      if (n.props.style === 'path') return <div className="path"><input className="text" value={v ?? ''} aria-label={n.label} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} />{inApp && <button onClick={async () => { const p = await pickPath(); if (p) setValue(n.id, p) }}>Browse…</button>}</div>
      return <textarea className="text" value={v ?? ''} aria-label={n.label} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} />
    case 'str_indicator':
      return <output className="text">{v ?? ''}</output>
    case 'array_indicator':
      return <Table value={v} />
    default:
      return <Plot n={n} />
  }
}

function Widget({ n }: { n: Node }) {
  const chosen = use((s) => s.selected.has(n.id))
  const running = use((s) => s.running)
  const r = n.panel!
  const drag = (e: RPointer, how: 'move' | 'size') => {
    if (e.button !== 0) return
    e.stopPropagation()
    set({ selected: new Set(e.shiftKey ? [...get().selected, n.id] : get().selected.has(n.id) ? get().selected : [n.id]) })
    if (running) return
    const el = e.currentTarget as HTMLElement
    el.setPointerCapture(e.pointerId)
    const first = get().doc, ids = get().selected, step = `panel${Math.random()}`, x = e.clientX, y = e.clientY
    el.onpointermove = (m) => {
      const dx = Math.round((m.clientX - x) / 5) * 5, dy = Math.round((m.clientY - y) / 5) * 5
      edit((d) => ({ ...d, nodes: d.nodes.map((q) => {
        const o = first.nodes.find((f) => f.id === q.id)?.panel
        if (!o || !(how === 'size' ? q.id === n.id : ids.has(q.id))) return q
        return { ...q, panel: how === 'size' ? { ...o, w: Math.max(60, o.w + dx), h: Math.max(48, o.h + dy) } : { ...o, x: Math.max(0, o.x + dx), y: Math.max(0, o.y + dy) } }
      }) }), step)
    }
    el.onpointerup = () => { el.onpointermove = null }
  }
  return (
    <div className={`widget ${n.kind} ${chosen ? 'chosen' : ''} ${running ? 'running' : ''}`} style={{ left: r.x, top: r.y, width: r.w, height: r.h }} onPointerDown={(e) => drag(e, 'move')}
      onContextMenu={(e) => { if (!get().selected.has(n.id)) set({ selected: new Set([n.id]) }); openMenu(e, [{ text: 'Find terminal', do: () => { set({ selected: new Set([n.id]) }); windows('switch') } }, { text: 'Duplicate', do: copySelected, off: running }, { text: 'Delete', do: deleteSelected, off: running }]) }}>
      <label>{n.label}</label>
      <div className="face" onPointerDown={(e) => { if (spec(n.kind).panel === 'control') { e.stopPropagation(); if (!running) set({ selected: new Set([n.id]) }) } }}><Face n={n} /></div>
      {chosen && !running && <div className="corner" onPointerDown={(e) => drag(e, 'size')} />}
    </div>
  )
}

export function PanelView() {
  const nodes = use((s) => s.doc.nodes)
  const name = use((s) => s.doc.name)
  const shown = nodes.filter((n) => n.panel)
  return (
    <div className="panel" onPointerDown={(e) => { if (e.button === 0) { (document.activeElement as HTMLElement | null)?.blur(); set({ selected: new Set() }) } }}
      onContextMenu={(e) => e.preventDefault()}>
      {shown.map((n) => <Widget key={`${name}/${n.id}`} n={n} />)}
      {!shown.length && <p className="hint">Controls and indicators from the Block Diagram window show here.</p>}
    </div>
  )
}
