// What the probes show: a number with its course, a list as a curve and a table,
// a cluster part by part, a text as it is.
import { useRef } from 'react'
import { look, typeName } from './model'
import type { ProbeRow } from './probeLink'

const KEPT = 400, ROWS = 500
const text = (v: any): string => (v === null || v === undefined ? 'NaN' : typeof v === 'number' ? (Number.isInteger(v) ? String(v) : String(+v.toPrecision(8))) : typeof v === 'boolean' ? (v ? 'TRUE' : 'FALSE') : typeof v === 'string' ? v : Array.isArray(v) ? `[${v.slice(0, 6).map(text).join(', ')}${v.length > 6 ? ', …' : ''}]` : JSON.stringify(v))

function Curve({ v, colour }: { v: (number | null)[]; colour: string }) {
  const n = Math.min(300, v.length), step = v.length / n
  // The lowest and highest of each stretch, so that no peak is lost.
  const cols = Array.from({ length: n }, (_, k) => v.slice(Math.floor(k * step), Math.max(Math.floor(k * step) + 1, Math.floor((k + 1) * step))).filter((q): q is number => typeof q === 'number' && Number.isFinite(q)))
  const all = cols.flat()
  if (all.length < 2) return null
  let lo = Infinity, hi = -Infinity
  for (const q of all) { if (q < lo) lo = q; if (q > hi) hi = q }
  const y = (q: number) => 44 - ((q - lo) / (hi - lo || 1)) * 40, x = (k: number) => (k * 300) / Math.max(1, n - 1)
  const d = cols.flatMap((c, k) => { if (!c.length) return []; let a = c[0], b = c[0]; for (const q of c) { if (q < a) a = q; if (q > b) b = q } return a === b ? [`${x(k)} ${y(a)}`] : [`${x(k)} ${y(a)}`, `${x(k)} ${y(b)}`] })
  return <div className="course"><svg viewBox="0 0 300 48" preserveAspectRatio="none" aria-hidden="true"><path d={`M${d.join('L')}`} stroke={colour} /></svg><small><span>{text(hi)}</span><span>{text(lo)}</span></small></div>
}
function Value({ v, type, colour }: { v: any; type: string; colour: string }) {
  if (Array.isArray(v) && type.startsWith('{')) return <table><tbody>{v.map((q, k) => <tr key={k}><th>{k}</th><td>{text(q)}</td></tr>)}</tbody></table>
  if (Array.isArray(v)) {
    const wide = v.some(Array.isArray)
    return <>
      {!wide && v.length > 1 && typeof v[0] === 'number' && <Curve v={v} colour={colour} />}
      <p>{v.length} {v.length === 1 ? 'element' : 'elements'}{wide ? ` × ${Math.max(...v.map((r) => (Array.isArray(r) ? r.length : 1)))}` : ''}</p>
      <div className="cells"><table><tbody>{v.slice(0, ROWS).map((q, k) => <tr key={k}><th>{k}</th>{wide && Array.isArray(q) ? q.slice(0, 30).map((c: any, m: number) => <td key={m}>{text(c)}</td>) : <td>{text(q)}</td>}</tr>)}</tbody></table>{v.length > ROWS && <p>… {v.length - ROWS} more</p>}</div>
    </>
  }
  if (v && typeof v === 'object') return <table><tbody>{Object.entries(v).map(([k, q]) => <tr key={k}><th>{k}</th><td>{text(q)}</td></tr>)}</tbody></table>
  if (typeof v === 'boolean') return <output className="big"><i className={v ? 'lamp on' : 'lamp'} />{text(v)}</output>
  if (typeof v === 'string') return <pre>{v || ' '}</pre>
  return <output className="big">{text(v)}</output>
}

export function ProbeList({ rows, run, remove }: { rows: ProbeRow[]; run: number; remove: (key: string) => void }) {
  const course = useRef({ run, of: new Map<string, { last: any; v: number[] }>() })
  if (course.current.run !== run) course.current = { run, of: new Map() }
  for (const r of rows) if (typeof r.value === 'number') {
    const c = course.current.of.get(r.key) ?? { last: undefined, v: [] }
    if (c.last !== r.value) { c.last = r.value; c.v.push(r.value); if (c.v.length > KEPT) c.v.shift() }
    course.current.of.set(r.key, c)
  }
  return <div className="list">{rows.map((r) => {
    const { colour } = look(r.type), c = course.current.of.get(r.key)
    return <section key={r.key} style={{ borderLeftColor: colour }}>
      <header><i>{r.n}</i><b>{r.name}</b>{r.port && r.port !== r.name && <span>{r.port}</span>}<small>{r.type ? typeName(r.type) : ''}</small><button aria-label={`Remove probe ${r.n}`} onClick={() => remove(r.key)}>✕</button></header>
      {r.value === undefined ? <p>No value yet: run the program.</p> : <Value v={r.value} type={r.type} colour={colour} />}
      {typeof r.value === 'number' && c && c.v.length > 1 && <Curve v={c.v} colour={colour} />}
    </section>
  })}</div>
}
