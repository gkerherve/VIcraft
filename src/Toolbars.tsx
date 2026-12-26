import { type PointerEvent as RPointer, useEffect, useRef, useState } from 'react'
import { add } from './edit'
import { Inspector } from './Inspector'
import { type Props, type Spec, catalogue, colours, isStructure } from './model'
import { edit, get, set, use } from './store'

/** Things to put on the diagram. A numeric control has many faces. */
export interface Entry { kind: string; title: string; group: string; symbol: string; props?: Props; panel: boolean; colour?: string }

const faces: Record<string, [string, Props, string][]> = {
  num_control: [['Numeric Control', { style: 'numeric' }, '1.2↕'], ['Integer Control', { style: 'numeric', rep: 'i32' }, '12↕'], ['Knob', { style: 'knob' }, '◴'], ['Horizontal Slider', { style: 'slider' }, '─●─'], ['Vertical Slider', { style: 'vslider' }, '⌽']],
  num_indicator: [['Numeric Indicator', { style: 'numeric' }, '1.23'], ['Gauge', { style: 'gauge' }, '◔'], ['Tank', { style: 'tank' }, '▥'], ['Thermometer', { style: 'thermometer' }, '🌡']],
  str_control: [['String Control', { style: 'text' }, 'abc'], ['File Path Control', { style: 'path' }, '…/']],
  bool_control: [['Switch', { style: 'switch' }, '◐—'], ['Push Button', { style: 'button', action: 'latch' }, '▣'], ['Stop Button', { style: 'stop', action: 'latch' }, 'STOP']],
  bool_indicator: [['Round LED', { style: 'led' }, '●']],
}
const symbols: Record<string, string> = { str_control: 'abc', str_indicator: 'abc', array_indicator: '[ ]', chart: '∿→', graph: '∿', xy_graph: 'xy', while: '↻', for: 'N', case: '?', sequence: '▭▭', num_const: '1.2', bool_const: 'T', str_const: '"a"' }

const entry = (s: Spec): Entry => ({ kind: s.kind, title: s.title, group: s.group, symbol: s.symbol ?? symbols[s.kind] ?? '', panel: !!s.panel, colour: tint(s) })
function tint(s: Spec) {
  const t = (s.out[0]?.type ?? s.in[0]?.type ?? '').replace(/[[\]]/g, '')
  return colours[t === 'rep' || t === 'N' || t === 'D' || t === 'plot' || t === 'curve' || t === 'xy' ? 'dbl' : t === 'L' || t === 'B' ? 'bool' : t] ?? '#4a5160'
}
export const entries: Entry[] = catalogue.flatMap((s) => (faces[s.kind] ? faces[s.kind].map(([title, props, symbol]) => ({ ...entry(s), title, props, symbol })) : [entry(s)]))
  .concat([{ kind: 'num_const', title: 'Integer constant', group: 'Numeric', symbol: '12', props: { rep: 'i32' }, panel: false, colour: colours.i32 }])


/** Puts what was picked on the diagram, its middle at the point. */
export function put(e: Entry, at: { x: number; y: number }) {
  edit((d) => {
    const [next, n] = add(d, e.kind, at.x - 18, at.y - 14, { props: e.props })
    set({ selected: new Set([n.id]), placing: null })
    return next
  })
}

/** From a toolbar: click, then click on the diagram; or drag it there. */
function pick(e: Entry) {
  const again = get().placing === e || get().drawing === e.kind
  set({ wiring: null, placing: again || isStructure(e) ? null : e, drawing: !again && isStructure(e) ? e.kind : null })
}

function Item({ e }: { e: Entry }) {
  const held = use((s) => s.placing === e || s.drawing === e.kind)
  const down = (p: RPointer) => {
    if (p.button !== 0) return
    ;(p.target as Element).releasePointerCapture?.(p.pointerId)
    pick(e)
  }
  return (
    <button className={`item ${held ? 'on' : ''}`} title={e.title} aria-pressed={held} onPointerDown={down} onClick={(c) => { if (c.detail === 0) pick(e) }}>
      <i style={{ color: e.colour, borderColor: e.colour }}>{e.symbol}</i>
      <span>{e.title}</span>
    </button>
  )
}

