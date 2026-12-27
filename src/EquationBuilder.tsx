// The equation builder: the formula of a block, drawn as one writes it by
// hand, with buttons for its parts and its curve beside it.
import { useEffect, useRef, useState } from 'react'
import { call } from './api'
import * as E from './edit'
import { asCode, drawn, insert, known, placeOf } from './equation'
import { edit, get, set, use } from './store'
import { ticks } from './ticks'

const parts: [string, [face: string, piece: string, tip: string][]][] = [
  ['Signs', [['+', ' + ', 'Plus'], ['−', ' - ', 'Minus'], ['×', '*', 'Times'], ['a⁄b', '($)/(#)', 'Fraction'], ['x²', '($)^2', 'Square'], ['xⁿ', '($)^(#)', 'Power'], ['( )', '($)', 'Brackets'], ['√', 'sqrt($)', 'Square root'], ['∛', 'cbrt($)', 'Cube root'], ['|x|', 'abs($)', 'Size, without its sign'], ['π', 'pi', '3.14159…'], ['×10ⁿ', '*10^(#)', 'Times a power of ten']]],
  ['Functions', [['sin', 'sin($)', 'Sine, in radians'], ['cos', 'cos($)', 'Cosine, in radians'], ['tan', 'tan($)', 'Tangent, in radians'], ['asin', 'asin($)', 'Angle of a sine'], ['acos', 'acos($)', 'Angle of a cosine'], ['atan', 'atan($)', 'Angle of a tangent'], ['eˣ', 'exp($)', 'Exponential'], ['ln', 'ln($)', 'Natural logarithm'], ['log₁₀', 'log($)', 'Logarithm to base 10'], ['sinh', 'sinh($)', 'Hyperbolic sine'], ['cosh', 'cosh($)', 'Hyperbolic cosine'], ['tanh', 'tanh($)', 'Hyperbolic tangent']]],
  ['More', [['min', 'min($, #)', 'The smaller of two'], ['max', 'max($, #)', 'The larger of two'], ['mod', 'mod($, #)', 'What is left after dividing'], ['⌊x⌋', 'floor($)', 'Rounded down'], ['⌈x⌉', 'ceil($)', 'Rounded up'], ['sign', 'sign($)', '−1, 0 or 1'], ['erf', 'erf($)', 'Error function'], ['Γ', 'gamma($)', 'Gamma function'], ['step', 'step($)', '0 below zero, 1 from zero on'], ['if', 'if($ > 0, #, 0)', 'One thing or the other'], ['<', ' < ', 'Less than'], ['and', ' && ', 'Both']]],
]

const nice = (v: number) => (v === 0 ? '0' : Math.abs(v) >= 1e5 || Math.abs(v) < 1e-3 ? v.toExponential(1) : String(+v.toPrecision(4)))
function Curve({ x, y, name }: { x: [number, number]; y: (number | null)[]; name: string }) {
  const W = 400, H = 185, L = 52, B = 26, T = 10, R = 10
  const good = y.filter((v): v is number => v !== null).sort((a, b) => a - b)
  if (!good.length) return <svg viewBox={`0 0 ${W} ${H}`} className="curve"><text x={W / 2} y={H / 2} textAnchor="middle">No values in this range</text></svg>
  // A pole should not flatten all the rest.
  let lo = good[0], hi = good[good.length - 1]
  const a = good[Math.floor(good.length * 0.03)], b = good[Math.ceil(good.length * 0.97) - 1]
  if (hi - lo > 20 * (b - a) && b > a) { lo = Math.max(lo, a - (b - a)); hi = Math.min(hi, b + (b - a)) }
  if (!(hi - lo > Math.abs(hi) * 1e-12)) { const d = Math.abs(hi) || 1; lo -= d / 2; hi += d / 2 }
  const pad = (hi - lo) * 0.05; lo -= pad; hi += pad
  const px = (v: number) => L + ((v - x[0]) / (x[1] - x[0])) * (W - L - R), py = (v: number) => H - B - ((v - lo) / (hi - lo)) * (H - B - T)
  let path = '', pen = false
  y.forEach((v, k) => { if (v === null) { pen = false; return } path += `${pen ? 'L' : 'M'}${px(x[0] + ((x[1] - x[0]) * k) / (y.length - 1)).toFixed(1)} ${Math.max(-H, Math.min(2 * H, py(v))).toFixed(1)}`; pen = true })
  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="curve" role="img" aria-label="The curve of the formula">
      <clipPath id="within"><rect x={L} y={T} width={W - L - R} height={H - B - T} /></clipPath>
      {ticks(lo, hi).map((v) => <g key={`y${v}`}><path d={`M${L} ${py(v)}H${W - R}`} className={Math.abs(v) < 1e-12 ? 'zero' : ''} /><text x={L - 6} y={py(v) + 4} textAnchor="end">{nice(v)}</text></g>)}
      {ticks(...x).map((v) => <g key={`x${v}`}><path d={`M${px(v)} ${T}V${H - B}`} className={Math.abs(v) < 1e-12 ? 'zero' : ''} /><text x={px(v)} y={H - 9} textAnchor="middle">{nice(v)}</text></g>)}
      <path d={path} className="line" clipPath="url(#within)" /><text x={W - R} y={H - B - 6} textAnchor="end" className="name">{name}</text>
    </svg>
  )
}

