import { type PointerEvent as RPointer, useEffect, useRef, useState } from 'react'
import { inApp, role } from './link'
import { add, toGrid } from './edit'
import { about } from './describe'
import { Icon } from './icons'
import { Picture } from './pictures'
import { type Doc, type Props, type Spec, catalogue, colours, isStructure, spec } from './model'
import { type MenuItem, createSub, edit, get, insertSub, set, toggleHelp, togglePalette, use } from './store'
import { used } from './subvi'
import { allShapes, booleans, numbers, texts } from './faces'
import { type Ask, type Shown, type Tool, hearTools, tellTools, toolsWindow } from './toolsLink'

/** Things to put on the diagram. A numeric control has many faces. */
export interface Entry { kind: string; title: string; group: string; symbol: string; props?: Props; panel: boolean; colour?: string }

const faces: Record<string, [string, Props, string][]> = {
  array_control: [['Numeric Array Control', { type: '[dbl]' }, '[1.2]'], ['Integer Array Control', { type: '[i32]' }, '[12]'], ['Boolean Array Control', { type: '[bool]' }, '[TF]'], ['String Array Control', { type: '[str]' }, '[abc]']],
  graph: [['Waveform Graph', {}, '∿'], ['Area Graph', { look: 'area' }, '◢'], ['Stairs Graph', { look: 'stairs' }, '▟'], ['Stem Graph', { look: 'stem' }, '⫯⫯']],
  xy_graph: [['XY Graph', {}, 'xy'], ['Scatter Graph', { look: 'points' }, '∴'], ['Bar Graph', { look: 'bars' }, '▂▅▃'], ['Polar Graph', { view: 'polar' }, '◎']],
  intensity_graph: [['Intensity Graph', { view: 'heat' }, '▦'], ['Contour Graph', { view: 'contour' }, '◍'], ['3D Surface Graph', { view: 'surface' }, '3D'], ['Waterfall Graph', { view: 'waterfall' }, '≋']],
  stat_graph: [['Histogram Graph', { view: 'histogram', normal: true }, '▁▆▂'], ['Box Plot', { view: 'box' }, '⊟'], ['Violin Plot', { view: 'violin' }, '⧫'], ['Column Chart', { view: 'columns' }, '▃▇'], ['Horizontal Bar Chart', { view: 'rows' }, '☰'], ['Radar Chart', { view: 'radar' }, '⬠'], ['Pie Chart', { view: 'pie' }, '◔'], ['Ring Chart', { view: 'donut' }, '◯']],
}
// Numbers, Booleans and texts: each shape once, as what it mostly is.
for (const [kind, list] of [['num', numbers], ['bool', booleans], ['str', texts]] as const) for (const as of ['control', 'indicator'] as const)
  faces[`${kind}_${as}`] = list.filter((q) => q.as === as).map((q) => [q.title, { style: q.style, ...q.props }, ''])
faces.num_control.splice(1, 0, ['Integer Control', { style: 'numeric', rep: 'i32' }, ''])
faces.num_indicator.unshift(['Numeric Indicator', { style: 'numeric' }, ''])
const symbols: Record<string, string> = { str_control: 'abc', str_indicator: 'abc', array_indicator: '[ ]', chart: '∿→', graph: '∿', xy_graph: 'xy', while: '↻', for: 'N', case: '?', sequence: '▭▭', event: '⚡', num_const: '1.2', bool_const: 'T', str_const: '"a"', array_const: '[1,2]' }

const entry = (s: Spec): Entry => ({ kind: s.kind, title: s.title, group: s.group, symbol: s.symbol ?? symbols[s.kind] ?? '', panel: !!s.panel, colour: tint(s) })
function tint(s: Spec) {
  const t = (s.out[0]?.type ?? s.in[0]?.type ?? '').replace(/[[\]]/g, '')
  return colours[t === 'rep' || t === 'N' || t === 'D' || t === 'plot' || t === 'curve' || t === 'xy' || t === 'grid' || t === 'groups' ? 'dbl' : t === 'L' || t === 'B' ? 'bool' : t] ?? '#4a5160'
}
export const entries: Entry[] = catalogue.filter((s) => s.group).flatMap((s) => (faces[s.kind] ? faces[s.kind].map(([title, props, symbol]) => ({ ...entry(s), title, props, symbol, group: allShapes.find((q) => q.title === title)?.group ?? s.group, ...(props.type ? { colour: colours[props.type.slice(1, -1)] } : {}) })) : [entry(s)]))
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
export function pick(e: Entry) {
  const again = get().placing === e || get().drawing === e.kind
  set({ wiring: null, placing: again || isStructure(e) ? null : e, drawing: !again && isStructure(e) ? e.kind : null })
}