const matches = (q: string) => {
  const text = q.toLowerCase().trim(), w = text.split(/\s+/)
  // What starts with the words comes first, then what has them in its name.
  const rank = (e: Entry) => { const t = e.title.toLowerCase(); return t.startsWith(text) ? 0 : w.every((s) => t.includes(s)) ? 1 : 2 }
  return entries.filter((e) => w.every((s) => `${e.title} ${e.group} ${e.symbol}`.toLowerCase().includes(s))).sort((a, b) => rank(a) - rank(b))
}


type Group = [name: string, short: string, sign: string, colour?: string]
const left: Group[] = [
  ['Structures', 'Struct', '↻'], ['Numeric', 'Numeric', '1+2', colours.dbl], ['Mathematics', 'Maths', 'ƒ(x)', colours.dbl], ['Boolean', 'Boolean', '∧∨', colours.bool],
  ['Comparison', 'Compare', '≥', colours.bool], ['Array', 'Array', '[ ]', colours.dbl], ['Cluster', 'Cluster', '⊞', '#8a5a2b'], ['String', 'String', 'abc', colours.str],
  ['Timing', 'Timing', '⏱', colours.i32], ['Signal Processing', 'Signal', '∿', colours.dbl],
]
const right: Group[] = [
  ['Numeric controls', 'Numeric', '◴', colours.dbl], ['Boolean controls', 'Boolean', '◉', colours.bool], ['String controls', 'String', 'abc', colours.str], ['Array controls', 'Array', '[ ]', colours.dbl], ['Graph controls', 'Graph', '∿', colours.dbl],
  ['Arduino', 'Arduino', '∞', colours.board], ['Serial', 'Serial', '⇄', colours.serial], ['File I/O', 'File', '🗎', '#5a6472'], ['Dialog & Error', 'Error', '!', colours.err],
]

function Strip({ groups, open, choose, side }: { groups: Group[]; open: string | null; choose: (g: string | null) => void; side: string }) {
  return (
    <nav className={`strip ${side}`} aria-label={side === 'left' ? 'Functions' : 'Controls and devices'}>
      {groups.map(([name, short, sign, colour]) => (
        <button key={name} title={name} aria-expanded={open === name} className={open === name ? 'on' : ''} onClick={() => choose(open === name ? null : name)}>
          <b style={{ color: colour }}>{sign}</b><small>{short}</small>
        </button>
      ))}
    </nav>
  )
}
const of = (group: string) => entries.filter((e) => e.group === group)

export function LeftBar() {
  const [open, setOpen] = useState<string | null>('Structures')
  const [q, setQ] = useState('')
  const box = useRef<HTMLInputElement>(null)
  useEffect(() => {
    const find = () => { setOpen((o) => o ?? 'Structures'); requestAnimationFrame(() => { box.current?.focus(); box.current?.select() }) }
    addEventListener('klab-find', find)
    return () => removeEventListener('klab-find', find)
  }, [])
  const shown = q ? matches(q) : open ? of(open) : []
  return (
    <>
      <Strip groups={left} open={open} choose={(g) => { setQ(''); setOpen(g) }} side="left" />
      {open && (
        <aside className="drawer left">
          <input ref={box} placeholder="Find (Ctrl+Space)" value={q} onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') { setQ(''); box.current?.blur() } if (e.key === 'Enter' && shown[0]) { pick(shown[0]); setQ(''); box.current?.blur() } }} />
          <h3>{q ? 'Found' : open}</h3>
          <div className="items">{shown.map((e) => <Item key={e.title} e={e} />)}</div>
        </aside>
      )}
    </>
  )
}

export function RightBar() {
  const [open, setOpen] = useState<string | null>('Numeric controls')
  const chosen = use((s) => s.selected.size === 1 && s.doc.nodes.some((n) => s.selected.has(n.id)))
  return (
    <>
      {(open || chosen) && (
        <aside className="drawer right">
          {open && <><h3>{open}</h3><div className="items">{of(open).map((e) => <Item key={e.title} e={e} />)}</div></>}
          <Inspector />
        </aside>
      )}
      <Strip groups={right} open={open} choose={setOpen} side="right" />
    </>
  )
}
