import { type PointerEvent as RPointer, useEffect, useMemo, useRef, useState } from 'react'
import { brief, copySelected, deleteSelected, openMenu } from './Diagram'
import { type Node, spec } from './model'
import { addOnPanel, toGrid } from './edit'
import { pickPath } from './api'
import { many, one } from './lists'
import { findOther, inApp } from './link'
import { format, parse } from './format'
import { settings } from './settings'
import { type Carry, type Entry, palette } from './Toolbars'
import { Picture } from './pictures'
import { ticks } from './draw'
import { Plot } from './Plot'
import { edit, get, set, setValue, toggleGrid, use, useLive } from './store'

const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v))

function useValue(n: Node) {
  const running = use((s) => s.running)
  const now = useLive((l) => l.values[n.id])
  // Arrays come back shortened; what was typed in is what counts.
  if (n.kind === 'array_control') return n.props.value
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
  const shown = value === undefined ? '0' : typeof value === 'number' ? format(value, n.props.format, n.props.digits) : String(value)
  const step = n.props.rep === 'i32' ? 1 : 10 ** Math.floor(Math.log10(Math.max(1e-9, (n.props.max - n.props.min) / 20)))
  const give = (v: number) => setValue(n.id, n.props.rep === 'i32' ? Math.round(v) : +v.toPrecision(12))
  const done = () => {
    // Untouched text is a rounded number: not to be taken for a new value.
    const v = text === null || text === shown ? undefined : parse(text)
    if (v !== undefined) give(v)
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

const shownRows = 500
/** An array to be typed in: the last, empty line adds an element, a list from
 *  a spreadsheet can be pasted in, and ✕ takes one out. */
function List({ n, value }: { n: Node; value: any[] }) {
  const type: string = n.props.type, bool = type === '[bool]'
  const [text, setText] = useState<{ k: number; s: string } | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const give = (v: any[]) => setValue(n.id, v)
  const put = (k: number, s: string) => {
    const v = one(type, s)
    setText(null)
    if (v === undefined || (k === value.length && s === '') || value[k] === v) return
    give([...value.slice(0, k), v, ...value.slice(k + 1)])
  }
  const go = (k: number) => requestAnimationFrame(() => box.current?.querySelector<HTMLInputElement>(`[data-k="${k}"]`)?.focus())
  const field = (k: number) => {
    const s = text?.k === k ? text.s : k < value.length ? String(value[k]) : ''
    return (
      <input data-k={k} value={s} placeholder={k === value.length ? 'add' : ''} aria-label={`${n.label} ${k === value.length ? 'new element' : k}`}
        onFocus={(e) => e.target.select()} onChange={(e) => setText({ k, s: e.target.value })} onBlur={() => { if (text?.k === k) put(k, text.s) }}
        onPaste={(e) => {
          const all = many(type, e.clipboardData.getData('text'))
          if (!all) return
          e.preventDefault()
          setText(null)
          give([...value.slice(0, k), ...all, ...value.slice(k + all.length)])
        }}
        onKeyDown={(e) => {
          e.stopPropagation()
          if (e.key === 'Escape') return setText(null)
          const to = { Enter: 1, ArrowDown: 1, ArrowUp: -1 }[e.key]
          if (!to) return
          e.preventDefault()
          if (text?.k === k) put(k, text.s)
          go(Math.max(0, k + to))
        }} />
    )
  }
  const rows = Math.min(value.length, shownRows)
  return (
    <div className="array control" ref={box}>
      {value.slice(0, rows).map((v, k) => (
        <div key={k}><i>{k}</i>{bool ? <input type="checkbox" checked={!!v} aria-label={`${n.label} ${k}`} onChange={(e) => give(value.map((q, i) => (i === k ? e.target.checked : q)))} /> : field(k)}
          <button tabIndex={-1} title="Take this element out" aria-label={`Take out element ${k}`} onClick={() => { setText(null); give(value.filter((_, i) => i !== k)) }}>✕</button></div>
      ))}
      {value.length > rows && <em>… and {value.length - rows} more</em>}
      <div className="new"><i>{value.length}</i>{bool ? <button onClick={() => give([...value, false])}>add</button> : field(value.length)}</div>
    </div>
  )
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
    case 'array_control':
      return <List n={n} value={v ?? []} />
    case 'array_indicator':
      return <Table value={v} />
    default:
      return <Plot n={n} />
  }
}

function Widget({ n, found }: { n: Node; found: boolean }) {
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
    let moved = false
    el.onpointermove = (m) => {
      if (!moved && Math.abs(m.clientX - x) + Math.abs(m.clientY - y) < 4) return
      moved = true
      const far = how === 'size' ? { x: r.x + r.w, y: r.y + r.h } : r, on = get().grid && !m.altKey
      const [dx, dy] = [[far.x, m.clientX - x], [far.y, m.clientY - y]].map(([at, by]) => (on ? toGrid(at, by) : Math.round(by)))
      edit((d) => ({ ...d, nodes: d.nodes.map((q) => {
        const o = first.nodes.find((f) => f.id === q.id)?.panel
        if (!o || !(how === 'size' ? q.id === n.id : ids.has(q.id))) return q
        return { ...q, panel: how === 'size' ? { ...o, w: Math.max(60, o.w + dx), h: Math.max(48, o.h + dy) } : { ...o, x: Math.max(0, o.x + dx), y: Math.max(0, o.y + dy) } }
      }) }), step)
    }
    el.onpointerup = () => { el.onpointermove = null }
  }
  // To where it is on the diagram. While it runs, a control is there to be used; the little arrows always are.
  const toBlock = (e: React.MouseEvent) => {
    const el = e.target as Element
    if (e.defaultPrevented || el.closest('.number button, .array button') || (running && spec(n.kind).panel === 'control' && !el.closest('label'))) return
    findOther(n.id)
  }
  return (
    <div data-widget={n.id} className={`widget ${n.kind} ${chosen ? 'chosen' : ''} ${found ? 'found' : ''} ${running ? 'running' : ''}`} style={{ left: r.x, top: r.y, width: r.w, height: r.h }} onPointerDown={(e) => drag(e, 'move')} onDoubleClick={toBlock}
      onContextMenu={(e) => { if (!get().selected.has(n.id)) set({ selected: new Set([n.id]) }); openMenu(e, [...settings(n), null, { text: 'Find on the Block Diagram', do: () => findOther(n.id) }, { text: 'Duplicate', do: copySelected, off: running }, { text: 'Delete', do: deleteSelected, off: running }]) }}>
      <label>{n.label}</label>
      <div className="face" onPointerDown={(e) => { if (spec(n.kind).panel === 'control') { e.stopPropagation(); if (!running) set({ selected: new Set([n.id]) }) } }}><Face n={n} /></div>
      {chosen && !running && <div className="corner" onPointerDown={(e) => drag(e, 'size')} />}
    </div>
  )
}

