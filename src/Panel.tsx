import { listen } from './panelEvents'
import { Beacon, useFound } from './Beacon'
import { themeOf } from './theme'
import { type PointerEvent as RPointer, useEffect, useMemo, useRef, useState } from 'react'
import { brief, copySelected, deleteSelected, openMenu } from './Diagram'
import { type Node, look, spec } from './model'
import { addOnPanel, toGrid } from './edit'
import { pickPath } from './api'
import { fromLine, isList, many, one, toLine } from './lists'
import { findOther, inApp, playing } from './link'
import { toolsWindow } from './toolsLink'
import { readComplex } from './complex'
import { format, parse } from './format'
import { dressed, type Looks } from './looks'
import { looksMenu, settings, localMenu, turnMenu } from './settings'
import { itemsOf, listed } from './faces'
import { flags, pulled, scales } from './art'
import { type Carry, type Entry, palette } from './Toolbars'
import { Picture } from './pictures'
import { ticks } from './draw'
import { ImageView } from './ImageView'
import { Plot } from './Plot'
import { edit, findPorts, get, set, setValue, toggleGrid, use, useLive, clusterAt } from './store'
import { blank, isCluster, parts } from './clusters'
import { hidden, isTab, settle, withPages } from './pages'

const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v))

function useValue(n: Node) {
  const running = use((s) => s.running)
  const now = useLive((l) => l.values[n.id])
  // Arrays come back shortened; what was typed in is what counts.
  if (n.kind === 'array_control' || n.kind === 'cluster_control') return n.props.value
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

/** A complex number is typed as a text: 3 + 4i. */
function Complex({ n, value }: { n: Node; value: unknown }) {
  const [text, setText] = useState<string | null>(null), shown = String(value ?? '0 + 0i')
  if (n.kind !== 'num_control') return <output className="number">{shown}</output>
  const done = () => { const v = text === null ? undefined : readComplex(text); if (v) setValue(n.id, v); setText(null) }
  return <div className="number control"><input value={text ?? shown} spellCheck={false} aria-label={n.label} title="Such as 3 + 4i" onChange={(e) => setText(e.target.value)} onBlur={done} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter') done(); if (e.key === 'Escape') setText(null) }} /></div>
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

function Dial({ n, value }: { n: Node; value: number }) {
  const { min = 0, max = 10, style } = n.props
  const control = n.kind === 'num_control', half = style === 'meter', from = half ? -180 : -225, sweep = half ? 180 : 270
  const turn = (f: number) => ((from + sweep * f) * Math.PI) / 180
  const f = clamp((value - min) / (max - min) || 0, 0, 1)
  const box = useRef<SVGSVGElement>(null)
  const drag = (e: RPointer) => {
    if (!control || e.button !== 0) return
    e.currentTarget.setPointerCapture(e.pointerId)
    move(e)
  }
  const move = (e: RPointer) => {
    if (!control || !(e.buttons & 1)) return
    // In the drawing's own units: it is not always as large as its box.
    const m = box.current!.getScreenCTM()!.inverse(), x = m.a * e.clientX + m.e, y = m.d * e.clientY + m.f
    let a = (Math.atan2(y - 50, x - 50) * 180) / Math.PI - from
    if (a >= 180 + sweep / 2) a -= 360
    // Past either end it stays there instead of jumping to the other.
    const to = clamp(a / sweep, 0, 1)
    if (Math.abs(to - f) < 0.6) setValue(n.id, fit(n, min + to * (max - min)))
  }
  const p = (r: number, t: number) => `${50 + r * Math.cos(turn(t))} ${50 + r * Math.sin(turn(t))}`
  const words = style !== 'knob'
  return (
    <svg ref={box} viewBox={half ? '0 0 100 60' : '0 0 100 96'} className={`dial ${style} ${control ? 'control' : ''}`} onPointerDown={drag} onPointerMove={move} role={control ? 'slider' : 'meter'} aria-label={n.label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value}>
      <circle cx="50" cy="50" r="48" className="plate" />
      <path d={`M${p(38, 0)}A38 38 0 ${half ? 0 : 1} 1 ${p(38, 1)}`} className="track" />
      <path d={`M${p(38, 0)}A38 38 0 ${f * sweep > 180 ? 1 : 0} 1 ${p(38, f)}`} className="fill" />
      {ticks(min, max, 5).map((v) => { const t = (v - min) / (max - min); return <g key={v}><path d={`M${p(42, t)}L${p(45, t)}`} className="tick" />{words && <text x={50 + (style === 'dial' ? 30.5 : 28) * Math.cos(turn(t))} y={52 + (style === 'dial' ? 30.5 : 28) * Math.sin(turn(t))}>{v}</text>}</g> })}
      {style === 'knob' ? <><circle cx="50" cy="50" r="29" className="cap" /><circle cx="50" cy="50" r="29" className="sheen" fill="url(#sheen)" /><path d={`M${p(14, f)}L${p(26, f)}`} className="mark" /></>
        : style === 'dial' ? <><circle cx="50" cy="50" r="19" className="cap" /><circle cx="50" cy="50" r="19" className="sheen" fill="url(#sheen)" /><path d={`M${p(8, f)}L${p(23, f)}`} className="mark" /></>
          : <><path d={`M50 50L${p(33, f)}`} className="needle" /><circle cx="50" cy="50" r="4" className="hub" /></>}
    </svg>
  )
}

const uprights = new Set(['vslider', 'vpointer', 'vround', 'vscroll', 'vprogress', 'vgrad', 'tank', 'thermometer'])
function Bar({ n, value }: { n: Node; value: number }) {
  const { min = 0, max = 10, style } = n.props
  const control = n.kind === 'num_control', upright = uprights.has(style), what = /^[hv]/.test(style) && style !== 'vslider' ? style.slice(1) : upright && style !== 'vslider' ? style : 'fill'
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
    <div className={`bar ${upright ? 'upright' : ''} ${what} ${control ? 'control' : ''}`} onPointerDown={move} onPointerMove={move} role={control ? 'slider' : 'meter'} aria-label={n.label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value}>
      <div className="rail" ref={rail}><div className="level" style={upright ? { height: pc } : { width: pc }} />{(control || what === 'pointer' || what === 'scroll') && <div className="thumb" style={upright ? { bottom: pc } : { left: pc }} />}</div>
      {what !== 'scroll' && what !== 'progress' && <div className="scale">{ticks(min, max, 5).map((v) => <span key={v} style={{ [upright ? 'bottom' : 'left']: `${((v - min) / (max - min)) * 100}%` }}>{v}</span>)}</div>}
    </div>
  )
}

/** One of several words; the value is its number, from 0. */
/** The name of a serial port, with those of this computer to choose from. */
function PortName({ n, value }: { n: Node; value: string }) {
  const ports = use((s) => s.ports.serial)
  return <><input className="text one" list={`list${n.id}`} value={value} aria-label={n.label} onFocus={findPorts} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} />
    <datalist id={`list${n.id}`}>{ports.map((t) => <option key={t} value={t} />)}</datalist></>
}
function Choices({ n, value }: { n: Node; value: number }) {
  const items = itemsOf(n.props), at = Math.round(value), control = n.kind === 'num_control'
  if (n.props.style === 'radio') return <div className="radio" role="radiogroup" aria-label={n.label}>{items.map((t, k) => <button key={k} role="radio" aria-checked={k === at} disabled={!control} className={k === at ? 'on' : ''} onClick={() => setValue(n.id, k)}><i />{t}</button>)}</div>
  // A Tab Control: its tabs, and under them the room for what lives on its pages.
  if (n.props.style === 'pages') return <><div className={`tabs pages as-${n.props.tabs || 'auto'}`} role="tablist" aria-label={n.label}>{items.map((t, k) => <button key={k} role="tab" aria-selected={k === at} className={k === at ? 'on' : ''} onClick={() => setValue(n.id, k)}>{t}</button>)}</div><div className="page-body" /></>
  if (n.props.style === 'tabs' || n.props.style === 'listbox') return <div className={n.props.style} role="radiogroup" aria-label={n.label}>{items.map((t, k) => <button key={k} role="radio" aria-checked={k === at} disabled={!control} className={k === at ? 'on' : ''} onClick={() => setValue(n.id, k)}>{t}</button>)}</div>
  if (!control) return <output className="number">{items[at] ?? at}</output>
  if (n.props.style === 'enum') { const go = (by: number) => items.length && setValue(n.id, (((at + by) % items.length) + items.length) % items.length); return <div className="number control enum"><output>{items[at] ?? at}</output><span><button aria-label="Next" onClick={() => go(1)}>▲</button><button aria-label="Previous" onClick={() => go(-1)}>▼</button></span></div> }
  return <select className="ring" value={at} aria-label={n.label} onChange={(e) => setValue(n.id, +e.target.value)}>{items.map((t, k) => <option key={k} value={k}>{t}</option>)}{!(at in items) && <option value={at}>{at}</option>}</select>
}
function Stepper({ n, value }: { n: Node; value: number }) {
  const step = n.props.rep === 'i32' ? 1 : 10 ** Math.floor(Math.log10(Math.max(1e-9, (n.props.max - n.props.min) / 20)))
  const go = (by: number) => setValue(n.id, +(value + by).toPrecision(12)), off = n.kind !== 'num_control'
  return <div className="stepper"><button disabled={off} aria-label="Less" onClick={() => go(-step)}>−</button><Number_ n={n} value={value} /><button disabled={off} aria-label="More" onClick={() => go(step)}>+</button></div>
}

