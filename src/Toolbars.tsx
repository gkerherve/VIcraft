import { type PointerEvent as RPointer, useEffect, useMemo, useRef, useState } from 'react'
import { role } from './link'
import { add, addOnPanel, toGrid } from './edit'
import { Icon } from './icons'
import { type Doc, type Props, type Spec, catalogue, colours, isStructure, spec } from './model'
import { type MenuItem, createSub, edit, get, insertSub, set, togglePalette, use } from './store'
import { used } from './subvi'

/** Things to put on the diagram. A numeric control has many faces. */
export interface Entry { kind: string; title: string; group: string; symbol: string; props?: Props; panel: boolean; colour?: string }

const faces: Record<string, [string, Props, string][]> = {
  num_control: [['Numeric Control', { style: 'numeric' }, '1.2↕'], ['Integer Control', { style: 'numeric', rep: 'i32' }, '12↕'], ['Knob', { style: 'knob' }, '◴'], ['Horizontal Slider', { style: 'slider' }, '─●─'], ['Vertical Slider', { style: 'vslider' }, '⌽']],
  num_indicator: [['Numeric Indicator', { style: 'numeric' }, '1.23'], ['Gauge', { style: 'gauge' }, '◔'], ['Tank', { style: 'tank' }, '▥'], ['Thermometer', { style: 'thermometer' }, '🌡']],
  str_control: [['String Control', { style: 'text' }, 'abc'], ['File Path Control', { style: 'path' }, '…/']],
  bool_control: [['Switch', { style: 'switch' }, '◐—'], ['Push Button', { style: 'button', action: 'latch' }, '▣'], ['Stop Button', { style: 'stop', action: 'latch' }, 'STOP']],
  array_control: [['Numeric Array Control', { type: '[dbl]' }, '[1.2]'], ['Integer Array Control', { type: '[i32]' }, '[12]'], ['Boolean Array Control', { type: '[bool]' }, '[TF]'], ['String Array Control', { type: '[str]' }, '[abc]']],
  graph: [['Waveform Graph', {}, '∿'], ['Area Graph', { look: 'area' }, '◢'], ['Stairs Graph', { look: 'stairs' }, '▟'], ['Stem Graph', { look: 'stem' }, '⫯⫯']],
  xy_graph: [['XY Graph', {}, 'xy'], ['Scatter Graph', { look: 'points' }, '∴'], ['Bar Graph', { look: 'bars' }, '▂▅▃'], ['Polar Graph', { view: 'polar' }, '◎']],
  intensity_graph: [['Intensity Graph', { view: 'heat' }, '▦'], ['Contour Graph', { view: 'contour' }, '◍'], ['3D Surface Graph', { view: 'surface' }, '3D'], ['Waterfall Graph', { view: 'waterfall' }, '≋']],
  stat_graph: [['Histogram Graph', { view: 'histogram', normal: true }, '▁▆▂'], ['Box Plot', { view: 'box' }, '⊟'], ['Violin Plot', { view: 'violin' }, '⧫'], ['Column Chart', { view: 'columns' }, '▃▇'], ['Horizontal Bar Chart', { view: 'rows' }, '☰'], ['Radar Chart', { view: 'radar' }, '⬠'], ['Pie Chart', { view: 'pie' }, '◔'], ['Ring Chart', { view: 'donut' }, '◯']],
  bool_indicator: [['Round LED', { style: 'led' }, '●']],
}
const symbols: Record<string, string> = { str_control: 'abc', str_indicator: 'abc', array_indicator: '[ ]', chart: '∿→', graph: '∿', xy_graph: 'xy', while: '↻', for: 'N', case: '?', sequence: '▭▭', event: '⚡', num_const: '1.2', bool_const: 'T', str_const: '"a"', array_const: '[1,2]' }

