import { useEffect } from 'react'
import { DiagramView, copySelected, deleteSelected } from './Diagram'
import { Ask } from './Ask'
import { EquationBuilder } from './EquationBuilder'
import { BuildForm, plain } from './BuildForm'
import { newProject, pickProject } from './projects'
import * as E from './edit'
import { examples } from './examples'
import { openMenu } from './Diagram'
import { lessons } from './lessons'
import { startMcp, teach } from './mcp'
import { Connect } from './Connect'
import { inApp, onMenu, product, role, send, subKey, title } from './link'
import { tellSubs } from './subLink'
import { IconButton, IconEditor } from './IconEditor'
import { hasFrames, spec } from './model'
import { MenuView } from './Menu'
import { PanelView, Shades } from './Panel'
import { Icon } from './icons'
import { Probes } from './Probes'
import { align, cleanUp } from './tidy'
import { GridButton, PaletteButton, RunBar, Tip, OtherButton } from './RunBar'
import { clearTool, nextTool, toolKey } from './Tools'
import { Help, HelpButton } from './Help'
import { toolsWindow } from './toolsLink'
import { news } from './news'
import { type Wish, hearStart, reply, seenNews, startWindow, wanted, wish } from './startLink'
import { onDrop } from './dropLink'
import { StatusBar } from './StatusBar'
import { Palette, PaletteLink, findTool } from './Toolbars'
import { abort, goToProblem, say, check, closeProgram, openEmpty, openPath, closeSub, createSub, pause, connectWindows, dirty, showOther, edit, findPorts, saveAsVI, get, load, newProgram, open, quietly, quit, redo, run, save, set, step, setHighlight, toggleGrid, toggleHelp, togglePalette, toggleRetain, fitWindows, undo, use } from './store'

function Toolbar() {
  const highlight = use((s) => s.highlight), retain = use((s) => s.retain), of = use((s) => s.of)
  const name = use((s) => s.doc.name), changed = use(dirty), past = use((s) => s.past.length), future = use((s) => s.future.length)
  return (
    <header>
      <RunBar act={act} step />
      <button className={highlight ? 'on bulb' : ''} aria-pressed={highlight} onClick={() => setHighlight(!highlight)} data-tip="Highlight execution|Runs slowly, and shows each value travel along its wire. The lamp is lit while it is on." aria-label="Highlight execution"><Icon name="light" /></button>
      <button className={retain ? 'on' : ''} aria-pressed={retain} onClick={toggleRetain} data-tip="Retain wire values|Keeps the last value of each wire. After a run, rest the pointer on a wire to see it, or set a probe." aria-label="Retain wire values"><Icon name="retain" /></button>
      <hr />
      <button onClick={undo} disabled={!past} data-tip="Undo|Ctrl+Z" aria-label="Undo"><Icon name="undo" /></button>
      <button onClick={redo} disabled={!future} data-tip="Redo|Ctrl+Shift+Z" aria-label="Redo"><Icon name="redo" /></button>
      <button aria-haspopup="menu" onClick={(e) => openMenu(e, [{ text: 'Clean up', do: () => act('clean-up') }, { text: 'Align', do: () => act('align') }, { text: 'Clean up and align', do: () => act('clean-align') }])} data-tip="Clean up the diagram|Clean up sets the blocks out anew. Align only moves each block level with its wire. Ctrl+U cleans up." aria-label="Clean up the diagram"><Icon name="clean" /></button>
      <GridButton />
      <PaletteButton />
      <HelpButton />
      <hr />
      {!subKey && <><button onClick={newProgram} data-tip="New program|Ctrl+N" aria-label="New"><Icon name="new" /></button>
      <button onClick={() => open()} data-tip="Open|Ctrl+O" aria-label="Open"><Icon name="open" /></button></>}
      <button onClick={() => act('save')} data-tip="Save|Ctrl+S" aria-label="Save"><Icon name="save" /></button>
      {/* In the app the window's title says it. */}<span className="name">{!inApp && <><b>{product}</b> · {name}{changed ? ' *' : ''}{subKey && of && <small> in {of}</small>}</>}</span>
      <OtherButton />
      <IconButton />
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
        return <li key={k}><button onClick={() => goToProblem(p)}>{n && <b>{n.label || n.ports?.title || spec(n.kind).title}: </b>}{p.message}</button></li>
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
    const around = d.nodes.find((n) => n.id === parent)
    // Only looking changes nothing.
    if (around && hasFrames(around) && (around.show ?? 0) !== frame) quietly((x) => E.change(x, parent, () => ({ show: frame })))
    q = around
  }
}

addEventListener('klab-found', (e) => { if (role === 'diagram') reveal((e as CustomEvent<string>).detail) })