/** A number drawn by art.ts, dragged there if it is a control. */
function Drawn({ n, value }: { n: Node; value: number }) {
  const { min = 0, max = 10, style } = n.props, [w, h, draw, pull] = scales[style], items = listed.has(style) ? itemsOf(n.props) : [], control = n.kind === 'num_control' && (!!pull || !!items.length)
  const f = clamp((value - min) / (max - min) || 0, 0, 1), box = useRef<SVGSVGElement>(null)
  const move = (e: RPointer) => {
    if (!control || !(e.buttons & 1)) return
    e.currentTarget.setPointerCapture(e.pointerId)
    if (!pull) { if (e.type === 'pointerdown') setValue(n.id, (Math.round(value) + 1) % items.length); return }
    const m = box.current!.getScreenCTM()!.inverse()
    setValue(n.id, fit(n, min + pulled(pull, m.a * e.clientX + m.e, m.d * e.clientY + m.f, f) * (max - min)))
  }
  const inside = draw({ f, min, max, items, at: clamp(Math.round(value), 0, Math.max(0, items.length - 1)), shown: format(value, n.props.format, n.props.digits) })
  return <svg ref={box} className={`art ${control ? 'control' : ''}`} viewBox={`0 0 ${w} ${h}`} role={control ? 'slider' : 'meter'} aria-label={n.label} aria-valuemin={items.length ? 0 : min} aria-valuemax={items.length ? items.length - 1 : max} aria-valuenow={value} aria-valuetext={items[Math.round(value)]} onPointerDown={move} onPointerMove={move} dangerouslySetInnerHTML={{ __html: inside }} />
}

