// What an AI can do in VIcraft. Its requests come through the engine
// (`engine/src/mcp.rs`, which also has the guide and the list of tools); they
// are done here, in the diagram's window, as a person would do them.
import { call, isVI, readVI } from './api'
import { about } from './describe'
import * as E from './edit'
import { entries } from './entries'
import { examples, groupOf, groups } from './examples'
import { type Lesson, lessons } from './lessons'
import { inApp, role, send } from './link'
import { type Doc, type Node, type Port, frames, hasFrames, inputs, isLoop, isStructure, outputs, spec, terms, typeName } from './model'
import { snapshot } from './picture'
import { Stopped, askPanel, hide, onPanel, showStep, showing, stopShow } from './show'
import { type Step, apply, brief, nodeOf, rehearse } from './steps'
import { openEmpty, type Live, type Problem, abort, checkNow, dirty, edit, empty, fitWindows, get, load, quietly, run, saved, set, setValue, undo } from './store'
import { cleanUp } from './tidy'

type Args = Record<string, any>
const wait = (ms: number) => new Promise((f) => setTimeout(f, ms))

/** JSON with one thing of a list on each line. */
function lines(o: Record<string, any>): string {
  const own = Object.entries(o).filter(([, v]) => v !== undefined)
  return `{\n${own.map(([k, v]) => ` ${JSON.stringify(k)}: ${Array.isArray(v) && v.length && typeof v[0] === 'object' ? `[\n${v.map((q) => `  ${JSON.stringify(q)}`).join(',\n')}\n ]` : JSON.stringify(v)}`).join(',\n')}\n}`
}
/** Long lists by their ends and what lies between. */
function short(v: any): any {
  if (typeof v === 'number') return Number.isInteger(v) ? v : +v.toPrecision(7)
  if (typeof v === 'string') return v.length > 2000 ? `${v.slice(0, 2000)}… (${v.length} characters)` : v
  if (Array.isArray(v)) {
    if (v.length <= 24) return v.map(short)
    const n = v.filter((q) => typeof q === 'number')
    return { length: v.length, first: v.slice(0, 8).map(short), last: v.slice(-4).map(short), ...(n.length ? { min: short(n.reduce((a, b) => Math.min(a, b))), max: short(n.reduce((a, b) => Math.max(a, b))) } : {}) }
  }
  return v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, q]) => [k, short(q)])) : v
}

const letters: Record<string, string> = { N: 'number or array of numbers', D: 'real number', I: 'whole number', L: 'Boolean or whole number', B: 'Boolean', E: 'number, text or Boolean', T: 'any type', any: 'any type', rep: 'number (dbl, or i32 with rep)', given: 'as in props.type', plot: 'number, bundle of numbers, or array', curve: 'array, array of arrays, or bundle', xy: 'bundle of X and Y arrays, or array of these', grid: 'table [[dbl]]', groups: 'array, or several', cluster: 'cluster', bundle: 'cluster' }
const typed = (t: string) => letters[t] ?? (t === '[T]' ? 'array of any type' : t.startsWith('#') ? 'any type' : typeName(t))
const port = (p: Port) => `${p.label ?? p.name}: ${typed(p.type)}${p.default !== undefined ? ` = ${JSON.stringify(p.default)}` : ''}`
function find({ search = '', group = '' }: Args) {
  const w = String(search).toLowerCase().split(/\s+/).filter(Boolean), g = String(group).toLowerCase()
  if (!w.length && !g) {
    const all = [...new Set(entries.map((e) => e.group))]
    return `Every block, by group. Ask again with a group or words for inputs and outputs.\n${all.map((q) => `${q}: ${entries.filter((e) => e.group === q).map((e) => (e.props && Object.keys(e.props).length ? e.title : `${e.title} (${e.kind})`)).join(', ')}`).join('\n')}`
  }
  const hits = entries.filter((e) => (!g || e.group.toLowerCase().includes(g)) && w.every((q) => `${e.title} ${e.kind} ${e.group} ${about[e.kind] ?? ''}`.toLowerCase().includes(q)))
  if (!hits.length) return 'Nothing found. Without words you get all names.'
  const seen = new Set<string>(), more = hits.length > 60
  return lines({ blocks: hits.slice(0, 60).map((e) => {
    const s = spec(e.kind), n: Node = { id: '', x: 0, y: 0, w: 300, h: 200, parent: null, frame: 0, label: '', inputs: {}, kind: e.kind, props: { ...s.props, ...e.props } }
    if (seen.has(e.kind)) return { block: e.title, kind: e.kind, props: e.props }
    seen.add(e.kind)
    const t = isStructure(n) ? terms(n) : null
    return { block: e.title, kind: e.kind, group: e.group, about: about[e.kind],
      in: t ? t.filter((q) => q.dir === 'in').map((q) => `${q.port}: ${q.name}`) : inputs(n).map(port), out: t ? t.filter((q) => q.dir === 'out').map((q) => `${q.port}: ${q.name}`) : outputs(n).map(port),
      ...(Object.keys(n.props).length ? { props: n.props } : {}), ...(s.grow || e.kind === 'unbundle' ? { more: 'props.n sets how many' } : {}) }
  }), ...(more ? { note: `${hits.length - 60} more: give more words.` } : {}) })
}

