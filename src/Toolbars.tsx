import { isIcon } from './icon'
import { IconPicture } from './IconEditor'
import { lookName, skins, styled } from './faces'
import { type PointerEvent as RPointer, useEffect, useRef, useState } from 'react'
import { inApp, role } from './link'
import { add, lineOf, toGrid } from './edit'
import { about } from './describe'
import { Icon } from './icons'
import { Picture } from './pictures'
import { type Doc, colours, isStructure, spec } from './model'
import { type Entry, among, byTitle, entries, inGroup } from './entries'
import { type MenuItem, createSub, edit, get, insertSub, set, toggleHelp, togglePalette, use } from './store'
import { suiting } from './insert'
import { closedSections, keepSections, recent, use as useTool, watch } from './recent'
import { used } from './subvi'
import { type Ask, type Shown, type Tool, hearTools, tellTools, toolsWindow } from './toolsLink'

export { type Entry, among, entries }

/** Puts what was picked on the diagram, its middle at the point. */
export function put(e: Entry, at: { x: number; y: number }) {
  const line = lineOf({ id: '', kind: e.kind, x: 0, y: 0, label: '', parent: null, frame: 0, inputs: {}, props: { ...spec(e.kind).props, ...e.props } }), on = get().grid
  const x = at.x - 18 + (on ? toGrid(at.x - 18, 0) : 0), y = at.y - line + (on ? toGrid(at.y, 0) : 0)
  edit((d) => {
    const [next, n] = add(d, e.kind, x, y, { props: e.props })
    // The tool stays in hand, for more of them: Escape or a right click lets go.
    set({ selected: new Set([n.id]) })
    return next
  })
}