const since1904 = 2082844800
/** Seconds since 1904, as text for a date field or in the user's own way. */
const localDate = (v: number) => { const d = new Date((v - since1904) * 1000); return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 19) }
const isDate = (v: number) => v !== 0 && Math.abs(v - since1904) < 8.6e12
const hex = (v: number) => `#${(Math.round(clamp(v, 0, 0xffffff)) || 0).toString(16).padStart(6, '0')}`
function Stamp({ n, value }: { n: Node; value: number }) {
  if (n.kind === 'num_control') return <div className="stamp"><input className="text one" type="datetime-local" step={1} aria-label={n.label} value={isDate(value) ? localDate(value) : ''} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => { const t = new Date(e.target.value).getTime(); if (!Number.isNaN(t)) setValue(n.id, t / 1000 + since1904) }} /><button onClick={() => setValue(n.id, Date.now() / 1000 + since1904)}>Now</button></div>
  return <output className="number when">{isDate(value) ? new Date((value - since1904) * 1000).toLocaleString() : '--:--:--'}</output>
}
function Hands({ n, value }: { n: Node; value: number }) {
  const d = new Date((isDate(value) ? value - since1904 : 0) * 1000), [h, m, s] = isDate(value) ? [d.getHours(), d.getMinutes(), d.getSeconds()] : [0, 0, 0]
  const hand = (turn: number, r: number, name: string) => <path className={name} d={`M50 50L${50 + r * Math.sin(turn * 2 * Math.PI)} ${50 - r * Math.cos(turn * 2 * Math.PI)}`} />
  return <svg className="art hands" viewBox="0 0 100 100" role="img" aria-label={`${n.label}: ${isDate(value) ? d.toLocaleTimeString() : 'no time'}`}><circle cx="50" cy="50" r="46" />{Array.from({ length: 12 }, (_, k) => <path key={k} className="tick" d="M50 7V13" transform={`rotate(${k * 30} 50 50)`} />)}{hand((h % 12) / 12 + m / 720, 24, 'h')}{hand(m / 60 + s / 3600, 34, 'm')}{hand(s / 60, 38, 's')}</svg>
}
function Colour({ n, value }: { n: Node; value: number }) {
  if (n.kind === 'num_control') return <input className="swatch" type="color" aria-label={n.label} value={hex(value)} onChange={(e) => setValue(n.id, parseInt(e.target.value.slice(1), 16))} />
  return <div className="swatch" role="img" aria-label={`${n.label}: ${hex(value)}`} style={{ background: hex(value) }} />
}