const problems = (d: Doc, list: Problem[]) => list.map((p) => {
  const w = p.wire ? d.wires.find((q) => q.id === p.wire) : undefined
  return { ...(p.node ? { block: p.node } : {}), ...(w ? { wire: `${w.from.node}.${w.from.port} → ${w.to.node}.${w.to.port}` } : {}), message: p.message }
})
async function program() {
  await checkNow()
  const s = get(), d = s.doc
  return lines({
    name: d.name, file: s.path, unsaved_changes: dirty(s), running: s.running,
    blocks: d.nodes.map((n) => ({
      id: n.id, kind: n.kind, ...(n.label ? { label: n.label } : { title: n.ports?.title ?? spec(n.kind).title }),
      ...(n.parent ? { in: (() => { const p = d.nodes.find((q) => q.id === n.parent); return p && hasFrames(p) ? `${n.parent}#${frames(p)[n.frame]}` : n.parent })() } : {}),
      ...(Object.keys(n.props).length ? { props: short(n.props) } : {}), ...(Object.keys(n.inputs).length ? { inputs: n.inputs } : {}),
      ...(n.tunnels?.length ? { tunnels: n.tunnels.map((t) => `${t.id} ${t.kind}${isLoop(n) && t.kind !== 'shift' ? (t.index ? ' indexing' : t.join ? ' concatenating' : '') : ''}${t.when ? ' conditional' : ''}`) } : {}),
      ...(n.kind === 'decor' ? {} : { at: [n.x, n.y] }), ...(isStructure(n) ? { size: [n.w, n.h] } : {}), ...(n.panel ? { panel: n.panel } : {}),
    })),
    wires: d.wires.map((w) => ({ id: w.id, from: `${w.from.node}.${w.from.port}`, to: `${w.to.node}.${w.to.port}`, type: s.types[`${w.from.node}:${w.from.port}`] })),
    problems: problems(d, s.problems),
  })
}

/** Not lost without the user's word. */
function mayGo(a: Args) {
  if (get().running) throw new Error('A program is running. Stop it first with stop_program.')
  if (dirty(get()) && !a.discard) throw new Error(`“${get().doc.name}” has changes that are not saved. Save it with save_program, or ask the user whether they may be lost and then give discard: true.`)
}
const types = async (d: Doc) => (await call<{ types: Record<string, string> }>('check', { program: d })).types