/** From a toolbar: click, then click on the diagram; or drag it there. */
export function pick(e: Entry) {
  noted(e)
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
/** The blocks of mathematics, group by group. */
const maths = ['Trigonometric', 'Hyperbolic', 'Exponential', 'Discrete Math', 'Special Functions', 'Constants', 'Formula', 'Linear Algebra', 'Fitting', 'Interpolation', 'Integration & Differentiation', 'Statistics', 'Probability', 'Polynomial', 'Geometry']
/** The same for signals. */
const signals = ['Signal Generation', 'Signal Operation', 'Windows', 'Filters', 'Spectral Analysis', 'Transforms', 'Signal Measurement']
/** And for files. */
const files = ['File I/O', 'File Handling', 'File Paths', 'Configuration Files', 'Binary Files', 'TDMS and Sound']
/** And for pictures. */
const pictures = ['Image Files', 'Image Drawing', 'Image Geometry', 'Image Shades', 'Image Filters', 'Image Particles', 'Image Measure', 'Image Search', 'Image Reading']
type Group = [name: string, sign: string, colour?: string]
const left: Group[] = [
  ['Structures', '↻'], ['Connectivity', '>_', '#4a5160'], ['Numeric', '1+2', colours.dbl], ['Boolean', '&|', colours.bool],
  ['Comparison', '≥', colours.bool], ['Array', '[ ]', colours.dbl], ['Cluster', '⊞', '#8a5a2b'], ['Map & Set', '{→}', '#7a5c00'], ['Variant', 'V', colours.variant], ['Complex', 'a+bi', colours.cdb], ['String', 'abc', colours.str],
  ['Timing', '⏱', colours.i32], ['Synchronization', '⇥', '#0b6e5a'], ['Data Manipulation', '≪', colours.i32], ['Control', 'PID', colours.dbl], ['Point By Point', '·∿', colours.dbl], ['Plots', '╱', colours.dbl], ['Sub-VIs', '▣', '#4a5160'],
  ...pictures.map((name): Group => [name, '▣', colours.img]), ...[...maths, ...signals].map((name): Group => [name, 'ƒ', colours.dbl]), ...files.slice(1).map((name): Group => [name, '🗎', '#5a6472']),
]
const right: Group[] = [
  ['Numeric controls', '1.2', colours.dbl], ['Knobs and sliders', '◴', colours.dbl], ['Choices', '☰', colours.i32], ['Gauges and bars', '◔', colours.dbl], ['Time and colour', '◷', colours.dbl], ['Stop buttons', '■', '#cf2e2e'], ['Boolean controls', '◉', colours.bool], ['Lamps and signs', '●', colours.bool], ['String controls', 'abc', colours.str], ['Paths', '%/', colours.str], ['Array controls', '[ ]', colours.dbl], ['Lists and tables', '▤', colours.str], ['Decorations', '▭', '#5a6472'], ['Graph controls', '∿', colours.dbl],
  ['Arduino', '∞', colours.board], ['Raspberry Pi', 'π', '#b3174c'], ['Serial', '⇄', colours.serial], ['Instruments', 'VISA', colours.serial], ['Network', '🖧', colours.serial], ['NI-DAQmx', 'NI', colours.task], ['File I/O', '🗎', '#5a6472'], ['Dialog & Error', '!', colours.err],
]

/** The palette's headings, as in LabVIEW, with the groups under each. */
const sections: [string, string[]][] = [
  ['Programming', ['Structures', 'Numeric', 'Boolean', 'Comparison', 'Array', 'Complex', 'Cluster', 'Map & Set', 'Variant', 'String', 'Timing', 'Synchronization', 'Data Manipulation', 'Plots', 'Dialog & Error', 'Connectivity', 'Sub-VIs']],
  ['Mathematics', maths],
  ['Signals', signals],
  ['Control', ['Control', 'Point By Point']],
  ['Images', pictures],
  ['Files', files],
  ['Instrument I/O', ['Arduino', 'Raspberry Pi', 'Instruments', 'Serial', 'Network', 'NI-DAQmx']],
  ['Controls and indicators', ['Numeric controls', 'Knobs and sliders', 'Choices', 'Gauges and bars', 'Time and colour', 'Stop buttons', 'Boolean controls', 'Lamps and signs', 'String controls', 'Paths', 'Array controls', 'Lists and tables', 'Graph controls', 'Decorations']],
]
const of = inGroup
/** Decorations are nothing for the diagram, functions nothing for the panel. */
const fits = (e: Entry, panel: boolean) => (panel ? e.panel : e.kind !== 'decor')
/** In the front panel's palette: all controls again in each of the looks. */
const looks = skins.filter((q) => q[0]).map(([v]): [string, string[]] => [lookName(v), styled.map((g) => `${lookName(v)}: ${g}`)])
const every = () => [...left, ...right, ...looks.flatMap(([, l]) => l.map((n): Group => [n, '']))]
/** A picture; a sub-VI of one's own shows its name. */
export const Face = ({ e }: { e: Entry }) => (e.props?.sub ? isIcon(e.icon) ? <IconPicture icon={e.icon} size={30} /> : <i>{e.symbol}</i> : <Picture kind={e.kind} title={e.title} />)
/** A bar of icons, in a menu. */
export function Icons({ list, pick }: { list: Entry[]; pick: (e: Entry) => void }) {
  return <div className="items">{list.map((e) => <button key={e.title} className="item" data-kind={e.kind} data-tip={help(e)} aria-label={e.title} onClick={() => pick(e)}><Face e={e} /></button>)}</div>
}
/** Remembers a tool as used. */
const noted = (e: Entry) => useTool(role === 'panel', toolOf(e))
/** The tools used last that are still there, newest first. */
const lately = (panel: boolean, subs: Entry[]): Entry[] => recent(panel).flatMap((t) => { const e = t.sub ? subs.find((q) => q.props?.sub === t.sub) : byTitle(t.title); return e && fits(e, panel) ? [e] : [] })
/** On top of a menu: what was used last. */
const latelyMenu = (panel: boolean, subs: Entry[], pick: (e: Entry) => void): MenuItem[] => { const l = lately(panel, subs); return l.length ? [{ text: 'Recent', sign: '↺', tint: '#6d7176', sub: () => [{ text: '', icons: l, pick }] }] : [] }
/** The groups with something in them, each a menu of icons. */
const grouped = (has: (name: string) => Entry[], pick: (e: Entry) => void, names?: string[]): MenuItem[] => [...left, ...right].filter(([name]) => !names || names.includes(name)).flatMap(([name, sign, tint]) => {
  const list = has(name)
  return list.length ? [{ text: name, sign, tint, sub: () => [{ text: '', icons: list, pick }] }] : []
})
/** All that can stand on the Front Panel, to replace something there. */
export function facesMenu(pick: (e: Entry) => void): (MenuItem | null)[] {
  const all = entries.filter((e) => e.panel && e.kind !== 'decor')
  return [{ text: 'Find', find: all, pick }, ...grouped((name) => all.filter((e) => e.group === name), pick)]
}
/** For a wire of this type: what can be put into it, and what can be wired to it. */
export function insertMenu(type: string, take: (e: Entry) => void): (MenuItem | null)[] {
  const pick = (e: Entry) => { noted(e); take(e) }
  const { into, onto } = suiting([...entries, ...ownSubs(get().doc, get().within)], type, get().doc)
  const menu = (list: Entry[]) => [{ text: 'Find', find: list, pick }, ...grouped((name) => list.filter((e) => e.group === name), pick)]
  return [...(into.length ? menu(into) : []), ...(into.length && onto.length ? [null] : []), ...(onto.length ? [{ text: 'Branch off to', sub: () => menu(onto) }] : [])]
}
/** Every tool, for a right click on an empty place. */
export function palette(panel: boolean, take: (e: Entry) => void): (MenuItem | null)[] {
  const pick = (e: Entry) => { noted(e); take(e) }
  const subs = panel ? [] : ownSubs(get().doc, get().within), all = [...entries.filter((e) => fits(e, panel)), ...subs]
  const has = (name: string) => of(name).filter((e) => fits(e, panel))
  // The diagram has too many groups for one menu: the first section's stand open, the others are a menu each.
  const folded: (MenuItem | null)[] = panel ? grouped(has, pick) : [...grouped(has, pick, sections[0][1]), null,
    ...sections.slice(1).flatMap(([title, names]): MenuItem[] => { const l = grouped(has, pick, names); return l.length ? [{ text: title, sub: () => l }] : [] })]
  return [{ text: 'Find', find: all, pick }, ...latelyMenu(panel, subs, pick), ...folded,
  ...(panel ? [null, ...looks.map(([look, names]): MenuItem => ({ text: look, sub: () => names.map((n) => n.split(': ')[1]).map((g, k) => ({ text: g, sign: left.concat(right).find((q) => q[0] === g)![1], tint: left.concat(right).find((q) => q[0] === g)![2], sub: () => [{ text: '', icons: of(names[k]), pick }] })) }))] : [])]
}

export const subEntry = (key: string, name: string, icon?: string): Entry => ({ kind: 'subvi', title: name, group: 'Sub-VIs', symbol: name.slice(0, 4), icon, props: { sub: key }, panel: false, colour: '#4a5160' })
export const ownSubs = (doc: Doc, open: string[]) => {
  // Not those that would end up inside themselves.
  return Object.entries(doc.subs ?? {}).filter(([k, p]) => !open.some((o) => o === k || used(doc, p.nodes).has(o))).map(([k, p]) => subEntry(k, p.name, p.icon))
}
export const fromFile = async () => {
  const key = await insertSub()
  if (key) set({ wiring: null, drawing: null, placing: subEntry(key, get().doc.subs![key].name, get().doc.subs![key].icon) })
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
export const entryOf = (t: Tool): Entry | undefined => (t.sub ? subEntry(t.sub, t.title) : byTitle(t.title))
/** `out`: in a window of its own, and what that has been told. */
/** `only`: the window of one group. */
export function Palette({ out, pointed = '', only }: { out?: Shown; pointed?: string; only?: string }) {
  const [group, setGroup] = useState<string | null>(only ?? null)
  const [pinned, setPinned] = useState(false)
  const [q, setQ] = useState('')
  // Collapsed, but for the first: what is opened or closed stays so, also next time.
  const [shut, shutNow] = useState<string[]>(() => closedSections(role === 'panel', [...sections.slice(1).map(([t]) => t), ...looks.map(([t]) => t)]))
  const setShut = (l: string[]) => { shutNow(l); keepSections(role === 'panel', l) }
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
  const ok = (e: Entry) => fits(e, panel)
  const place = (e: Entry) => (out ? (tellTools({ do: 'pick', tool: toolOf(e) }), toolsWindow('dismiss'), toolsWindow('front')) : pick(e))
  const some = use((s) => s.selected.size > 0) || !!out?.some, running = use((s) => s.running) || !!out?.running
  const doc = use((s) => s.doc), within = use((s) => s.within)
  const mine = panel ? [] : out ? out.subs.map(([k, name, icon]) => subEntry(k, name, icon)) : ownSubs(doc, within)
  const subs = group === 'Sub-VIs' ? mine : []
  const [, usedAgain] = useState(0)
  useEffect(() => watch(() => usedAgain((k) => k + 1)), [])
  const last = only ? [] : lately(panel, mine).slice(0, 8)
  const list = q ? matches(q).filter(ok).slice(0, 24) : group ? [...of(group).filter(ok), ...subs] : null
  const p = inside(at), name = over || pointed
  const close = () => (only ? (setPinned(false), toolsWindow('shut')) : out ? tellTools({ do: 'close' }) : togglePalette())
  // Each group in a window of its own, beside this one.
  const openGroup = (n: string) => (out ? toolsWindow('group', 0, 0, { group: n, n: every().findIndex(([g]) => g === n) }) : setGroup(n))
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
        </div></> : <>{last.length > 0 && <section>
          <h5><button aria-expanded={!shut.includes('Recent')} onClick={() => setShut(shut.includes('Recent') ? shut.filter((t) => t !== 'Recent') : [...shut, 'Recent'])}><u className={shut.includes('Recent') ? 'closed' : ''} />Recent</button></h5>
          {!shut.includes('Recent') && <div className="tiles">{last.map((e) => <Tile key={e.title + (e.props?.sub ?? '')} e={e} pick={place} out={out} over={name === e.title} />)}</div>}
        </section>}{[...sections, ...(panel ? looks : [])].map(([title, names]) => {
          const here = names.filter((name) => (name === 'Sub-VIs' ? !panel : of(name).some(ok))), closed = shut.includes(title)
          return here.length > 0 && <section key={title}>
            <h5><button aria-expanded={!closed} onClick={() => setShut(closed ? shut.filter((t) => t !== title) : [...shut, title])}><u className={closed ? 'closed' : ''} />{title}</button></h5>
            {!closed && <div className="tiles">{here.map((n) => <button key={n} className={`tile group ${name === n ? 'over' : ''}`} onClick={() => { openGroup(n); setOver('') }} aria-label={n}><Picture kind={n} /></button>)}</div>}
          </section>
        })}</>}
      </fieldset>
      <output>{name.replace(/^.*: /, '') || (list ? 'Click a tool, then the place for it' : 'Click a group to open it')}</output>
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
    <button className={`tile ${e.props?.skin ? `wears-${e.props.skin}` : ''} ${held ? 'on' : ''} ${over ? 'over' : ''}`} data-kind={e.kind} data-sub={e.props?.sub} data-tip={help(e)} aria-label={e.title} aria-pressed={held}
      onPointerDown={(p) => { if (p.button !== 0) return; if (out) dragOut(p); else if (role === 'diagram') { (p.target as Element).releasePointerCapture?.(p.pointerId); pick(e) } }}
      onClick={(c) => { if (out || role === 'panel' || c.detail === 0) pick(e) }}>
      <Face e={e} /><span>{e.title}</span>
    </button>
  )
}