/** Boxes, lines, arrows and words that only look nice. */
function Decoration({ n, open, setOpen }: { n: Node; open: boolean; setOpen: (on: boolean) => void }) {
  const { style, text = '', size } = n.props
  const give = (v: string) => { setOpen(false); if (v !== text) edit((d) => ({ ...d, nodes: d.nodes.map((q) => (q.id === n.id ? { ...q, props: { ...q.props, text: v } } : q)) })) }
  const { w, h } = n.panel!, W = Math.max(1, w), H = Math.max(1, h)
  const arrows: Record<string, string> = { right: `M4 ${H / 2}H${W - 6}M${W - 16} ${H / 2 - 9}L${W - 5} ${H / 2}L${W - 16} ${H / 2 + 9}`, left: `M${W - 4} ${H / 2}H6M16 ${H / 2 - 9}L5 ${H / 2}L16 ${H / 2 + 9}`, up: `M${W / 2} ${H - 4}V6M${W / 2 - 9} 16L${W / 2} 5L${W / 2 + 9} 16`, under: `M${W / 2} 4V${H - 6}M${W / 2 - 9} ${H - 16}L${W / 2} ${H - 5}L${W / 2 + 9} ${H - 16}`, across: `M2 ${H / 2}H${W - 2}`, down: `M${W / 2} 2V${H - 2}` }
  if (arrows[style]) return <svg className="line" viewBox={`0 0 ${W} ${H}`}><path d={arrows[style]} /></svg>
  if (!['words', 'title', 'frame'].includes(style)) return <div className={`decor ${style}`} />
  const field = <textarea autoFocus defaultValue={text} aria-label="Text" onFocus={(e) => e.target.select()} onPointerDown={(e) => e.stopPropagation()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') setOpen(false) }} onBlur={(e) => give(e.target.value)} />
  return <div className={`decor ${style}`} style={size ? { fontSize: size } : undefined}>{open ? field : <span>{text}</span>}</div>
}

function Bool({ n, value }: { n: Node; value: boolean }) {
  const { style, action, texts } = n.props, text = texts?.[+!!value] || n.props.text
  const name = `${n.label}: ${value ? 'on' : 'off'}`, on = value ? 'on' : ''
  if (style === 'led' || style === 'square') return n.kind === 'bool_indicator' ? <div className={`led ${style} ${on}`} role="status" aria-label={name} /> : <button className={`led ${style} ${on}`} aria-pressed={!!value} aria-label={n.label} onClick={() => setValue(n.id, action === 'latch' || !value, action === 'latch')} />
  const latch = action === 'latch', off = n.kind === 'bool_indicator'
  const press = { disabled: off, onClick: () => setValue(n.id, latch || !value, latch) }
  if (flags[style]) {
    const [w, h, draw] = flags[style]
    return <button className="drawn" aria-pressed={!!value} aria-label={off ? name : n.label} {...press}><svg className="art" viewBox={`0 0 ${w} ${h}`} dangerouslySetInnerHTML={{ __html: draw(!!value, text ?? '') }} /></button>
  }
  if (['switch', 'vswitch', 'slide', 'rocker', 'toggle'].includes(style)) return <button role="switch" aria-checked={!!value} aria-label={n.label} className={`switch ${style} ${on}`} {...press}><i /></button>
  if (style === 'check') return <button role="checkbox" aria-checked={!!value} className={`check ${on}`} {...press}><i>{value ? '✓' : ''}</i>{text || (value ? 'On' : 'Off')}</button>
  if (style === 'plate') return <button className={`plate ${on}`} aria-label={name} {...press}>{value ? 'ON' : 'OFF'}</button>
  return <button className={`push ${style} ${on}`} aria-pressed={!!value} {...press}>{style === 'stop' ? text || 'STOP' : <>{style === 'lamp' && <i />}{text || (style === 'round' ? '' : 'OK')}</>}</button>
}

function Table({ value, style }: { value: any; style?: string }) {
  const list: any[] = Array.isArray(value) ? value : []
  if (style === 'lights') return <div className="lights">{list.slice(0, 256).map((v, k) => <i key={k} className={v ? 'on' : ''} title={String(k)} />)}{!list.length && <em>empty</em>}</div>
  if (style === 'columns') {
    const v = list.slice(0, 400).map((q) => (typeof q === 'number' && Number.isFinite(q) ? q : +q || 0)), top = Math.max(0, ...v), low = Math.min(0, ...v), all = top - low || 1
    return <svg className="columns" viewBox={`0 0 ${Math.max(1, v.length)} 100`} preserveAspectRatio="none" role="img" aria-label={`${v.length} bars`}>{v.map((q, k) => <rect key={k} x={k + 0.1} width={0.8} y={(100 * (top - Math.max(q, 0))) / all} height={(100 * Math.abs(q)) / all}><title>{`${k}: ${q}`}</title></rect>)}</svg>
  }
  if (style === 'lines') return <div className="array lines">{list.map((v, k) => <div key={k}>{typeof v === 'string' ? v : brief(v)}</div>)}{!list.length && <em>empty</em>}</div>
  if (style === 'table') {
    const rows = list.slice(0, 500).map((q) => (Array.isArray(q) ? q.slice(0, 100) : [q])), wide = Math.max(0, ...rows.map((q) => q.length))
    return <div className="array grid"><table><thead><tr><th />{Array.from({ length: wide }, (_, k) => <th key={k}>{k}</th>)}</tr></thead><tbody>{rows.map((q, k) => <tr key={k}><th>{k}</th>{Array.from({ length: wide }, (_, c) => <td key={c}>{q[c] === undefined ? '' : typeof q[c] === 'string' ? q[c] : brief(q[c])}</td>)}</tr>)}</tbody></table>{!list.length && <em>empty</em>}</div>
  }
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

/** An array of clusters is a table with the names above it. */
function Listed({ n, value }: { n: Node; value: any }) {
  const type = use((s) => clusterAt(s, n.id, 'value')), all = type?.startsWith('[{') ? parts(type.slice(1, -1)) : []
  if (!all.length || (n.props.style ?? 'shown') !== 'shown' && n.props.style !== 'table') return <Table value={value} style={n.props.style} />
  const rows: any[] = Array.isArray(value) ? value.slice(0, 500) : []
  return <div className="array grid"><table><thead><tr><th />{all.map((p) => <th key={p.name}>{p.name}</th>)}</tr></thead><tbody>{rows.map((q, k) => <tr key={k}><th>{k}</th>{all.map((_, c) => <td key={c}>{typeof q?.[c] === 'string' ? q[c] : brief(q?.[c])}</td>)}</tr>)}</tbody></table>{!rows.length && <em>empty</em>}</div>
}

/** The elements one below the other, each with its name. */
function Cluster({ n, value }: { n: Node; value: any }) {
  const wired = use((s) => clusterAt(s, n.id, 'value'))
  const type = n.kind === 'cluster_control' ? n.props.type : wired
  if (!parts(type).length) return <div className="cluster-box empty"><em>Wire a cluster to it</em></div>
  return <Elements type={type!} value={value} name={n.label} give={n.kind === 'cluster_control' ? (v) => setValue(n.id, v) : undefined} />
}
export function Elements({ type, value, name, give }: { type: string; value: any; name: string; give?: (v: any[]) => void }) {
  const list = parts(type), all = list.map((p, k) => value?.[k] ?? blank(p.type))
  return <div className="cluster-box">{list.map((p, k) => {
    const v = all[k], put = give && ((x: any) => give(all.map((q, i) => (i === k ? x : q)))), title = `${name}: ${p.name}`
    if (isCluster(p.type)) return <fieldset key={k}><legend>{p.name}</legend><Elements type={p.type} value={v} name={title} give={put} /></fieldset>
    return <div className="element" key={k}><span>{p.name}</span>{
      p.type === 'bool' ? put ? <button role="switch" aria-checked={!!v} aria-label={title} className={`switch ${v ? 'on' : ''}`} onClick={() => put(!v)}><i /></button> : <div className={`led ${v ? 'on' : ''}`} role="status" aria-label={`${title}: ${v ? 'on' : 'off'}`} />
      : put ? <Field type={p.type} value={v} title={title} give={put} />
      : <output className={p.type === 'str' ? 'words' : ''} style={{ color: look(p.type).colour }}>{typeof v === 'string' && p.type === 'str' ? v : brief(v)}</output>}</div>
  })}</div>
}
/** A number, a text or a list, taken over when it is left or with Enter. */
function Field({ type, value, title, give }: { type: string; value: any; title: string; give: (v: any) => void }) {
  const [text, setText] = useState<string | null>(null), array = isList(type)
  const done = () => {
    if (text === null) return
    const v = array ? fromLine(type, text) : one(`[${type}]`, text)
    setText(null)
    if (v !== null && v !== undefined && v !== value) give(v)
  }
  return <input value={text ?? (array ? toLine(value) : String(value))} aria-label={title} title={array ? 'Separate them by commas' : undefined} className={type === 'str' ? 'words' : ''} onFocus={(e) => e.target.select()} onChange={(e) => setText(e.target.value)} onBlur={done}
    onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter') done(); if (e.key === 'Escape') setText(null) }} />
}

function Face({ n }: { n: Node }) {
  const v = useValue(n)
  const num = typeof v === 'number' ? v : 0
  switch (n.kind) {
    case 'num_control':
    case 'num_indicator':
      if (n.props.rep === 'cdb') return <Complex n={n} value={v} />
      if (n.props.style === 'stamp' || n.props.style === 'stamped') return <Stamp n={n} value={num} />
      if (n.props.style === 'hands') return <Hands n={n} value={num} />
      if (n.props.style === 'colour' || n.props.style === 'swatch') return <Colour n={n} value={num} />
      if (n.props.style === 'numeric') return <Number_ n={n} value={v} />
      if (n.props.style === 'stepper') return <Stepper n={n} value={num} />
      if (n.props.style === 'digital') return <div className="digital"><Number_ n={n} value={v} /></div>
      if (n.props.style === 'seven' || n.props.style === 'selector') return <Drawn n={n} value={num} />
      if (listed.has(n.props.style)) return <Choices n={n} value={num} />
      return <>{['knob', 'dial', 'gauge', 'meter'].includes(n.props.style) ? <Dial n={n} value={num} /> : scales[n.props.style] ? <Drawn n={n} value={num} /> : <Bar n={n} value={num} />}<Number_ n={n} value={v} /></>
    case 'bool_control':
    case 'bool_indicator':
      return <Bool n={n} value={!!v} />
    case 'str_control':
      if (n.props.style === 'path' || n.props.style === 'folder') return <div className="path"><input className="text" value={v ?? ''} aria-label={n.label} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} />{inApp && <button onClick={async () => { const p = await pickPath(n.props.style === 'folder'); if (p) setValue(n.id, p) }}>Browse…</button>}</div>
      if (n.props.style === 'port') return <PortName n={n} value={v ?? ''} />
      if (n.props.style === 'combo') return <><input className="text one" list={`list${n.id}`} value={v ?? ''} aria-label={n.label} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} /><datalist id={`list${n.id}`}>{itemsOf(n.props).map((t) => <option key={t} value={t} />)}</datalist></>
      if (n.props.style === 'line' || n.props.style === 'password' || n.props.style === 'search') return <input className={`text one ${n.props.style}`} type={n.props.style === 'password' ? 'password' : 'text'} value={v ?? ''} aria-label={n.label} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} />
      return <textarea className={`text ${n.props.style ?? ''}`} spellCheck={n.props.style !== 'code'} value={v ?? ''} aria-label={n.label} onKeyDown={(e) => e.stopPropagation()} onChange={(e) => setValue(n.id, e.target.value)} />
    case 'any_indicator':
      return <output className="text">{typeof v === 'string' || v == null ? v ?? '' : JSON.stringify(v)}</output>
    case 'str_indicator':
      return <output className={`text ${n.props.style ?? ''}`}>{v ?? ''}</output>
    case 'array_control':
      return <List n={n} value={v ?? []} />
    case 'array_indicator':
      return <Listed n={n} value={v} />
    case 'cluster_control':
    case 'cluster_indicator':
      return <Cluster n={n} value={v} />
    case 'img_view':
      return <ImageView n={n} />
    default:
      return <Plot n={n} />
  }
}