/** What running it would do in the world. */
function reach(d: Doc): string[] {
  const all = [...d.nodes, ...Object.values(d.subs ?? {}).flatMap((p) => p.nodes)]
  return [...new Set(all.flatMap((n) => (n.kind === 'arduino_open' || n.kind === 'serial_open') && !['Simulated', 'Loopback'].includes(n.props.port) ? [`uses the device at ${n.props.port}`] : n.kind === 'file_delete' ? ['deletes files'] : /^file_(write|row|copy|move|folder_new|config_write|config_remove|tdms_write|wav_write)/.test(n.kind) ? ['writes to files'] : []))]
}
async function start(a: Args) {
  if (get().running) return
  await checkNow()
  if (get().problems.length) throw new Error(`The program cannot run yet:\n${JSON.stringify(problems(get().doc, get().problems), null, 1)}`)
  const real = reach(get().doc)
  if (real.length && !a.user_agreed) throw new Error(`It was not started: this program ${real.join(' and ')}. Tell the user what will happen and, once they agree, call again with user_agreed: true.`)
  await run()
  if (!get().running && get().message) throw new Error(get().message!)
}
const isShown = (n: Node) => spec(n.kind).panel === 'indicator' && n.kind !== 'decor'
async function read(ids?: string[]) {
  const d = get().doc, want = ids?.map((id) => nodeOf(d, id)) ?? d.nodes.filter(isShown)
  const l = await call<Live | null>('snapshot', { widths: Object.fromEntries(d.nodes.filter((n) => n.kind !== 'stat_graph').map((n) => [n.id, 60])), watch: false })
  if (!l) return { note: 'It has not run yet.' }
  return {
    running: l.running, ...(l.ask ? { dialog: { kind: l.ask.kind, message: l.ask.message, ...l.ask.q, how_to_answer: 'It waits. Set the control “dialog”: to the number of the button, the text, the path or the values; null cancels.' } } : {}), seconds: short(l.time ?? 0), ...(l.failure ? { failure: l.failure } : {}), ...(Object.keys(l.loops).length ? { turns_of_loops: l.loops } : {}),
    values: want.map((n) => {
      const c = l.charts[n.id]
      // Each step of a curve by its middle.
      return { id: n.id, label: n.label, value: c ? c.map((t) => ({ points: t.count, values: short(t.lo.map((v, k) => (t.hi[k] != null && v != null ? (v + t.hi[k]!) / 2 : v))) })) : n.id in l.values ? short(l.values[n.id]) : short(n.props.value) }
    }),
  }
}
async function ends(ms: number) {
  const end = Date.now() + ms
  while (get().running && Date.now() < end) await wait(30)
}

async function use(id: string, value: any) {
  if (id === 'dialog') {
    const ask = (await call<Live | null>('snapshot', { watch: false, charts: false }))?.ask
    if (!ask) throw new Error('The program asks nothing at the moment.')
    return void (await call('reply', { id: ask.id, value: value ?? null }))
  }
  const n = nodeOf(get().doc, id)
  if (spec(n.kind).panel !== 'control') throw new Error(`“${id}” is no control: only controls can be set.`)
  if (n.kind === 'num_control') {
    value = Number(value)
    if (Number.isNaN(value)) throw new Error(`“${n.id}” takes a number.`)
    if (n.props.rep === 'i32') value = Math.round(value)
  } else if (n.kind === 'bool_control') value = value === true || value === 'true' || value === 1
  else if (n.kind === 'str_control') value = String(value)
  else if (n.kind === 'array_control' && !Array.isArray(value)) throw new Error(`“${n.id}” takes an array.`)
  setValue(n.id, value, n.kind === 'bool_control' && n.props.action === 'latch')
}

