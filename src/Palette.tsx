import { useEffect, useMemo, useRef, useState } from 'react'
import { add } from './edit'
import { type Props, type Spec, catalogue, colours, isStructure } from './model'
import { edit, get, set, use } from './store'

/** Things to put on the panel or diagram. A numeric control has many faces. */
interface Entry { kind: string; title: string; group: string; symbol: string; props?: Props; panel: boolean; colour?: string }

const faces: Record<string, [string, Props, string][]> = {
  num_control: [['Numeric Control', { style: 'numeric' }, '1.2↕'], ['Integer Control', { style: 'numeric', rep: 'i32' }, '12↕'], ['Knob', { style: 'knob' }, '◴'], ['Horizontal Slider', { style: 'slider' }, '─●─'], ['Vertical Slider', { style: 'vslider' }, '⌽']],
  num_indicator: [['Numeric Indicator', { style: 'numeric' }, '1.23'], ['Gauge', { style: 'gauge' }, '◔'], ['Tank', { style: 'tank' }, '▥'], ['Thermometer', { style: 'thermometer' }, '🌡']],
  bool_control: [['Switch', { style: 'switch' }, '◐—'], ['Push Button', { style: 'button', action: 'latch' }, '▣'], ['Stop Button', { style: 'stop', action: 'latch' }, 'STOP']],
  bool_indicator: [['Round LED', { style: 'led' }, '●']],
}
const symbols: Record<string, string> = { str_control: 'abc', str_indicator: 'abc', array_indicator: '[ ]', chart: '∿→', graph: '∿', xy_graph: 'xy', while: '↻', for: 'N', case: '?', num_const: '1.2', bool_const: 'T', str_const: '"a"' }

const entry = (s: Spec): Entry => ({ kind: s.kind, title: s.title, group: s.group, symbol: s.symbol ?? symbols[s.kind] ?? '', panel: !!s.panel, colour: tint(s) })
function tint(s: Spec) {
  const t = (s.out[0]?.type ?? s.in[0]?.type ?? '').replace(/[[\]]/g, '')
  return colours[t === 'rep' || t === 'N' || t === 'D' || t === 'plot' || t === 'curve' || t === 'xy' ? 'dbl' : t === 'L' || t === 'B' ? 'bool' : t] ?? '#4a5160'
}
export const entries: Entry[] = catalogue.flatMap((s) => (faces[s.kind] ? faces[s.kind].map(([title, props, symbol]) => ({ ...entry(s), title, props, symbol })) : [entry(s)]))
  .concat([{ kind: 'num_const', title: 'Integer constant', group: 'Numeric', symbol: '12', props: { rep: 'i32' }, panel: false, colour: colours.i32 }])

export function put(e: Entry, at: { x: number; y: number }, on: 'panel' | 'diagram') {
  if (isStructure(e)) return set({ drawing: e.kind, picker: null, wiring: null })
  edit((d) => {
    let spot = at
    if (on === 'panel') {
      // Its terminal goes below what is on the diagram.
      const y = Math.max(20, ...d.nodes.filter((n) => !n.parent).map((n) => n.y + (n.h ?? 40) + 20))
      spot = { x: 40, y }
    }
    const [next, n] = add(d, e.kind, spot.x, spot.y, { props: e.props })
    if (on === 'panel' && n.panel) n.panel = { ...n.panel, x: Math.max(0, Math.round(at.x)), y: Math.max(0, Math.round(at.y)) }
    set({ selected: new Set([n.id]) })
    return next
  })
}

/** Where the last click on the diagram was: the next node from the side
 *  palette goes there. */
export const spot = { x: 80, y: 80 }

function Item({ e, pick }: { e: Entry; pick: (e: Entry) => void }) {
  return (
    <button className="item" title={e.title} onClick={() => pick(e)}>
      <i style={{ color: e.colour, borderColor: e.colour }}>{e.symbol}</i>
      <span>{e.title}</span>
    </button>
  )
}

function List({ shown, pick, open }: { shown: Entry[]; pick: (e: Entry) => void; open: boolean }) {
  if (open) return <div className="items">{shown.map((e) => <Item key={e.title} e={e} pick={pick} />)}</div>
  return <Groups shown={shown} pick={pick} />
}
function Groups({ shown, pick }: { shown: Entry[]; pick: (e: Entry) => void }) {
  const groups = useMemo(() => [...new Set(shown.map((e) => e.group))].map((g) => [g, shown.filter((e) => e.group === g)] as const), [shown])
  return groups.map(([g, list]) => (
    <details key={g}>
      <summary>{g}</summary>
      <div className="items">{list.map((e) => <Item key={e.title} e={e} pick={pick} />)}</div>
    </details>
  ))
}

const matches = (q: string) => {
  const text = q.toLowerCase().trim(), w = text.split(/\s+/)
  // What starts with the words comes first, then what has them in its name.
  const rank = (e: Entry) => { const t = e.title.toLowerCase(); return t.startsWith(text) ? 0 : w.every((s) => t.includes(s)) ? 1 : 2 }
  return entries.filter((e) => w.every((s) => `${e.title} ${e.group} ${e.symbol}`.toLowerCase().includes(s))).sort((a, b) => rank(a) - rank(b))
}

export function Palette() {
  const [q, setQ] = useState('')
  const pick = (e: Entry) => {
    put(e, e.panel ? { x: spot.x, y: spot.y } : { ...spot }, 'diagram')
    spot.y += 50
  }
  return (
    <aside className="palette">
      <input placeholder="Search the palettes" value={q} onChange={(e) => setQ(e.target.value)} />
      <div className="scroll">
        {q ? <List shown={matches(q)} pick={pick} open /> : <>
          <h3>Controls</h3>
          <List shown={entries.filter((e) => e.panel)} pick={pick} open={false} />
          <h3>Functions</h3>
          <List shown={entries.filter((e) => !e.panel)} pick={pick} open={false} />
        </>}
      </div>
    </aside>
  )
}

/** The palette at the mouse: right-click, or Ctrl+Space to type a name. */
export function Picker() {
  const p = use((s) => s.picker)
  const [q, setQ] = useState('')
  const box = useRef<HTMLInputElement>(null)
  useEffect(() => {
    setQ('')
    box.current?.focus()
  }, [p])
  if (!p) return null
  const close = () => set({ picker: null })
  const pick = (e: Entry) => {
    put(e, { x: p.wx, y: p.wy }, p.on)
    if (get().picker) close()
  }
  const shown = (q ? matches(q) : entries).filter((e) => p.on === 'diagram' || e.panel)
  return (
    <div className="shade" onPointerDown={close} onContextMenu={(e) => (e.preventDefault(), close())}>
      <div className="picker" style={{ left: Math.min(p.x, innerWidth - 290), top: Math.min(p.y, innerHeight - 430) }} onPointerDown={(e) => e.stopPropagation()}>
        <input ref={box} placeholder={p.on === 'panel' ? 'Controls' : 'Functions'} value={q} onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Escape') close(); if (e.key === 'Enter' && shown[0]) pick(shown[0]); e.stopPropagation() }} />
        <div className="scroll"><List shown={shown} pick={pick} open={!!q} /></div>
      </div>
    </div>
  )
}