const zoom = (by: number) => void dispatchEvent(new CustomEvent('klab-zoom', { detail: by }))
/** Everything the menu bar and the keys can ask for. */
const acts: Record<string, () => void> = {
  new: newProgram, open: () => open(), save: () => save(), 'save-as': () => save(true), 'save-vi': () => saveAsVI(), quit, close: () => void closeProgram().then((gone) => { if (gone) void showStart() }),
  undo, redo, duplicate: copySelected, delete: deleteSelected,
  'select-all': () => set({ selected: new Set(get().doc.nodes.map((n) => n.id)) }),
  broken: () => edit((d) => E.remove(d, new Set(get().problems.flatMap((p) => p.wire ?? [])))),
  subvi: createSub, back: () => void closeSub(), icon: () => set({ iconOf: '' }),
  'clean-up': () => { edit(cleanUp); requestAnimationFrame(() => zoom(0)) },
  align: () => edit(align), 'clean-align': () => { edit((d) => align(cleanUp(d))); requestAnimationFrame(() => zoom(0)) },
  examples: () => { const s = document.querySelector<HTMLSelectElement>('footer select'); s?.focus(); try { s?.showPicker() } catch { /* an old browser: it has the focus */ } },
  grid: toggleGrid, palette: togglePalette, help: () => toggleHelp(), step: () => void step('into'), 'step-over': () => void step('over'), 'step-out': () => void step('out'), retain: toggleRetain, run, pause, abort, highlight: () => setHighlight(!get().highlight),
  'zoom-in': () => zoom(1.25), 'zoom-out': () => zoom(1 / 1.25), 'zoom-all': () => zoom(0),
  build: () => set({ building: true }), 'project-new': () => void newProject().catch(say), 'project-open': () => void pickProject().catch(say),
  start: () => void showStart(), news: () => void showStart(true),
  switch: () => showOther(), tile: () => fitWindows(), mcp: () => set({ connecting: true }),
}
async function showStart(news = false) {
  await startWindow('start')
  await reply({ t: 'shown', news })
}
async function wished(m: Wish) {
  try {
    if (m.do === 'begin') {
      // With news, it comes once even if it is not wanted at every start.
      if (wanted() || seenNews() < news[0].version) await showStart()
      else await openEmpty()
    } else if (m.do === 'act' && m.name.startsWith('project-')) await (m.name === 'project-new' ? newProject() : pickProject())
    else if (m.do === 'act') act(m.name)
    else if (m.do === 'file') await openPath(m.path)
    else if (m.do === 'lesson') await teach(lessons.find((l) => l.name === m.name)!)
    else await open(examples.find((x) => x.name === m.name)!.text)
  } catch (e) {
    await reply({ t: 'error', text: String(e instanceof Error ? e.message : e) })
  }
}
/** In a sub-VI's window these are for the program it is in. */
const ofProgram = ['build', 'project-new', 'project-open', 'new', 'open', 'save', 'save-as', 'save-vi', 'quit', 'close', 'start', 'news', 'mcp']
const typing = () => !!document.activeElement?.matches('input:not([type=checkbox]), textarea')
let last = { name: '', at: 0 }
function act(name: string) {
  // A shortcut may come both from the menu bar and from the page.
  if (name === last.name && performance.now() - last.at < 90) return
  last = { name, at: performance.now() }
  if (typing() && ['undo', 'redo', 'select-all'].includes(name)) return void document.execCommand(name === 'select-all' ? 'selectAll' : name)
  if (role === 'panel' && name === 'run' && get().problems.length) void showOther() // The diagram then shows what is wrong.
  if (role === 'panel' && !['switch', 'tile', 'grid', 'palette', 'help', ...(subKey ? [] : ['build'])].includes(name)) return void send({ t: 'do', name })
  if (subKey && ofProgram.includes(name)) return void tellSubs({ t: 'act', name })
  acts[name]?.()
}
const shortcuts: Record<string, string> = { z: 'undo', y: 'redo', s: 'save', o: 'open', n: 'new', r: 'run', '.': 'abort', p: 'pause', '=': 'zoom-in', '+': 'zoom-in', '-': 'zoom-out', '0': 'zoom-all', d: 'duplicate', g: 'grid', k: 'palette', h: 'help', e: 'switch', t: 'tile', b: 'broken', u: 'clean-up', a: 'select-all' }

