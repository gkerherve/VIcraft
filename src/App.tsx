import { useEffect } from 'react'
import { DiagramView, brief, copySelected, deleteSelected } from './Diagram'
import * as E from './edit'
import { inApp, onMenu, role, send, title, windows } from './link'
import { hasFrames, spec } from './model'
import { PanelView } from './Panel'
import { Icon } from './icons'
import { cleanUp } from './tidy'
import { GridButton, RunBar, Tip } from './RunBar'
import { clearTool, toolKey } from './Tools'
import { LeftBar, RightBar } from './Toolbars'
import { abort, closeSub, createSub, pause, connectWindows, dirty, edit, findPorts, get, load, newProgram, open, quietly, quit, redo, run, save, set, step, setHighlight, setProbes, toggleGrid, undo, use, useLive } from './store'

const groups = ['Basics', 'Data', 'Arduino', 'Serial']
const groupOf = (name: string) => groups.find((g) => name.startsWith(g)) ?? 'Basics'
const examples = Object.entries(import.meta.glob('../examples/*.klab', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>)
  .map(([, text]) => ({ name: E.read(text).name, text })).sort((a, b) => a.name.localeCompare(b.name))

function Toolbar() {
  const highlight = use((s) => s.highlight), around = use((s) => s.around)
  const name = use((s) => s.doc.name), changed = use(dirty), past = use((s) => s.past.length), future = use((s) => s.future.length)
  return (
    <header>
      <RunBar act={act} step />
      <button className={highlight ? 'on' : ''} aria-pressed={highlight} onClick={() => setHighlight(!highlight)} data-tip="Highlight execution|Runs slowly and shows the values on the wires." aria-label="Highlight execution"><Icon name="light" /></button>
      <hr />
      <button onClick={undo} disabled={!past} data-tip="Undo|Ctrl+Z" aria-label="Undo"><Icon name="undo" /></button>
      <button onClick={redo} disabled={!future} data-tip="Redo|Ctrl+Shift+Z" aria-label="Redo"><Icon name="redo" /></button>
      <button onClick={() => act('clean-up')} data-tip="Clean up the diagram|Sets out the blocks and wires neatly. Ctrl+U" aria-label="Clean up the diagram"><Icon name="clean" /></button>
      <GridButton />
      <hr />
      <button onClick={newProgram} data-tip="New program|Ctrl+N" aria-label="New"><Icon name="new" /></button>
      <button onClick={() => open()} data-tip="Open|Ctrl+O" aria-label="Open"><Icon name="open" /></button>
      <button onClick={() => save()} data-tip="Save|Ctrl+S" aria-label="Save"><Icon name="save" /></button>
      <select value="" aria-label="Examples" onChange={(e) => open(examples.find((x) => x.name === e.target.value)!.text)}><option value="" disabled>Examples</option>{groups.map((g) => <optgroup key={g} label={g}>{examples.filter((x) => groupOf(x.name) === g).map((x) => <option key={x.name}>{x.name}</option>)}</optgroup>)}</select>
      <span className="name">{around.map((l, k) => <span key={l.key}><button className="way" onClick={() => closeSub(k)} data-tip={`Back to ${l.doc.name}`}>{l.doc.name}</button> › </span>)}{name}{changed ? ' *' : ''}</span>
      <button onClick={() => windows('switch')} data-tip="Show the Front Panel|Ctrl+E" aria-label="Front Panel"><Icon name="panel" /></button>
      <button onClick={() => windows('tile')} data-tip="Both windows side by side|Ctrl+T" aria-label="Tile"><Icon name="tile" /></button>
    </header>
  )
}

function Problems() {
  const list = use((s) => s.problems), show = use((s) => s.showProblems), message = use((s) => s.message)
  const nodes = use((s) => s.doc.nodes)
  if (message) return <div className="notice" role="alert"><p>{message}</p><button onClick={() => set({ message: null })}>Close</button></div>
  if (!show || !list.length) return null
  return (
    <div className="notice" role="alert">
      <h4>This program cannot run yet</h4>
      <ul>{list.map((p, k) => {
        const n = nodes.find((q) => q.id === p.node)
        return <li key={k}><button onClick={() => { reveal(p.node ?? p.wire); set({ selected: new Set([p.node ?? p.wire ?? ''])}); if (role === 'panel') windows('switch') }}>{n && <b>{n.label || spec(n.kind).title}: </b>}{p.message}</button></li>
      })}</ul>
      <button onClick={() => set({ showProblems: false })}>Close</button>
    </div>
  )
}
/** Turns the case structures around something to the frames it is in. */
function reveal(id: string | null) {
  const d = get().doc
  let q: { parent: string | null; frame: number } | undefined = d.nodes.find((n) => n.id === id) ?? d.wires.find((w) => w.id === id)
  while (q?.parent) {
    const { parent, frame } = q
    quietly((x) => E.change(x, parent, (n) => (hasFrames(n) ? { show: frame } : {})))
    q = d.nodes.find((n) => n.id === parent)
  }
}

function Probes() {
  const probes = use((s) => s.probes), nodes = use((s) => s.doc.nodes)
  const wires = useLive((l) => l.wires)
  if (!probes.length) return null
  return (
    <div className="probes">
      <h4>Probes</h4>
      {probes.map((p, k) => {
        const n = nodes.find((q) => p.startsWith(`${q.id}:`))
        return <div key={p}><i>{k + 1}</i><span>{n ? n.label || spec(n.kind).title : 'gone'}</span><output>{wires?.[p] === undefined ? 'not run' : brief(wires[p])}</output><button title="Remove probe" onClick={() => setProbes(probes.filter((q) => q !== p))}>✕</button></div>
      })}
    </div>
  )
}

function MenuView() {
  const m = use((s) => s.menu)
  if (!m) return null
  const close = () => set({ menu: null })
  return (
    <div className="shade" onPointerDown={close} onContextMenu={(e) => (e.preventDefault(), close())}>
      <div className="menu" role="menu" style={{ left: Math.min(m.x, innerWidth - 230), top: Math.min(m.y, innerHeight - m.items.length * 27 - 10) }} onPointerDown={(e) => e.stopPropagation()}>
        {m.items.map((i, k) => (i ? <button key={k} role="menuitem" disabled={i.off} onClick={() => { close(); i.do?.() }}><span>{i.ticked ? '✓' : ''}</span>{i.text}</button> : <hr key={k} />))}
      </div>
    </div>
  )
}

const zoom = (by: number) => void dispatchEvent(new CustomEvent('klab-zoom', { detail: by }))
/** Everything the menu bar and the keys can ask for. */
const acts: Record<string, () => void> = {
  new: newProgram, open: () => open(), save: () => save(), 'save-as': () => save(true), quit,
  undo, redo, duplicate: copySelected, delete: deleteSelected,
  'select-all': () => set({ selected: new Set(get().doc.nodes.map((n) => n.id)) }),
  broken: () => edit((d) => E.remove(d, new Set(get().problems.flatMap((p) => p.wire ?? [])))),
  subvi: createSub, back: () => closeSub(),
  'clean-up': () => { edit(cleanUp); requestAnimationFrame(() => zoom(0)) },
  grid: toggleGrid, step, run, pause, abort, highlight: () => setHighlight(!get().highlight),
  'zoom-in': () => zoom(1.25), 'zoom-out': () => zoom(1 / 1.25), 'zoom-all': () => zoom(0),
  switch: () => windows('switch'), tile: () => windows('tile'),
}
const typing = () => !!document.activeElement?.matches('input:not([type=checkbox]), textarea')
let last = { name: '', at: 0 }
function act(name: string) {
  // A shortcut may come both from the menu bar and from the page.
  if (name === last.name && performance.now() - last.at < 90) return
  last = { name, at: performance.now() }
  if (typing() && ['undo', 'redo', 'select-all'].includes(name)) return void document.execCommand(name === 'select-all' ? 'selectAll' : name)
  if (role === 'panel' && name === 'run' && get().problems.length) return set({ showProblems: true })
  if (role === 'panel' && !['switch', 'tile', 'grid'].includes(name)) return void send({ t: 'do', name })
  acts[name]?.()
}
const shortcuts: Record<string, string> = { z: 'undo', y: 'redo', s: 'save', o: 'open', n: 'new', r: 'run', '.': 'abort', p: 'pause', '=': 'zoom-in', '+': 'zoom-in', '-': 'zoom-out', '0': 'zoom-all', d: 'duplicate', g: 'grid', e: 'switch', t: 'tile', b: 'broken', u: 'clean-up', a: 'select-all' }

function keys(e: KeyboardEvent) {
  const k = e.key.toLowerCase()
  if (e.ctrlKey || e.metaKey) {
    if (k === ' ' && role === 'diagram') {
      e.preventDefault()
      return void dispatchEvent(new Event('klab-find'))
    }
    const name = e.shiftKey ? ({ z: 'redo', s: 'save-as' } as Record<string, string>)[k] : shortcuts[k]
    if (!name || (typing() && ['z', 'y', 'a'].includes(k))) return
    e.preventDefault()
    return act(name)
  }
  if (typing()) return
  if (k === 'f10') return e.preventDefault(), act('step')
  if (role === 'diagram' && !e.altKey && toolKey(k)) return
  if (k === 'escape' && role === 'diagram') clearTool()
  if (k === 'escape') set({ wiring: null, drawing: null, placing: null, menu: null, selected: new Set() })
  if ((k === 'delete' || k === 'backspace') && !(role === 'panel' && get().running)) {
    e.preventDefault()
    act('delete')
  }
}

export function App() {
  const name = use((s) => s.doc.name), changed = use((s) => role === 'diagram' && dirty(s))
  useEffect(() => {
    title(`${changed ? '• ' : ''}${name} – ${role === 'panel' ? 'Front Panel' : 'Block Diagram'}`)
  }, [name, changed])
  useEffect(() => {
    const leave = (e: BeforeUnloadEvent) => { if (role === 'diagram' && dirty(get())) e.preventDefault() }
    addEventListener('keydown', keys)
    if (!inApp) addEventListener('beforeunload', leave)
    return () => { removeEventListener('keydown', keys); removeEventListener('beforeunload', leave) }
  }, [])
  if (role === 'panel') return <><header className="plain"><RunBar act={act} /><i className="gap" /><GridButton /></header><PanelView /><Problems /><MenuView /><Tip /></>
  return (
    <>
      <Toolbar />
      <main>
        <LeftBar />
        <DiagramView />
        <RightBar />
      </main>
      <Probes />
      <Problems />
      <MenuView />
      <Tip />
    </>
  )
}

// Once for the window, however often React draws it.
onMenu(act)
connectWindows(act)
if (role === 'diagram') {
  findPorts()
  load(E.read(examples.find((x) => x.name === 'Arduino live chart')!.text), null)
}