async function change(a: Args): Promise<string> {
  const steps: Step[] = a.steps
  if (!Array.isArray(steps) || !steps.length) throw new Error('“steps” is a list of what to do.')
  const alters = (s: Step) => !['say', 'run', 'stop', 'use'].includes(s.do)
  if (get().running && steps.some(alters)) throw new Error('A program is running. Stop it first with stop_program.')
  // Blocks an AI leaves without an id get one now, the same in the rehearsal.
  for (const s of steps) if (!s.id && (s.do === 'add' || s.do === 'shift_register')) s.id = E.newId('n')
  const before = get().doc, neat = a.clean_up ?? !before.nodes.length
  // When the user watches, all is tried out first, and so it is known where everything will be.
  let plan: Doc | undefined
  if (a.show) {
    plan = await rehearse(before, steps, types)
    if (neat) plan = cleanUp(plan)
  }
  const notes: string[] = [], join = a.show ? '' : `mcp${Math.random()}`
  let done = 0
  const does = async (s: Step) => {
    if (s.do === 'run') return start(a)
    if (s.do === 'stop') return abort()
    if (s.do === 'use') return use(s.id!, s.value)
    for (;;) {
      const d = get().doc, [next, said] = await apply(d, s, types, neat ? plan : undefined)
      // The user may have changed something meanwhile.
      if (d !== get().doc) continue
      if (s.do === 'show_frame') quietly(() => next)
      else edit(() => next, join)
      notes.push(...said)
      return
    }
  }
  const all = async () => {
    for (const s of steps) {
      if (a.show) await showStep(s, plan, () => does(s))
      else await does(s)
      done++
    }
  }
  let failed = ''
  try {
    if (a.show) await showing(a.speed, plan!, all, fitWindows)
    else await all()
  } catch (e) {
    const s = steps[done]
    if (e instanceof Stopped) failed = `The user stopped it at step ${done + 1} of ${steps.length} (${brief(s)}). What was done stays. Ask them before you go on.`
    else failed = `Step ${done + 1} of ${steps.length} (${s ? brief(s) : ''}) failed: ${e instanceof Error ? e.message : e}${done ? ` The ${done} before it are done and stay.` : ' Nothing was changed.'}`
  }
  if (neat && done && get().doc !== before && !get().running) edit(cleanUp, join)
  if (get().doc !== before && !a.show && neat && inApp) await fitWindows()
  else if (get().doc !== before && !a.show) requestAnimationFrame(() => dispatchEvent(new CustomEvent('klab-zoom', { detail: 0 })))
  await checkNow()
  const wrong = problems(get().doc, get().problems)
  const said = lines({ ...(failed ? { failed } : { done: `${done} steps` }), ...(notes.length ? { made: notes } : {}), problems: wrong, ...(!wrong.length && !failed ? { note: 'The program can run.' } : {}) })
  if (failed) throw new Error(said)
  return said
}

export async function teach(l: Lesson, speed = 1, a: Args = {}): Promise<string> {
  try {
    mayGo(a)
    await load({ ...empty, name: l.name.replace(/^.*?: /, '') }, null)
    return await change({ steps: structuredClone(l.steps), show: true, speed })
  } catch (e) {
    if (!a.asked) set({ message: String(e instanceof Error ? e.message : e).replace(/ Save it with save_program.*/, ' Save it first, or start a new program.') })
    throw e
  }
}

const named = <T extends { name: string }>(list: T[], name: unknown, what: string): T => {
  const w = String(name).toLowerCase(), hit = list.find((x) => x.name.toLowerCase() === w) ?? list.filter((x) => w.split(/\s+/).every((q) => x.name.toLowerCase().includes(q)))[0]
  if (!hit) throw new Error(`There is no ${what} “${name}”.`)
  return hit
}
const invoke = async <T>(cmd: string, args: Args) => (await import('@tauri-apps/api/core')).invoke<T>(cmd, args)