export function EquationBuilder() {
  const id = use((s) => s.equation)
  return id ? <Builder key={id} id={id} /> : null
}
function Builder({ id }: { id: string }) {
  const [place] = useState(() => placeOf(get().doc, id)), [n] = useState(() => get().doc.nodes.find((q) => q.id === id)!)
  const [text, setText] = useState(place?.text ?? ''), [tab, setTab] = useState(0), box = useRef<HTMLInputElement>(null), cursor = useRef<[number, number] | null>(null)
  const names = place?.names ?? [], [first = 'x', ...rest] = names, node = n.kind === 'formula_node'
  const wired = new Set(get().doc.wires.filter((w) => w.to.node === id).map((w) => w.to.port)), own = n.kind === 'formula'
  const [values, setValues] = useState<Record<string, number>>(() => Object.fromEntries(names.map((v, k) => [v, own && k ? Number(n.inputs[v] ?? (v === 'a' ? 1 : 0)) : 1])))
  const set_ = n.kind === 'sig_formula' ? [0, Number(n.inputs.samples ?? 1000) / Number(n.inputs['rate Hz'] ?? 1000)] : [Number(n.inputs.from ?? n.inputs.start ?? -10), Number(n.inputs.to ?? n.inputs.end ?? 10)]
  const [range, setRange] = useState<[number, number]>(set_[0] < set_[1] ? [set_[0], set_[1]] : [-10, 10])
  const [out, setOut] = useState<string>(n.props.outs?.[0] ?? 'y'), [y, setY] = useState<(number | null)[]>([]), [wrong, setWrong] = useState('')
  const math = drawn(text, node ? out : ''), close = () => set({ equation: null })
  useEffect(() => {
    let old = false
    const t = setTimeout(() => {
      if (!text.trim()) { setWrong('Write a formula, or choose one.'); return }
      if (!names.length) { setWrong(''); return }
      call<{ y: (number | null)[] }>('curve', { formula: text, names, values: names.map((v) => values[v] ?? 1), from: range[0], to: range[1] })
        .then((r) => { if (!old) { setY(r.y); setWrong('') } }, (e) => { if (!old) setWrong(e instanceof Error ? e.message : String(e)) })
    }, 60)
    return () => { old = true; clearTimeout(t) }
  }, [text, values, range])
  useEffect(() => { if (cursor.current && box.current) { box.current.focus(); box.current.setSelectionRange(...cursor.current); cursor.current = null } }, [text])
  const put = (piece: string) => { const q = box.current!, [s, a, b] = insert(text, q.selectionStart ?? text.length, q.selectionEnd ?? text.length, piece); cursor.current = [a, b]; setText(s) }
  const done = () => {
    edit((d) => {
      d = place!.put(d, node ? asCode(out, text) : text)
      // The block's own a, b and c are what was set here.
      return own ? E.change(d, id, (q) => ({ inputs: { ...q.inputs, ...Object.fromEntries(rest.filter((v) => !wired.has(v)).map((v) => [v, values[v]])) } })) : d
    })
    close()
  }
  const usable = known.filter(([, f]) => ['a', 'b', 'c'].every((v) => names.includes(v) || !new RegExp(`\\b${v}\\b`).test(f)))
  const used = rest.filter((v) => new RegExp(`(?<![\\p{L}\\d_])${v}(?![\\p{L}\\d_])`, 'u').test(text))
  const number = (v: string) => Number(v.replace(',', '.'))
  return (
    <div className="veil" onPointerDown={(e) => e.stopPropagation()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') close() }}>
      <section className="ask equation" role="dialog" aria-modal="true" aria-label="Equation builder">
        <h4>Equation builder</h4>
        {!place ? <p>The formula of this block comes through a wire, from something that works it out. Remove that wire to write it here.</p> : <>
          <div className="shown" aria-live="polite">{math ? <div dangerouslySetInnerHTML={{ __html: math }} /> : <span>…</span>}</div>
          <div className="write">{node && <><select aria-label="Output" value={out} onChange={(e) => setOut(e.target.value)}>{(n.props.outs as string[]).map((o) => <option key={o}>{o}</option>)}</select>=</>}
            <input ref={box} autoFocus aria-label="Formula" value={text} spellCheck={false} autoCapitalize="off" autoCorrect="off" onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && !wrong) done() }} />
            <select aria-label="Well-known equations" value="" onChange={(e) => { const k = usable[+e.target.value]; if (!k) return; setText(k[1].replace(/\bx\b/g, first)); setValues((v) => ({ ...v, ...Object.fromEntries(['a', 'b', 'c'].filter((q) => names.includes(q) && !(own && wired.has(q))).map((q) => [q, k[2]['abc'.indexOf(q)]])) })); setRange(k[3]) }}>
              <option value="">Well-known…</option>{usable.map(([t], k) => <option key={t} value={k}>{t}</option>)}</select></div>
          <p className={wrong ? 'bad' : 'fine'} role={wrong ? 'alert' : undefined}>{wrong || `It may use ${names.join(', ')} and pi.`}</p>
          <div className="sides">
            <div className="keys"><div className="tabs" role="tablist">{parts.map(([t], k) => <button key={t} role="tab" aria-selected={k === tab} onClick={() => setTab(k)}>{t}</button>)}</div>
              <div className="pad">{parts[tab][1].filter(([f]) => !node || f !== 'if').map(([face, piece, tip]) => <button key={face} data-tip={tip} aria-label={tip} onPointerDown={(e) => e.preventDefault()} onClick={() => put(piece)}>{face}</button>)}</div>
              <div className="pad own">{names.map((v) => <button key={v} onPointerDown={(e) => e.preventDefault()} onClick={() => put(v)}><i>{v}</i></button>)}</div></div>
            <div className="see"><Curve x={range} y={y} name={first} />
              <div className="range">{first} from <input type="number" aria-label="From" value={range[0]} onChange={(e) => { const v = number(e.target.value); if (v < range[1]) setRange([v, range[1]]) }} /> to <input type="number" aria-label="To" value={range[1]} onChange={(e) => { const v = number(e.target.value); if (v > range[0]) setRange([range[0], v]) }} /></div>
              {used.map((v) => <label key={v} className="slide"><i>{v}</i><input type="range" min={-10} max={10} step={0.1} value={values[v]} onChange={(e) => setValues({ ...values, [v]: +e.target.value })} /><input type="number" step="any" aria-label={v} value={values[v]} onChange={(e) => setValues({ ...values, [v]: number(e.target.value) || 0 })} /></label>)}
              {used.length > 0 && <small>{own ? (used.some((v) => wired.has(v)) ? 'What is wired keeps its wire; the others are kept with the block.' : 'These values are kept with the block.') : 'Only to look at the curve.'}</small>}
            </div>
          </div></>}
        <footer><button onClick={close}>Cancel</button>{place && <button className="main" disabled={!!wrong} onClick={done}>{node ? 'Add to the text' : 'OK'}</button>}</footer>
      </section>
    </div>
  )
}