/** What was picked goes with the pointer, as large as it will be, until a click puts it down. */
function Placing({ box }: { box: React.RefObject<HTMLDivElement | null> }) {
  const tool = use((s) => s.placing)!, grid = use((s) => s.grid)
  const [at, setAt] = useState<{ x: number; y: number } | null>(null)
  const { w, h } = useMemo(() => addOnPanel(get().doc, tool.kind, tool.props, 0, 0)[1].panel!, [tool])
  const spot = (e: { clientX: number; clientY: number }) => {
    const el = box.current!, r = el.getBoundingClientRect()
    const p = [e.clientX - r.left + el.scrollLeft - 20, e.clientY - r.top + el.scrollTop - 20].map((v) => Math.max(0, Math.round(v)))
    const [x, y] = grid ? p.map((v) => v + toGrid(v, 0)) : p
    return { x, y }
  }
  useEffect(() => {
    // Carried from the palette's window: the pointer still belongs to that one.
    const carry = (e: Event) => { const c = (e as CustomEvent<Carry>).detail; setAt(spot({ clientX: c.x, clientY: c.y })) }
    addEventListener('klab-carry', carry)
    return () => removeEventListener('klab-carry', carry)
  })
  return (
    <>
      <div className="put-here" onPointerMove={(e) => setAt(spot(e))} onPointerDown={(e) => { e.stopPropagation(); if (e.button === 0) putOnPanel(tool, spot(e)) }}
        onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); set({ placing: null }) }} />
      {at && <div className="widget placing" style={{ left: at.x, top: at.y, width: w, height: h }}><label>{tool.title}</label><div className="face"><Picture kind={tool.kind} title={tool.title} size={Math.min(64, h - 34)} /></div></div>}
    </>
  )
}
const putOnPanel = (e: Entry, p: { x: number; y: number }) => edit((d) => { const [next, n] = addOnPanel(d, e.kind, e.props, p.x, p.y); set({ selected: new Set([n.id]), placing: null }); return next })