/** What a tool is for: its name, then its inputs and outputs. */
function help(e: Entry) {
  const s = spec(e.kind), list = (p: { name: string }[]) => p.map((q) => q.name).join(', ')
  const use = about[e.kind] ?? (e.panel ? `${s.panel === 'control' ? 'Control' : 'Indicator'} on the Front Panel.` : '')
  return [e.title, use, !e.panel && s.in.length ? `In: ${list(s.in)}` : '', !e.panel && s.out.length ? `Out: ${list(s.out)}` : ''].filter(Boolean).join('|')
}

export const matches = (q: string) => {
  return among(entries, q)
}
/** Those of `list` with these words in their name or group, best first. */
export const among = (list: Entry[], q: string) => {
  const text = q.toLowerCase().trim(), w = text.split(/\s+/)
  // What starts with the words comes first, then what has them in its name.
  const rank = (e: Entry) => { const t = e.title.toLowerCase(); return t.startsWith(text) ? 0 : w.every((s) => t.includes(s)) ? 1 : 2 }
  return list.filter((e) => w.every((s) => `${e.title} ${e.group} ${e.symbol}`.toLowerCase().includes(s))).sort((a, b) => rank(a) - rank(b))
}


type Group = [name: string, sign: string, colour?: string]
const left: Group[] = [
  ['Structures', '↻'], ['Numeric', '1+2', colours.dbl], ['Mathematics', 'ƒ(x)', colours.dbl], ['Boolean', '&|', colours.bool],
  ['Comparison', '≥', colours.bool], ['Array', '[ ]', colours.dbl], ['Cluster', '⊞', '#8a5a2b'], ['String', 'abc', colours.str],
  ['Timing', '⏱', colours.i32], ['Signal Processing', '∿', colours.dbl], ['Sub-VIs', '▣', '#4a5160'],
]
const right: Group[] = [
  ['Numeric controls', '1.2', colours.dbl], ['Knobs and sliders', '◴', colours.dbl], ['Choices', '☰', colours.i32], ['Gauges and bars', '◔', colours.dbl], ['Stop buttons', '■', '#cf2e2e'], ['Boolean controls', '◉', colours.bool], ['Lamps and signs', '●', colours.bool], ['String controls', 'abc', colours.str], ['Array controls', '[ ]', colours.dbl], ['Graph controls', '∿', colours.dbl],
  ['Arduino', '∞', colours.board], ['Serial', '⇄', colours.serial], ['File I/O', '🗎', '#5a6472'], ['Dialog & Error', '!', colours.err],
]

/** The palette's headings, as in LabVIEW, with the groups under each. */
const sections: [string, string[]][] = [
  ['Programming', ['Structures', 'Numeric', 'Boolean', 'Comparison', 'Array', 'Cluster', 'String', 'Timing', 'File I/O', 'Dialog & Error', 'Sub-VIs']],
  ['Mathematics and signals', ['Mathematics', 'Signal Processing']],
  ['Instruments', ['Arduino', 'Serial']],
  ['Controls and indicators', ['Numeric controls', 'Knobs and sliders', 'Choices', 'Gauges and bars', 'Stop buttons', 'Boolean controls', 'Lamps and signs', 'String controls', 'Array controls', 'Graph controls']],
]
const of = (group: string) => entries.filter((e) => e.group === group)
/** A picture; a sub-VI of one's own shows its name. */
export const Face = ({ e }: { e: Entry }) => (e.props?.sub ? <i>{e.symbol}</i> : <Picture kind={e.kind} title={e.title} />)
/** A bar of icons, in a menu. */
export function Icons({ list, pick }: { list: Entry[]; pick: (e: Entry) => void }) {
  return <div className="items">{list.map((e) => <button key={e.title} className="item" data-kind={e.kind} data-tip={help(e)} aria-label={e.title} onClick={() => pick(e)}><Face e={e} /></button>)}</div>
}
/** Every tool, for a right click on an empty place. */
export function palette(panel: boolean, pick: (e: Entry) => void): MenuItem[] {
  const all = [...entries.filter((e) => !panel || e.panel), ...(panel ? [] : ownSubs(get().doc, get().around))]
  return [{ text: 'Find', find: all, pick }, ...[...left, ...right].map(([name]) => ({ name, list: of(name).filter((e) => !panel || e.panel) })).filter((g) => g.list.length)
    .map(({ name, list }) => ({ text: name, sign: [...left, ...right].find((g) => g[0] === name)![1], tint: [...left, ...right].find((g) => g[0] === name)![2], sub: () => [{ text: '', icons: list, pick }] }))]
}