const tools: Record<string, (a: Args) => Promise<any> | any> = {
  find_blocks: find,
  get_program: program,
  list_examples: () => groups.map((g) => `${g}: ${examples.filter((x) => groupOf(x.name) === g).map((x) => x.name).join(', ')}`).join('\n'),
  async new_program(a) {
    mayGo(a)
    await load({ ...empty, ...(a.name ? { name: String(a.name) } : {}) }, null)
    return 'A new, empty program is open.'
  },
  async open_program(a) {
    mayGo(a)
    if (a.example) await load(E.read(named(examples, a.example, 'example').text), null)
    else if (!a.path) throw new Error('Give “example” or “path”.')
    else if (!inApp) throw new Error('Files can only be opened in the app.')
    else if (isVI(a.path)) {
      const f = await readVI({ path: a.path })
      await load({ ...E.read(f.text), name: f.name }, null)
      if (f.notes?.length) return { notes: f.notes, program: await program() }
    } else await load({ ...E.read(await invoke<string>('read_program', { path: a.path })), name: String(a.path).split(/[\\/]/).at(-1)!.replace(/\.(vicraft|klab)$/i, '') }, a.path)
    return program()
  },
  async save_program(a) {
    if (!inApp) throw new Error('Files can only be saved in the app.')
    const path = a.path ?? get().path
    if (!path) throw new Error('It was never saved: give “path”, a full path that ends in .vicraft.')
    const doc = get().doc
    if (isVI(path)) {
      const r = await call<{ notes: string[] }>('write_vi', { path, program: JSON.parse(E.write(doc)), fresh: !a.replace })
      return { saved: path, notes: ['For LabVIEW 2021 or later. The program itself is not saved by this: save it as .vicraft too.', ...r.notes] }
    }
    await invoke('write_program', { path, text: E.write({ ...doc, name: String(path).split(/[\\/]/).at(-1)!.replace(/\.(vicraft|klab)$/i, '') }), fresh: path !== get().path && !a.replace })
    saved(doc, path)
    return `Saved as ${path}.`
  },
  edit_program: change,
  async run_program(a) {
    await start(a)
    await ends(Math.max(0, Math.min(60000, a.wait_ms ?? 3000)))
    return lines(await read())
  },
  async stop_program() {
    if (!get().running) return 'Nothing is running.'
    await abort()
    await ends(5000)
    return lines(await read())
  },
  async set_control(a) {
    const was = get().running
    await use(String(a.id), a.value)
    await wait(120)
    return was ? lines(await read()) : 'Set. It counts when the program runs.'
  },
  read_values: async (a) => lines(await read(a.ids)),
  async look(a) {
    const panel = a.window === 'panel'
    if (inApp) {
      const png = await invoke<string | null>('picture', { window: panel ? 'panel' : 'main' })
      if (png) return { png }
    }
    return { png: panel ? await askPanel({ what: 'look' }) : await snapshot() }
  },
  async undo(a) {
    if (get().running) throw new Error('A program is running. Stop it first with stop_program.')
    let n = 0
    for (; n < Math.max(1, a.times ?? 1) && get().past.length; n++) undo()
    return n ? `Took back ${n} change${n > 1 ? 's' : ''}.` : 'There is nothing to take back.'
  },
  show_lesson(a) {
    if (!a.lesson) return lessons.map((l) => `${l.name}. ${l.about}`).join('\n')
    return teach(named(lessons, a.lesson, 'lesson'), a.speed, { ...a, asked: true })
  },
  end_show: () => stopShow(),
}
/** These may come in while something else is done. */
const anytime = ['end_show', 'stop_program', 'read_values', 'set_control', 'look', 'find_blocks', 'list_examples']

/** Listens for what an AI asks, as long as the window is there. */
export async function startMcp() {
  const page = `${Date.now()}.${Math.random()}`
  let line: Promise<unknown> = Promise.resolve()
  for (;;) {
    try {
      const q = await call<{ id: number; tool: string; args: Args } | null>('mcp_next', { page })
      if (!q) continue
      const go = async () => {
        let a: object
        try {
          const f = Object.hasOwn(tools, q.tool) && tools[q.tool]
          if (!f) throw new Error(`VIcraft has no tool “${q.tool}”.`)
          // It works in what the user can see.
          if (!['guide', 'find_blocks', 'list_examples', 'get_program', 'open_program', 'new_program', 'show_lesson'].includes(q.tool)) await openEmpty()
          a = { ok: (await f(q.args ?? {})) ?? 'Done.' }
        } catch (e) {
          a = { error: String(e instanceof Error ? e.message : e) }
        }
        await call('mcp_answer', { id: q.id, ...a }).catch(() => {})
      }
      if (anytime.includes(q.tool)) void go()
      else line = line.then(go)
    } catch {
      await wait(3000)
    }
  }
}

// In the panel's window: what the diagram's asks for.
if (role === 'panel') addEventListener('klab-ask', async (e) => {
  const m = (e as CustomEvent).detail
  if (m.what === 'hide') { stopShow(true); return hide() }
  try {
    const ok = m.what === 'look' ? await snapshot() : await onPanel(m, m.what === 'use' ? () => void use(m.id, m.value) : undefined)
    void send({ t: 'told', n: m.n, ok: ok ?? true })
  } catch (e) {
    void send({ t: 'told', n: m.n, error: String(e instanceof Error ? e.message : e) })
  }
})

/** How to give VIcraft to an AI, for the user. */
export async function copyCommand() {
  const command = await call<string>('mcp_command').catch(() => 'vicraft --mcp')
  set({ message: `To let an AI work in VIcraft, add it as an MCP server with this command: ${command}   In Claude Code, type this in a terminal: claude mcp add --scope user vicraft -- ${command}` })
}