const entry = (s: Spec): Entry => ({ kind: s.kind, title: s.title, group: s.group, symbol: s.symbol ?? symbols[s.kind] ?? '', panel: !!s.panel, colour: tint(s) })
function tint(s: Spec) {
  const t = (s.out[0]?.type ?? s.in[0]?.type ?? '').replace(/[[\]]/g, '')
  return colours[t === 'rep' || t === 'N' || t === 'D' || t === 'plot' || t === 'curve' || t === 'xy' || t === 'grid' || t === 'groups' ? 'dbl' : t === 'L' || t === 'B' ? 'bool' : t] ?? '#4a5160'
}
export const entries: Entry[] = catalogue.filter((s) => s.group).flatMap((s) => (faces[s.kind] ? faces[s.kind].map(([title, props, symbol]) => ({ ...entry(s), title, props, symbol, ...(props.type ? { colour: colours[props.type.slice(1, -1)] } : {}) })) : [entry(s)]))
  .concat([{ kind: 'num_const', title: 'Integer constant', group: 'Numeric', symbol: '12', props: { rep: 'i32' }, panel: false, colour: colours.i32 }])


/** Puts what was picked on the diagram, its middle at the point. */
export function put(e: Entry, at: { x: number; y: number }) {
  const free = [at.x - 18, at.y - 14], [x, y] = get().grid ? free.map((v) => v + toGrid(v, 0)) : free
  edit((d) => {
    const [next, n] = add(d, e.kind, x, y, { props: e.props })
    set({ selected: new Set([n.id]), placing: null })
    return next
  })
}

/** From a toolbar: click, then click on the diagram; or drag it there. */
function pick(e: Entry) {
  const again = get().placing === e || get().drawing === e.kind
  set({ wiring: null, placing: again || isStructure(e) ? null : e, drawing: !again && isStructure(e) ? e.kind : null })
}

const extra: Record<string, string> = {
  while: 'Repeats what is inside until its stop terminal gets True.', for: 'Repeats what is inside N times.', case: 'Runs one of its frames, chosen by the value at “?”.', sequence: 'Runs its frames one after the other.', event: 'Waits until you change a control, press a button or time runs out, then runs the frame for that. Needs no time while it waits.',
  wire_in: 'In a sub-VI: an input for arrays, connections and errors. Controls are inputs too.', wire_out: 'In a sub-VI: an output of any type. Indicators are outputs too.', subvi: 'A block with a program of its own. Double-click it on the diagram to open it.',
}
/** What a tool is for: its name, then its inputs and outputs. */
function help(e: Entry) {
  const s = spec(e.kind), list = (p: { name: string }[]) => p.map((q) => q.name).join(', ')
  const use = extra[e.kind] ?? (e.panel ? `${s.panel === 'control' ? 'Control' : 'Indicator'} on the Front Panel.` : '')
  return [e.title, use, !e.panel && s.in.length ? `In: ${list(s.in)}` : '', !e.panel && s.out.length ? `Out: ${list(s.out)}` : ''].filter(Boolean).join('|')
}

function Item({ e }: { e: Entry }) {
  const held = use((s) => s.placing === e || s.drawing === e.kind)
  const down = (p: RPointer) => {
    if (p.button !== 0) return
    ;(p.target as Element).releasePointerCapture?.(p.pointerId)
    pick(e)
  }
  return (
    <button className={`item ${held ? 'on' : ''}`} data-tip={help(e)} aria-label={e.title} aria-pressed={held} onPointerDown={down} onClick={(c) => { if (c.detail === 0) pick(e) }}>
      <i style={{ color: e.colour, borderColor: e.colour }}>{e.symbol}</i>
    </button>
  )
}

const matches = (q: string) => {
  const text = q.toLowerCase().trim(), w = text.split(/\s+/)
  // What starts with the words comes first, then what has them in its name.
  const rank = (e: Entry) => { const t = e.title.toLowerCase(); return t.startsWith(text) ? 0 : w.every((s) => t.includes(s)) ? 1 : 2 }
  return entries.filter((e) => w.every((s) => `${e.title} ${e.group} ${e.symbol}`.toLowerCase().includes(s))).sort((a, b) => rank(a) - rank(b))
}