export const subEntry = (key: string, name: string): Entry => ({ kind: 'subvi', title: name, group: 'Sub-VIs', symbol: name.slice(0, 4), props: { sub: key }, panel: false, colour: '#4a5160' })
export const ownSubs = (doc: Doc, around: { key: string }[]) => {
  const open = around.map((l) => l.key)
  // Not those that would end up inside themselves.
  return Object.entries(doc.subs ?? {}).filter(([k, p]) => !open.some((o) => o === k || used(doc, p.nodes).has(o))).map(([k, p]) => subEntry(k, p.name))
}
export const fromFile = async () => {
  const key = await insertSub()
  if (key) set({ wiring: null, drawing: null, placing: subEntry(key, get().doc.subs![key].name) })
}
/** Where the palette was put, in each window. */
const placeKey = `klab-palette-place-${role}`
/** Ctrl+Space, also while the palette is closed. */
let wanted = false
export function findTool() {
  wanted = !get().palette
  if (wanted) togglePalette()
  else dispatchEvent(new Event('klab-find'))
  if (inApp) toolsWindow('find')
}
/** LabVIEW's palette: groups, and the tools in them, in a window to move. */
export const toolOf = (e: Entry): Tool => ({ title: e.title, sub: e.props?.sub })
export const entryOf = (t: Tool): Entry | undefined => (t.sub ? subEntry(t.sub, t.title) : entries.find((e) => e.title === t.title))
/** `out`: in a window of its own, and what that has been told. */
/** `only`: the window of one group. */
export function Palette({ out, pointed = '', only }: { out?: Shown; pointed?: string; only?: string }) {
  const [group, setGroup] = useState<string | null>(only ?? null)
  const [pinned, setPinned] = useState(false)
  const [q, setQ] = useState('')
  const [shut, setShut] = useState<string[]>([])
  const [over, setOver] = useState('')
  const [at, setAt] = useState<{ x: number; y: number }>(() => { try { return JSON.parse(localStorage.getItem(placeKey)!) ?? { x: 1e5, y: 52 } } catch { return { x: 1e5, y: 52 } } })
  const box = useRef<HTMLElement>(null), find = useRef<HTMLInputElement>(null)
  const panel = role === 'panel'
  useEffect(() => {
    const go = () => { setQ(''); find.current?.focus() }
    if (wanted) go()
    wanted = false
    addEventListener('klab-find', go)
    return () => removeEventListener('klab-find', go)
  }, [])
  // It stays at the edge when the window changes.
  const [, again] = useState(0)
  useEffect(() => { const f = () => again((k) => k + 1); f(); addEventListener('resize', f); return () => removeEventListener('resize', f) }, [])
  // Beside the program again when the windows are fitted to it.
  useEffect(() => { const f = () => setAt({ x: 1e5, y: 52 }); addEventListener('klab-fitted', f); return () => removeEventListener('klab-fitted', f) }, [])
  // Always so that its title can be taken hold of.
  const inside = (p: { x: number; y: number }) => ({ x: Math.max(0, Math.min(innerWidth - (box.current?.offsetWidth ?? 200) - 2, p.x)), y: Math.max(36, Math.min(innerHeight - (box.current?.offsetHeight ?? 330) - 26, p.y)) })
  const drag = (e: RPointer<HTMLElement>) => {
    if (e.button !== 0 || (e.target as Element).closest('button')) return
    const el = e.currentTarget, dx = e.clientX - inside(at).x, dy = e.clientY - inside(at).y
    el.setPointerCapture(e.pointerId)
    el.onpointermove = (m) => setAt(inside({ x: m.clientX - dx, y: m.clientY - dy }))
    el.onpointerup = () => { el.onpointermove = null; el.onpointerup = null; setAt((p) => (localStorage.setItem(placeKey, JSON.stringify(p)), p)) }
  }
  const ok = (e: Entry) => !panel || e.panel
  const place = (e: Entry) => (out ? (tellTools({ do: 'pick', tool: toolOf(e) }), toolsWindow('front')) : pick(e))
  const some = use((s) => s.selected.size > 0) || !!out?.some, running = use((s) => s.running) || !!out?.running
  const doc = use((s) => s.doc), around = use((s) => s.around)
  const subs = group === 'Sub-VIs' && !panel ? (out ? out.subs.map(([k, name]) => subEntry(k, name)) : ownSubs(doc, around)) : []
  const list = q ? matches(q).filter(ok).slice(0, 24) : group ? [...of(group).filter(ok), ...subs] : null
  const p = inside(at), name = over || pointed
  const close = () => (only ? (setPinned(false), toolsWindow('shut')) : out ? tellTools({ do: 'close' }) : togglePalette())
  // Each group in a window of its own, beside this one.
  const openGroup = (n: string) => (out ? toolsWindow('group', 0, 0, { group: n, n: [...left, ...right].findIndex(([g]) => g === n) }) : setGroup(n))
  return (
    <aside className={out ? 'palette out' : 'palette'} ref={box} style={out ? undefined : { left: p.x, top: p.y }} aria-label="Palette" onPointerDown={(e) => e.stopPropagation()}>
      <div className="top" onPointerDown={out ? (e) => { if (e.button === 0 && !(e.target as Element).closest('button')) (setPinned(true), toolsWindow('grab')) } : drag}>
        <b>{only ?? (panel ? 'Controls' : 'Functions')}</b>
        {only && <button className={`pin ${pinned ? 'on' : ''}`} aria-pressed={pinned} aria-label="Keep this window open" onClick={() => { setPinned(!pinned); toolsWindow('pin', pinned ? 0 : 1) }}><svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true"><path d="M5 2h6l-1 4 2.500 3h-9L6 6zM8 9v5.500" fill={pinned ? 'currentColor' : 'none'} stroke="currentColor" strokeWidth="1.500" strokeLinejoin="round" /></svg></button>}
        <button aria-label="Close the palette" onClick={close}>✕</button>
      </div>
      {!only && <div className="search">
        <button aria-label="Up to all groups" data-tip="Up to all groups" disabled={!group && !q} onClick={() => { setGroup(null); setQ('') }}><svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path d="M8 2.500 13.500 8H10v5.500H6V8H2.500z" fill="currentColor" /></svg></button>
      <input ref={find} placeholder="Find" aria-label="Find in the palette" value={q} onChange={(e) => setQ(e.target.value)}
        onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') { setQ(''); e.currentTarget.blur(); if (out) toolsWindow('front') } if (e.key === 'Enter' && list?.[0]) { place(list[0]); e.currentTarget.blur() } }} />
      </div>}
      <fieldset className="shelf" disabled={panel && running} onPointerOver={(e) => setOver((e.target as Element).closest('.tile')?.getAttribute('aria-label') ?? '')} onPointerLeave={() => setOver('')}>
        {list ? <>{!only && <h5>{q ? 'Found' : group}</h5>}<div className="tiles">
          {group === 'Sub-VIs' && !q && !panel && <>
            <button className="tile" aria-label="Create from the selection" disabled={!some} onClick={() => (out ? tellTools({ do: 'sub' }) : createSub())} data-tip="Create from the selection|Turns the selected blocks into one block."><i>▣+</i><span>From selection</span></button>
            <button className="tile" aria-label="From a file" onClick={() => (out ? tellTools({ do: 'file' }) : fromFile())} data-tip="From a file|Puts a saved program in as a block."><i><Icon name="open" /></i><span>From a file</span></button>
          </>}
          {list.map((e) => <Tile key={e.title + (e.props?.sub ?? '')} e={e} pick={place} out={out} over={name === e.title} />)}
          {!list.length && <p>Nothing of that name.</p>}
        </div></> : sections.map(([title, names]) => {
          const here = names.filter((name) => (name === 'Sub-VIs' ? !panel : of(name).some(ok))), closed = shut.includes(title)
          return here.length > 0 && <section key={title}>
            <h5><button aria-expanded={!closed} onClick={() => setShut(closed ? shut.filter((t) => t !== title) : [...shut, title])}><u className={closed ? 'closed' : ''} />{title}</button></h5>
            {!closed && <div className="tiles">{here.map((n) => <button key={n} className={`tile group ${name === n ? 'over' : ''}`} onClick={() => { openGroup(n); setOver('') }} aria-label={n}><Picture kind={n} /></button>)}</div>}
          </section>
        })}
      </fieldset>
      <output>{name || (list ? 'Click a tool, then the place for it' : 'Click a group to open it')}</output>
    </aside>
  )
}
function Tile({ e, pick, out, over }: { e: Entry; pick: (e: Entry) => void; out?: Shown; over: boolean }) {
  const here = use((s) => s.placing === e || s.drawing === e.kind), held = out ? out.held === (e.props?.sub ?? e.title) : here
  // Out of its own window a tool can be dragged onto the program's.
  const dragOut = (p: RPointer<HTMLElement>) => {
    const el = p.currentTarget, tool = toolOf(e)
    let far = false, last = 0
    el.setPointerCapture(p.pointerId)
    const outside = (m: PointerEvent) => m.clientX < 0 || m.clientY < 0 || m.clientX > innerWidth || m.clientY > innerHeight
    const end = () => { el.onpointermove = el.onpointerup = el.onpointercancel = null }
    el.onpointermove = (m) => {
      far ||= outside(m)
      if (far && m.timeStamp - last > 30) { last = m.timeStamp; toolsWindow('drag', 0, 0, tool) }
    }
    el.onpointerup = (m) => { end(); if (outside(m)) toolsWindow('drop', 0, 0, tool); else if (far) tellTools({ do: 'lost' }) }
    el.onpointercancel = end
  }
  return (
    <button className={`tile ${held ? 'on' : ''} ${over ? 'over' : ''}`} data-kind={e.kind} data-sub={e.props?.sub} data-tip={help(e)} aria-label={e.title} aria-pressed={held}
      onPointerDown={(p) => { if (p.button !== 0) return; if (out) dragOut(p); else if (role === 'diagram') { (p.target as Element).releasePointerCapture?.(p.pointerId); pick(e) } }}
      onClick={(c) => { if (out || role === 'panel' || c.detail === 0) pick(e) }}>
      <Face e={e} /><span>{e.title}</span>
    </button>
  )
}

/** In the app: keeps this window's palette, a window of its own, told, and does what it asks. */
export function PaletteLink() {
  const open = use((s) => s.palette), some = use((s) => s.selected.size > 0), running = use((s) => s.running), dark = use((s) => s.dark)
  const held = use((s) => s.placing?.props?.sub ?? s.placing?.title ?? (s.drawing ? entries.find((e) => e.kind === s.drawing)!.title : ''))
  const doc = use((s) => s.doc), around = use((s) => s.around)
  const subs = role === 'diagram' ? ownSubs(doc, around).map((e): [string, string] => [e.props!.sub, e.title]) : []
  const shown = JSON.stringify({ dark, some, running, held, subs } satisfies Shown), now = useRef(shown)
  now.current = shown
  useEffect(() => { tellTools({ t: 'shown', shown: JSON.parse(shown) }) }, [shown])
  useEffect(() => { toolsWindow(open ? 'show' : 'hide') }, [open])
  useEffect(() => {
    hearTools<Ask>((m) => {
      if (m.do === 'hello') return void tellTools({ t: 'shown', shown: JSON.parse(now.current) })
      if (m.do === 'close') return void (get().palette && togglePalette())
      if (m.do === 'close-help') return toggleHelp(false), get().tool === 'ask' ? set({ tool: 'auto' }) : undefined
      if (m.do === 'sub') return createSub()
      if (m.do === 'file') return void fromFile()
      if (m.do === 'over') return void dispatchEvent(new CustomEvent('klab-over', { detail: { kind: m.kind, sub: m.sub } }))
      if (m.do === 'lost') return set({ placing: null, drawing: null })
      const e = entryOf(m.tool)
      if (!e || (role === 'panel' && get().running)) return
      if (m.do === 'pick') return pick(get().placing?.title === e.title && get().placing?.props?.sub === e.props?.sub ? get().placing! : e)
      // The app gives the point in the whole window; the page starts below the title bar.
      dispatchEvent(new CustomEvent('klab-carry', { detail: { e, x: m.x, y: m.y - (m.h - innerHeight), drop: m.do === 'drop' } }))
    })
  }, [])
  return null
}
/** A tool carried here from the palette's own window; the point is in this page. */
export interface Carry { e: Entry; x: number; y: number; drop: boolean }