function keys(e: KeyboardEvent) {
  const k = e.key.toLowerCase()
  if (e.ctrlKey || e.metaKey) {
    if (k === ' ' && role === 'diagram') {
      e.preventDefault()
      return void findTool()
    }
    const name = e.shiftKey ? ({ z: 'redo', s: 'save-as' } as Record<string, string>)[k] : shortcuts[k]
    if (!name || (typing() && ['z', 'y', 'a'].includes(k))) return
    e.preventDefault()
    return act(name)
  }
  if (typing()) return
  if (k === 'f10') return e.preventDefault(), act('step-over')
  if (k === 'f11') return e.preventDefault(), act(e.shiftKey ? 'step-out' : 'step')
  if (role === 'diagram' && !e.altKey && toolKey(k)) return
  // Tab goes through the tools, as in LabVIEW.
  if (k === 'tab' && role === 'diagram' && !get().menu) return e.preventDefault(), nextTool(e.shiftKey ? -1 : 1)
  if (k === 'escape' && role === 'diagram') clearTool()
  if (k === 'escape') set({ wiring: null, drawing: null, placing: null, menu: null, selected: new Set() })
  const way = ({ arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] } as Record<string, number[]>)[k]
  if (way && get().selected.size && !get().menu && !document.activeElement?.matches('select') && !(role === 'panel' && get().running)) {
    e.preventDefault()
    // A step of the grid, or a little one with Alt or without the grid; Shift goes five times as far.
    const by = (get().grid && !e.altKey ? E.gridStep : role === 'panel' ? 1 : 2) * (e.shiftKey ? 5 : 1), ids = get().selected
    return edit((d) => (role === 'panel' ? E.nudgePanel : E.nudge)(d, ids, way[0] * by, way[1] * by), `nudge${[...ids].join()}`)
  }
  if ((k === 'delete' || k === 'backspace') && !(role === 'panel' && get().running)) {
    e.preventDefault()
    act('delete')
  }
}

/** An application from the program as it is now. */
function Building() {
  const connecting = use((s) => s.connecting), building = use((s) => s.building)
  if (connecting) return <Connect close={() => set({ connecting: false })} />
  if (!building) return null
  return <BuildForm start={plain(get().doc.name, get().theme)} program={async () => E.write(get().doc)} close={() => set({ building: false })} />
}

export function App() {
  const palette = use((s) => s.palette), help = use((s) => s.help || (role === 'diagram' && s.tool === 'ask'))
  const of = use((s) => s.of), name = use((s) => s.doc.name), changed = use((s) => role === 'diagram' && dirty(s))
  // The diagram's window, which is always there, shows and hides it for both.
  useEffect(() => { if (role === 'diagram') toolsWindow(help ? 'help-show' : 'help-hide') }, [help])
  useEffect(() => {
    title(`${changed ? '• ' : ''}${product} – ${name}${subKey && of ? ` in ${of}` : ''} – ${role === 'panel' ? 'Front Panel' : 'Block Diagram'}`)
  }, [name, changed, of])
  useEffect(() => {
    const leave = (e: BeforeUnloadEvent) => { if (role === 'diagram' && dirty(get())) e.preventDefault() }
    addEventListener('keydown', keys)
    if (!inApp) addEventListener('beforeunload', leave)
    return () => { removeEventListener('keydown', keys); removeEventListener('beforeunload', leave) }
  }, [])
  if (role === 'panel') return <><header className="plain"><RunBar act={act} /><span className="name">{!inApp && <><b>{product}</b> · {name}</>}</span><HelpButton /><PaletteButton /><OtherButton /></header><Shades /><PanelView /><Ask /><Building />{inApp ? <PaletteLink /> : palette && <Palette />}{help && <Help />}<StatusBar /><Problems /><MenuView /><Tip /></>
  return (
    <>
      <Toolbar />
      <main>
        <DiagramView />
        {inApp ? <PaletteLink /> : palette && <Palette />}
      </main>
      <StatusBar />
      {help && <Help />}
      <Probes />
      <Problems />
      <MenuView />
      <IconEditor />
      <Building />
      <EquationBuilder />
      <Tip />
    </>
  )
}

// Once for the window, however often React draws it.
onMenu(act)
connectWindows(act)
if (role === 'panel') void onDrop((path) => void wish({ do: 'file', path }))
if (role === 'diagram') {
  findPorts()
  // A sub-VI's window hears from the program's what it must show.
  if (!subKey) {
    startMcp()
    void hearStart<Wish>(wished)
  }
  // A file dropped on the diagram opens; a sub-VI's window passes it to the program's.
  void onDrop((path) => (subKey ? void wish({ do: 'file', path }) : void openPath(path).catch(say)))
  // In a browser there is no start-up image; the app waits for a choice.
  if (subKey) { /* It comes. */ } else if (inApp) check()
  else load(E.read(examples.find((x) => x.name === 'Arduino live chart')!.text), null)
}