type Group = [name: string, sign: string, colour?: string]
const left: Group[] = [
  ['Structures', '↻'], ['Numeric', '1+2', colours.dbl], ['Mathematics', 'ƒ(x)', colours.dbl], ['Boolean', '&|', colours.bool],
  ['Comparison', '≥', colours.bool], ['Array', '[ ]', colours.dbl], ['Cluster', '⊞', '#8a5a2b'], ['String', 'abc', colours.str],
  ['Timing', '⏱', colours.i32], ['Signal Processing', '∿', colours.dbl], ['Sub-VIs', '▣', '#4a5160'],
]
const right: Group[] = [
  ['Numeric controls', '◴', colours.dbl], ['Boolean controls', '◉', colours.bool], ['String controls', 'abc', colours.str], ['Array controls', '[ ]', colours.dbl], ['Graph controls', '∿', colours.dbl],
  ['Arduino', '∞', colours.board], ['Serial', '⇄', colours.serial], ['File I/O', '🗎', '#5a6472'], ['Dialog & Error', '!', colours.err],
]

function Strip({ groups, open, choose, side, children }: { groups: Group[]; open: string | null; choose: (g: string | null, at?: number) => void; side: string; children?: React.ReactNode }) {
  return (
    <nav className={`strip ${side}`} aria-label={side === 'left' ? 'Functions' : 'Controls and devices'}>
      {groups.map(([name, sign, colour]) => (
        <button key={name} data-tip={name} aria-label={name} aria-expanded={open === name} className={open === name ? 'on' : ''} onClick={(e) => choose(open === name ? null : name, e.currentTarget.offsetTop - e.currentTarget.parentElement!.scrollTop)}>
          <b className={[...sign].length === 1 ? 'big' : ''} style={{ color: colour }}>{sign}</b>
        </button>
      ))}
      {children && <hr />}
      {children}
    </nav>
  )
}
const of = (group: string) => entries.filter((e) => e.group === group)
const busy = () => !!(get().placing || get().drawing)

/** A bar of icons, in a menu. */
export function Icons({ list, pick }: { list: Entry[]; pick: (e: Entry) => void }) {
  return <div className="items">{list.map((e) => <button key={e.title} className="item" data-tip={help(e)} aria-label={e.title} onClick={() => pick(e)}><i style={{ color: e.colour, borderColor: e.colour }}>{e.symbol}</i></button>)}</div>
}
/** Every tool, for a right click on an empty place. */
export function palette(panel: boolean, pick: (e: Entry) => void): MenuItem[] {
  return [...left, ...right].map(([name]) => ({ name, list: of(name).filter((e) => !panel || e.panel) })).filter((g) => g.list.length)
    .map(({ name, list }) => ({ text: name, sub: () => [{ text: name, icons: list, pick }] }))
}

/** Tools lie over the diagram and go away once one is put down. */
function useDrawer() {
  const [open, show] = useState<string | null>(null)
  const [top, setTop] = useState(4)
  const setOpen = (g: string | null, at = top) => { show(g); setTop(at) }
  const held = use((s) => !!(s.placing || s.drawing)), was = useRef(false)
  useEffect(() => {
    if (was.current && !held) setOpen(null)
    was.current = held
  }, [held])
  useEffect(() => {
    const down = (e: PointerEvent) => { if (!busy() && !(e.target as Element).closest('.strip, .drawer')) setOpen(null) }
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') setOpen(null) }
    addEventListener('pointerdown', down, true)
    addEventListener('keydown', key)
    return () => { removeEventListener('pointerdown', down, true); removeEventListener('keydown', key) }
  }, [])
  return [open, setOpen, { top }] as const
}