function Widget({ n: drawn }: { n: Node }) {
  // As Property Nodes have made it look.
  const now = useLive((l) => (l.looks?.[drawn.id] ? JSON.stringify(l.looks[drawn.id]) : '')), [n, l] = useMemo(() => { const l: Looks = now ? JSON.parse(now) : {}; return [dressed(drawn, now ? l : undefined), l] }, [drawn, now])
  // What has no look of its own has the theme's.
  const worn = use((s) => s.theme), skin = n.props.skin || (n.kind !== 'decor' ? themeOf(worn).skin : '')
  /** The text of a decoration is being changed. */
  const [typing, setTyping] = useState(false)
  const chosen = use((s) => s.selected.has(n.id))
  const running = use((s) => s.running)
  // On a page of a Tab Control that is not in front it is not there, whether the program runs or not.
  const tabNow = useLive((l) => { const p = drawn.props.page; return typeof p === 'string' ? l.values[p.slice(0, p.lastIndexOf('#'))] : undefined })
  const away = use((s) => hidden(drawn, s.doc.nodes, s.running ? tabNow : undefined))
  const r = n.panel!
  const drag = (e: RPointer, how: 'move' | 'size') => {
    if (e.button !== 0) return
    e.stopPropagation()
    if (playing) return
    set({ selected: new Set(e.shiftKey ? [...get().selected, n.id] : get().selected.has(n.id) ? get().selected : [n.id]) })
    if (running) return
    const el = e.currentTarget as HTMLElement
    el.setPointerCapture(e.pointerId)
    const first = get().doc, ids = how === 'move' ? withPages(get().doc.nodes, get().selected) : get().selected, step = `panel${Math.random()}`, x = e.clientX, y = e.clientY
    let moved = false
    el.onpointermove = (m) => {
      if (!moved && Math.abs(m.clientX - x) + Math.abs(m.clientY - y) < 4) return
      moved = true
      const far = how === 'size' ? { x: r.x + r.w, y: r.y + r.h } : r, on = get().grid && !m.altKey
      const [dx, dy] = [[far.x, m.clientX - x], [far.y, m.clientY - y]].map(([at, by]) => (on ? toGrid(at, by) : Math.round(by)))
      edit((d) => ({ ...d, nodes: d.nodes.map((q) => {
        const o = first.nodes.find((f) => f.id === q.id)?.panel
        if (!o || !(how === 'size' ? q.id === n.id : ids.has(q.id))) return q
        return { ...q, panel: how === 'size' ? { ...o, w: Math.max(n.kind === 'decor' ? 10 : 60, o.w + dx), h: Math.max(n.kind === 'decor' ? 10 : 48, o.h + dy) } : { ...o, x: Math.max(0, o.x + dx), y: Math.max(0, o.y + dy) } }
      }) }), step)
    }
    // Put down on a Tab Control it lives on the page in front; dragged off it, on none.
    el.onpointerup = () => { el.onpointermove = null; if (moved && how === 'move') edit((d) => ({ ...d, nodes: settle(d.nodes, ids) }), step) }
  }
  // To where it is on the diagram. While it runs, a control is there to be used; the little arrows always are.
  const toBlock = (e: React.MouseEvent) => {
    if (playing) return
    const el = e.target as Element
    if (n.kind === 'decor') return void (running || setTyping(true))
    if (e.defaultPrevented || el.closest('.number button, .array button, .stepper button') || (running && spec(n.kind).panel === 'control' && !el.closest('label'))) return
    findOther(n.id)
  }
  if (away) return null
  return (
    <div data-widget={n.id} className={`widget ${n.kind} ${skin ? `skin ${skin}` : ''} ${chosen ? 'chosen' : ''} ${running ? 'running' : ''} ${l.visible === false ? 'gone' : ''} ${l.disabled ? `barred ${l.disabled === 2 ? 'greyed' : ''}` : ''} ${l.blink ? 'blinks' : ''}`} title={l.tip || undefined} inert={running && (!!l.disabled || l.visible === false)} style={{ left: r.x, top: r.y, width: r.w, height: r.h, ...(n.props.tone ? { '--tone': n.props.tone } : {}) } as React.CSSProperties} onPointerDown={(e) => drag(e, 'move')} onDoubleClick={toBlock}
      onContextMenu={(e) => { if (playing) return e.preventDefault(); if (!get().selected.has(n.id)) set({ selected: new Set([n.id]) }); openMenu(e, [...turnMenu(n), ...settings(n), null, ...(n.kind === 'decor' ? [] : [{ text: 'Find on the Block Diagram', do: () => findOther(n.id) }, ...localMenu(n)]), { text: 'Duplicate', do: copySelected, off: running }, { text: 'Delete', do: deleteSelected, off: running }]) }}>
      {n.kind !== 'decor' && <label>{n.label}</label>}
      <div className="face" onPointerDown={(e) => { if (spec(n.kind).panel === 'control' && !(e.target as Element).closest('.page-body')) { e.stopPropagation(); if (!running && !playing) set({ selected: new Set([n.id]) }) } }}>{n.kind === 'decor' ? <Decoration n={n} open={typing} setOpen={setTyping} /> : <Face n={n} />}</div>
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
const putOnPanel = (e: Entry, p: { x: number; y: number }) => edit((d) => { const [next, n] = addOnPanel(d, e.kind, e.props, p.x, p.y); set({ selected: new Set([n.id]) }); return next })

export function PanelView() {
  const placing = use((s) => s.placing && !s.running)
  const nodes = use((s) => s.doc.nodes)
  const name = use((s) => s.doc.name)
  const found = useFound(), lit = nodes.find((n) => n.id === found.id && n.panel)?.panel
  useEffect(() => { if (found.id) document.querySelector(`[data-widget="${CSS.escape(found.id)}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }) }, [found])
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
  useEffect(() => listen(box.current!, get), [])
  // Decorations lie behind what is used, and a Tab Control behind all that lives on it.
  const depth = (n: Node) => (isTab(n) ? 0 : n.kind === 'decor' ? 1 : 2)
  const shown = nodes.filter((n) => n.panel).sort((a, b) => depth(a) - depth(b)), grid = use((s) => s.grid)
  return (
    <div ref={box} className={`panel ${grid && !playing ? 'grid' : ''}`} onPointerDown={(e) => { if (e.button === 0) { (document.activeElement as HTMLElement | null)?.blur(); set({ selected: new Set() }) } }}
      onContextMenu={(e) => {
        if (get().running || playing) return e.preventDefault()
        const box = e.currentTarget, r = box.getBoundingClientRect(), x = e.clientX - r.left + box.scrollLeft, y = e.clientY - r.top + box.scrollTop
        const [px, py] = get().grid ? [x + toGrid(x, 0), y + toGrid(y, 0)] : [x, y].map(Math.round)
        if (inApp && !e.shiftKey) { e.preventDefault(); return void toolsWindow('summon') }
        openMenu(e, [...palette(true, (q) => edit((d) => { const [next, n] = addOnPanel(d, q.kind, q.props, px, py); set({ selected: new Set([n.id]) }); return next })), null, looksMenu(), { text: 'Snap to grid', ticked: grid, do: toggleGrid }])
      }}>
      {shown.map((n) => <Widget key={`${name}/${n.id}`} n={n} />)}
      {lit && <Beacon key={found.turn} {...lit} />}
      {placing && <Placing box={box} />}
      {!shown.length && !playing && <p className="hint">Right-click to put a control or an indicator here.</p>}
    </div>
  )
}

/** Light on round things, for the 3D look. */
export const Shades = () => <svg className="shades" aria-hidden="true"><radialGradient id="sheen" cx=".34" cy=".26" r=".85"><stop offset="0" stopColor="#fff" stopOpacity=".95" /><stop offset=".4" stopColor="#fff" stopOpacity=".15" /><stop offset=".7" stopColor="#000" stopOpacity=".08" /><stop offset="1" stopColor="#000" stopOpacity=".42" /></radialGradient></svg>
