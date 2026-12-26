import { useEffect } from 'react'
import { DiagramView, brief, copySelected, deleteSelected } from './Diagram'
import * as E from './edit'
import { inApp, onMenu, role, send, title, windows } from './link'
import { hasFrames, spec } from './model'
import { PanelView } from './Panel'
import { LeftBar, RightBar } from './Toolbars'
import { abort, connectWindows, dirty, edit, findPorts, get, load, newProgram, open, quietly, quit, redo, run, save, set, setHighlight, setProbes, undo, use, useLive } from './store'

const groups = ['Basics', 'Data', 'Arduino', 'Serial']
const groupOf = (name: string) => groups.find((g) => name.startsWith(g)) ?? 'Basics'
const examples = Object.entries(import.meta.glob('../examples/*.klab', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>)
  .map(([, text]) => ({ name: E.read(text).name, text })).sort((a, b) => a.name.localeCompare(b.name))

function Toolbar() {
  const running = use((s) => s.running), broken = use((s) => s.problems.length), highlight = use((s) => s.highlight)
  const name = use((s) => s.doc.name), changed = use(dirty), past = use((s) => s.past.length), future = use((s) => s.future.length)
  return (
    <header>
      <button className={`run ${broken ? 'broken' : ''}`} disabled={running} onClick={run} title={broken ? `Cannot run: ${broken} problem${broken > 1 ? 's' : ''}. Click to see.` : 'Run (Ctrl+R)'}>{broken ? '⇏' : '➔'}</button>
      <button className="abort" disabled={!running} onClick={abort} title="Abort execution (Ctrl+.)">⬣</button>
      <button className={highlight ? 'on' : ''} aria-pressed={highlight} onClick={() => setHighlight(!highlight)} title="Highlight execution: run slowly and show the values on the wires">💡</button>
      <hr />
      <button onClick={undo} disabled={!past} title="Undo (Ctrl+Z)">↶</button>
      <button onClick={redo} disabled={!future} title="Redo (Ctrl+Shift+Z)">↷</button>
      <hr />
      <button className="wide" onClick={newProgram}>New</button>
      <button className="wide" onClick={() => open()} title="Open (Ctrl+O)">Open</button>
      <button className="wide" onClick={() => save()} title="Save (Ctrl+S)">Save</button>
      <select value="" aria-label="Examples" onChange={(e) => open(examples.find((x) => x.name === e.target.value)!.text)}><option value="" disabled>Examples</option>{groups.map((g) => <optgroup key={g} label={g}>{examples.filter((x) => groupOf(x.name) === g).map((x) => <option key={x.name}>{x.name}</option>)}</optgroup>)}</select>
      <span className="name">{name}{changed ? ' *' : ''}</span>
      <button className="wide" onClick={() => windows('switch')} title="Show the Front Panel (Ctrl+E)">Front Panel</button>
      <button className="wide" onClick={() => windows('tile')} title="Both windows side by side (Ctrl+T)">Tile</button>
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
        return <li key={k}><button onClick={() => { reveal(p.node ?? p.wire); set({ selected: new Set([p.node ?? p.wire ?? ''])}) }}>{n && <b>{n.label || spec(n.kind).title}: </b>}{p.message}</button></li>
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

/** Everything the menu bar and the keys can ask for. */
const acts: Record<string, () => void> = {
  new: newProgram, open: () => open(), save: () => save(), 'save-as': () => save(true), quit,
  undo, redo, duplicate: copySelected, delete: deleteSelected,
  'select-all': () => set({ selected: new Set(get().doc.nodes.map((n) => n.id)) }),
  broken: () => edit((d) => E.remove(d, new Set(get().problems.flatMap((p) => p.wire ?? [])))),
  run, abort, highlight: () => setHighlight(!get().highlight),
  switch: () => windows('switch'), tile: () => windows('tile'),
}
const typing = () => !!document.activeElement?.matches('input:not([type=checkbox]), textarea')
let last = { name: '', at: 0 }
function act(name: string) {
  // A shortcut may come both from the menu bar and from the page.
  if (name === last.name && performance.now() - last.at < 90) return
  last = { name, at: performance.now() }
  if (typing() && ['undo', 'redo', 'select-all'].includes(name)) return void document.execCommand(name === 'select-all' ? 'selectAll' : name)
  if (role === 'panel' && !['switch', 'tile'].includes(name)) return void send({ t: 'do', name })
  acts[name]?.()
}
const shortcuts: Record<string, string> = { z: 'undo', y: 'redo', s: 'save', o: 'open', n: 'new', r: 'run', '.': 'abort', d: 'duplicate', e: 'switch', t: 'tile', b: 'broken', a: 'select-all' }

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
  if (role === 'panel') return <><PanelView /><Problems /><MenuView /></>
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