const subEntry = (key: string, name: string): Entry => ({ kind: 'subvi', title: name, group: 'Sub-VIs', symbol: name.slice(0, 4), props: { sub: key }, panel: false, colour: '#4a5160' })
const ownSubs = (doc: Doc, around: { key: string }[]) => {
  const open = around.map((l) => l.key)
  // Not those that would end up inside themselves.
  return Object.entries(doc.subs ?? {}).filter(([k, p]) => !open.some((o) => o === k || used(doc, p.nodes).has(o))).map(([k, p]) => subEntry(k, p.name))
}
const fromFile = async () => {
  const key = await insertSub()
  if (key) set({ wiring: null, drawing: null, placing: subEntry(key, get().doc.subs![key].name) })
}
/** The program's own blocks, and the ways to make more. */
function SubVIs({ close, at }: { close: () => void; at: { top: number } }) {
  const doc = use((s) => s.doc), around = use((s) => s.around), some = use((s) => s.selected.size > 0)
  const list = useMemo(() => ownSubs(doc, around), [doc.subs, around])
  return (
    <aside className="drawer items" style={at} aria-label="Sub-VIs">
      <button className="item" disabled={!some} onClick={() => { close(); createSub() }} aria-label="Create from the selection" data-tip="Create from the selection|Turns the selected blocks into one block."><i>▣+</i></button>
      <button className="item" onClick={fromFile} aria-label="From a file" data-tip="From a file|Puts a saved program in as a block. It is copied into this program."><i><Icon name="open" /></i></button>
      {of('Sub-VIs').map((e) => <Item key={e.title} e={e} />)}
      {list.map((e) => <Item key={e.props!.sub} e={e} />)}
    </aside>
  )
}

export function LeftBar() {
  const [open, setOpen, at] = useDrawer()
  const [q, setQ] = useState('')
  const box = useRef<HTMLInputElement>(null), finder = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    const find = () => { setQ(''); setOpen('find', finder.current!.offsetTop); requestAnimationFrame(() => box.current?.focus()) }
    addEventListener('klab-find', find)
    return () => removeEventListener('klab-find', find)
  }, [])
  const found = q ? matches(q) : []
  return (
    <div className="side">
      <Strip groups={left} open={open} choose={setOpen} side="left">
        <button data-tip="Find a tool|Ctrl+Space" aria-label="Find a tool" className={open === 'find' ? 'on' : ''} ref={finder} onClick={() => (open === 'find' ? setOpen(null) : dispatchEvent(new Event('klab-find')))}><Icon name="find" /></button>
      </Strip>
      {open === 'find' ? (
        <aside className="drawer find" style={at}>
          <input ref={box} placeholder="Find a tool" value={q} onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') setOpen(null); if (e.key === 'Enter' && found[0]) { pick(found[0]); box.current?.blur() } }} />
          <div className="list">{found.slice(0, 8).map((e) => <Item key={e.title} e={e} />)}</div>
        </aside>
      ) : open === 'Sub-VIs' ? <SubVIs close={() => setOpen(null)} at={at} /> : open && <aside className="drawer items" style={at} aria-label={open}>{of(open).map((e) => <Item key={e.title} e={e} />)}</aside>}
    </div>
  )
}