export function PanelView() {
  const placing = use((s) => s.placing && !s.running)
  const nodes = use((s) => s.doc.nodes)
  const name = use((s) => s.doc.name)
  const [found, setFound] = useState('')
  useEffect(() => {
    let t = 0
    const go = (e: Event) => {
      const id = (e as CustomEvent<string>).detail
      setFound('')
      requestAnimationFrame(() => { setFound(id); document.querySelector(`[data-widget="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }) })
      clearTimeout(t)
      t = window.setTimeout(() => setFound(''), 1600)
    }
    addEventListener('klab-found', go)
    return () => removeEventListener('klab-found', go)
  }, [])
  const box = useRef<HTMLDivElement>(null)
  // A tool dragged here from the palette's own window.
  useEffect(() => {
    const carry = (e: Event) => {
      const { e: tool, x, y, drop } = (e as CustomEvent<Carry>).detail, el = box.current!, r = el.getBoundingClientRect()
      if (x < r.left || x > r.right || y < r.top || y > r.bottom) return void (get().placing && set({ placing: null }))
      if (!drop) return void (get().placing?.title !== tool.title && set({ placing: tool }))
      const p = [x - r.left + el.scrollLeft - 20, y - r.top + el.scrollTop - 20].map((v) => Math.max(0, Math.round(v)))
      const [px, py] = get().grid ? p.map((v) => v + toGrid(v, 0)) : p
      putOnPanel(tool, { x: px, y: py })
    }
    addEventListener('klab-carry', carry)
    return () => removeEventListener('klab-carry', carry)
  }, [])
  const shown = nodes.filter((n) => n.panel), grid = use((s) => s.grid)
  return (
    <div ref={box} className={`panel ${grid ? 'grid' : ''}`} onPointerDown={(e) => { if (e.button === 0) { (document.activeElement as HTMLElement | null)?.blur(); set({ selected: new Set() }) } }}
      onContextMenu={(e) => {
        if (get().running) return e.preventDefault()
        const box = e.currentTarget, r = box.getBoundingClientRect(), x = e.clientX - r.left + box.scrollLeft, y = e.clientY - r.top + box.scrollTop
        const [px, py] = get().grid ? [x + toGrid(x, 0), y + toGrid(y, 0)] : [x, y].map(Math.round)
        openMenu(e, [...palette(true, (q) => edit((d) => { const [next, n] = addOnPanel(d, q.kind, q.props, px, py); set({ selected: new Set([n.id]) }); return next })), null, { text: 'Snap to grid', ticked: grid, do: toggleGrid }])
      }}>
      {shown.map((n) => <Widget key={`${name}/${n.id}`} n={n} found={found === n.id} />)}
      {placing && <Placing box={box} />}
      {!shown.length && <p className="hint">Right-click to put a control or an indicator here.</p>}
    </div>
  )
}