/** In the app: keeps this window's palette, a window of its own, told, and does what it asks. */
export function PaletteLink() {
  const open = use((s) => s.palette), some = use((s) => s.selected.size > 0), running = use((s) => s.running), theme = use((s) => s.theme)
  const held = use((s) => s.placing?.props?.sub ?? s.placing?.title ?? (s.drawing ? entries.find((e) => e.kind === s.drawing)!.title : ''))
  const doc = use((s) => s.doc), within = use((s) => s.within)
  const subs = role === 'diagram' ? ownSubs(doc, within).map((e): [string, string, string?] => [e.props!.sub, e.title, e.icon]) : []
  const shown = JSON.stringify({ theme, some, running, held, subs } satisfies Shown), now = useRef(shown)
  now.current = shown
  // A palette serves several windows: the one in front says again what it is to show.
  useEffect(() => { const f = () => void tellTools({ t: 'shown', shown: JSON.parse(now.current) }); addEventListener('focus', f); return () => removeEventListener('focus', f) }, [])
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
      if (m.do === 'drop') noted(e)
      if (m.do === 'pick') return pick(get().placing?.title === e.title && get().placing?.props?.sub === e.props?.sub ? get().placing! : e)
      // The app gives the point in the whole window; the page starts below the title bar.
      dispatchEvent(new CustomEvent('klab-carry', { detail: { e, x: m.x, y: m.y - (m.h - innerHeight), drop: m.do === 'drop' } }))
    })
  }, [])
  return null
}
/** A tool carried here from the palette's own window; the point is in this page. */
export interface Carry { e: Entry; x: number; y: number; drop: boolean }