/** Where the palette was put, in each window. */
const placeKey = `klab-palette-place-${role}`
/** LabVIEW's palette: groups, and the tools in them, in a window to move. */
export function Palette() {
  const [group, setGroup] = useState<string | null>(null)
  const [q, setQ] = useState('')
  const [at, setAt] = useState<{ x: number; y: number }>(() => { try { return JSON.parse(localStorage.getItem(placeKey)!) ?? { x: 24, y: 60 } } catch { return { x: 24, y: 60 } } })
  const box = useRef<HTMLElement>(null), find = useRef<HTMLInputElement>(null)
  const panel = role === 'panel'
  useEffect(() => {
    const go = () => { setQ(''); find.current?.focus() }
    addEventListener('klab-find', go)
    return () => removeEventListener('klab-find', go)
  }, [])
  // Always so that its title can be taken hold of.
  const inside = (p: { x: number; y: number }) => ({ x: Math.max(0, Math.min(innerWidth - 80, p.x)), y: Math.max(36, Math.min(innerHeight - 60, p.y)) })
  const drag = (e: RPointer<HTMLElement>) => {
    if (e.button !== 0 || (e.target as Element).closest('button')) return
    const el = e.currentTarget, dx = e.clientX - at.x, dy = e.clientY - at.y
    el.setPointerCapture(e.pointerId)
    el.onpointermove = (m) => setAt(inside({ x: m.clientX - dx, y: m.clientY - dy }))
    el.onpointerup = () => { el.onpointermove = null; el.onpointerup = null; setAt((p) => (localStorage.setItem(placeKey, JSON.stringify(p)), p)) }
  }
  const ok = (e: Entry) => !panel || e.panel
  const place = (e: Entry) => (panel ? edit((d) => { const [next, n] = addOnPanel(d, e.kind, e.props); set({ selected: new Set([n.id]) }); return next }) : pick(e))
  const some = use((s) => s.selected.size > 0), running = use((s) => s.running)
  const doc = use((s) => s.doc), around = use((s) => s.around)
  const subs = group === 'Sub-VIs' && !panel ? ownSubs(doc, around) : []
  const list = q ? matches(q).filter(ok).slice(0, 24) : group ? [...of(group).filter(ok), ...subs] : null
  const p = inside(at)
  return (
    <aside className="palette" ref={box} style={{ left: p.x, top: p.y }} aria-label="Palette" onPointerDown={(e) => e.stopPropagation()}>
      <div className="top" onPointerDown={drag}>
        {group && !q && <button aria-label="Back" onClick={() => setGroup(null)}>‹</button>}
        <b>{q ? 'Found' : group ?? (panel ? 'Controls' : 'Functions and controls')}</b>
        <button aria-label="Close the palette" onClick={togglePalette}>✕</button>
      </div>
      <input ref={find} placeholder="Find" aria-label="Find in the palette" value={q} onChange={(e) => setQ(e.target.value)}
        onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') { setQ(''); e.currentTarget.blur() } if (e.key === 'Enter' && list?.[0]) { place(list[0]); e.currentTarget.blur() } }} />
      <fieldset className="tiles" disabled={panel && running}>
        {list ? <>
          {group === 'Sub-VIs' && !q && !panel && <>
            <button className="tile" disabled={!some} onClick={createSub} data-tip="Create from the selection|Turns the selected blocks into one block."><i>▣+</i><span>From selection</span></button>
            <button className="tile" onClick={fromFile} data-tip="From a file|Puts a saved program in as a block."><i><Icon name="open" /></i><span>From a file</span></button>
          </>}
          {list.map((e) => <Tile key={e.title + (e.props?.sub ?? '')} e={e} pick={place} />)}
          {!list.length && <p>Nothing of that name.</p>}
        </> : [...left, ...right].filter(([name]) => name === 'Sub-VIs' ? !panel : of(name).some(ok)).map(([name, sign, colour]) => (
          <button key={name} className="tile group" onClick={() => setGroup(name)} aria-label={name}><i style={{ color: colour }}>{sign}</i><span>{name}</span></button>
        ))}
      </fieldset>
    </aside>
  )
}
function Tile({ e, pick }: { e: Entry; pick: (e: Entry) => void }) {
  const held = use((s) => s.placing === e || s.drawing === e.kind)
  return (
    <button className={`tile ${held ? 'on' : ''}`} data-tip={help(e)} aria-label={e.title} aria-pressed={held}
      onPointerDown={(p) => { if (p.button === 0 && role === 'diagram') { (p.target as Element).releasePointerCapture?.(p.pointerId); pick(e) } }}
      onClick={(c) => { if (role === 'panel' || c.detail === 0) pick(e) }}>
      <i style={{ color: e.colour, borderColor: e.colour }}>{e.symbol}</i><span>{e.title}</span>
    </button>
  )
}

export function RightBar() {
  const [open, setOpen, at] = useDrawer()
  return (
      <div className="side right">
        {open && <aside className="drawer items" style={at} aria-label={open}>{of(open).map((e) => <Item key={e.title} e={e} />)}</aside>}
        <Strip groups={right} open={open} choose={setOpen} side="right" />
      </div>
  )
}
