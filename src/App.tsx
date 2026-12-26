import { useEffect } from 'react'
import { DiagramView, brief, copySelected, deleteSelected } from './Diagram'
import * as E from './edit'
import { Inspector } from './Inspector'
import { spec } from './model'
import { Palette, Picker, spot } from './Palette'
import { PanelView } from './Panel'
import { abort, dirty, edit, findPorts, get, load, newProgram, open, quietly, redo, run, save, set, setHighlight, setProbes, undo, use, useLive } from './store'

const examples = Object.entries(import.meta.glob('../examples/*.klab', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>)
  .map(([, text]) => ({ name: E.read(text).name, text })).sort((a, b) => a.name.localeCompare(b.name))

function Toolbar() {
  const running = use((s) => s.running), broken = use((s) => s.problems.length), view = use((s) => s.view), highlight = use((s) => s.highlight)
  const name = use((s) => s.doc.name), changed = use(dirty), past = use((s) => s.past.length), future = use((s) => s.future.length)
  return (
    <header>
      <b className="brand">kLab</b>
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
      <select value="" aria-label="Examples" onChange={(e) => open(examples.find((x) => x.name === e.target.value)!.text)}><option value="" disabled>Examples</option>{examples.map((x) => <option key={x.name}>{x.name}</option>)}</select>
      <span className="name">{name}{changed ? ' *' : ''}</span>
      <div className="tabs" role="tablist">
        {([['panel', 'Front Panel'], ['both', 'Both'], ['diagram', 'Block Diagram']] as const).map(([v, t]) => <button key={v} role="tab" aria-selected={view === v} className={view === v ? 'on' : ''} onClick={() => set({ view: v })}>{t}</button>)}
      </div>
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
        return <li key={k}><button onClick={() => { reveal(p.node ?? p.wire); set({ selected: new Set([p.node ?? p.wire ?? '']), view: get().view === 'panel' ? 'both' : get().view }) }}>{n && <b>{n.label || spec(n.kind).title}: </b>}{p.message}</button></li>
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
    quietly((x) => E.change(x, parent, (n) => (n.kind === 'case' ? { show: frame } : {})))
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

const mouse = { x: 200, y: 200 }
function keys(e: KeyboardEvent) {
  const cmd = e.ctrlKey || e.metaKey, k = e.key.toLowerCase()
  const typing = (e.target as HTMLElement).matches?.('input, textarea, select')
  const act: (() => void) | undefined = cmd
    ? { z: typing ? undefined : e.shiftKey ? redo : undo, y: typing ? undefined : redo, s: () => save(e.shiftKey), o: () => open(), n: newProgram, r: run, '.': abort, d: copySelected,
        e: () => set({ view: get().view === 'panel' ? 'diagram' : 'panel' }), t: () => set({ view: 'both' }),
        b: () => edit((d) => E.remove(d, new Set(get().problems.flatMap((p) => p.wire ?? [])))),
        a: typing ? undefined : () => set({ selected: new Set(get().doc.nodes.map((n) => n.id)) }),
        ' ': () => set({ picker: { ...mouse, on: get().view === 'panel' ? 'panel' : 'diagram', wx: spot.x, wy: spot.y } }) }[k]
    : typing ? undefined
    : { delete: deleteSelected, backspace: deleteSelected, escape: () => set({ wiring: null, drawing: null, menu: null, picker: null, selected: new Set() }) }[k]
  if (!act) return
  e.preventDefault()
  act()
}

export function App() {
  const view = use((s) => s.view)
  useEffect(() => {
    const at = (e: PointerEvent) => Object.assign(mouse, { x: e.clientX, y: e.clientY })
    const leave = (e: BeforeUnloadEvent) => { if (dirty(get())) e.preventDefault() }
    addEventListener('keydown', keys)
    addEventListener('pointermove', at)
    if (!('__TAURI_INTERNALS__' in window)) addEventListener('beforeunload', leave)
    findPorts()
    if (!get().doc.nodes.length) load(E.read(examples.find((x) => x.name === 'Arduino live chart')!.text), null)
    return () => { removeEventListener('keydown', keys); removeEventListener('pointermove', at); removeEventListener('beforeunload', leave) }
  }, [])
  return (
    <>
      <Toolbar />
      <main>
        <Palette />
        <div className={`views ${view}`}>
          {view !== 'diagram' && <PanelView />}
          {view !== 'panel' && <DiagramView />}
        </div>
        <Inspector />
      </main>
      <Probes />
      <Problems />
      <Picker />
      <MenuView />
    </>
  )
}
