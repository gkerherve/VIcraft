// Along the bottom of both windows: whether it runs, for how long, how fast
// its loops turn, and how hard the engine works.
import { useEffect, useState } from 'react'
import { Icon } from './icons'
import { role, subKey } from './link'
import { examples, groupOf, groups } from './examples'
import { lessons } from './lessons'
import { teach } from './mcp'
import { type Doc, type Node, type Part, spec } from './model'
import { type Pause, getLive, open, set, chooseTheme, use, useLive } from './store'
import { openMenu } from './Diagram'
import { themeOf, themes } from './theme'
import { tools } from './Tools'

const short = (v: number) => (v >= 1e6 ? `${(v / 1e6).toFixed(1)} M` : v >= 1e4 ? `${Math.round(v / 1e3)} k` : v >= 10 ? String(Math.round(v)) : v.toFixed(1))
const clock = (s: number) => {
  const two = (v: number) => String(Math.floor(v)).padStart(2, '0')
  return s < 60 ? `${s.toFixed(1)} s` : s < 3600 ? `${two(s / 60)}:${two(s % 60)}` : `${Math.floor(s / 3600)}:${two((s / 60) % 60)}:${two(s % 60)}`
}

/** Twice a second: what has been done since the last look. */
function useWork(running: boolean) {
  const [work, setWork] = useState<{ load?: number; turns: number } | null>(null)
  useEffect(() => {
    if (!running) return setWork(null)
    let was = getLive()
    const t = setInterval(() => {
      const now = getLive(), by = (now.time ?? 0) - (was.time ?? 0)
      if (by > 0.05) {
        const turns = Math.max(0, ...Object.entries(now.loops).map(([id, n]) => (n - (was.loops[id] ?? 0)) / by))
        setWork({ load: now.cpu != null && was.cpu != null ? ((now.cpu - was.cpu) / by) * 100 : undefined, turns })
      }
      was = now
    }, 500)
    return () => clearInterval(t)
  }, [running])
  return work
}

const menu = (on: string) => themes.map((t) => ({ text: t.name, ticked: t.id === on, dot: t.dot, do: () => chooseTheme(t.id) }))

/** In which sub-VI it is paused, and before which block. */
export function whereAt(doc: Doc, deep?: string | null) {
  if (!deep) return ''
  const path = deep.split('/')
  let part: Part | undefined = doc
  const names: string[] = []
  for (const id of path.slice(0, -1)) {
    const n: Node | undefined = part?.nodes.find((q) => q.id === id)
    part = n && doc.subs?.[n.props.sub]
    if (!part) return ''
    names.push(part.name)
  }
  const n = part?.nodes.find((q) => q.id === path[path.length - 1])
  return `${names.length ? ` in ${names.join(' ▸ ')}` : ''}${n ? ` before ${n.label || n.ports?.title || spec(n.kind).title}` : ''}`
}
const whyPaused = (p?: Pause) => (!p ? 'a wire' : { gt: `above ${p.value}`, lt: `below ${p.value}`, eq: `equal to ${p.value}`, nan: 'not a number', true: 'TRUE', false: 'FALSE', has: `contains “${p.value}”`, error: 'an error' }[p.op])

export function StatusBar() {
  const running = use((s) => s.running), paused = use((s) => s.paused), wrong = use((s) => s.problems.length)
  const tool = use((s) => s.tool), chosen = use((s) => s.selected.size)
  const time = useLive((l) => l.time), work = useWork(running)
  const deep = useLive((l) => (l.paused ? l.deep : null)), because = useLive((l) => (l.paused ? l.because : null)), doc = use((s) => s.doc), pauses = use((s) => s.pauses)
  const load = work?.load, theme = themeOf(use((s) => s.theme))
  return (
    <footer className="status">
      {role === 'diagram' && !subKey && <select className="examples" value="" aria-label="Examples" data-tip="Examples|Ready-made programs to open, and lessons that show how it is done." onChange={(e) => { const l = lessons.find((x) => x.name === e.target.value); if (l) void teach(l); else open(examples.find((x) => x.name === e.target.value)!.text) }}><option value="" disabled>Examples</option>{groups.map((g) => <optgroup key={g} label={g}>{examples.filter((x) => groupOf(x.name) === g).map((x) => <option key={x.name}>{x.name}</option>)}</optgroup>)}<optgroup label="Show me how">{lessons.map((l) => <option key={l.name}>{l.name}</option>)}</optgroup></select>}
      <span className={`state ${paused ? 'paused' : running ? 'running' : ''}`} role="status"><i />{paused ? `Paused${whereAt(doc, deep)}${because ? `: ${whyPaused(pauses[because])}` : ''}` : running ? 'Running' : 'Stopped'}</span>
      {time !== undefined && time > 0 && <span className="time" data-tip={running ? 'Time since the start' : 'How long the last run took'}>{clock(time)}</span>}
      {running && !paused && work && work.turns > 0 && <span className="speed" data-tip="Loop speed|Turns a second of the fastest loop.">{short(work.turns)} turns/s</span>}
      {load !== undefined && <span className="load" data-tip="Work|How hard the program works the processor. 100 % is one core kept fully busy; loops that run side by side can go above it."><b><u style={{ width: `${Math.min(100, load)}%` }} className={load > 90 ? 'full' : ''} /></b>{Math.round(load)} %</span>}
      <i className="gap" />
      {chosen > 1 && <span>{chosen} selected</span>}
      {role === 'diagram' && tool !== 'auto' && <span>Tool: {tools.find((t) => t[0] === tool)![2]}</span>}
      {wrong > 0 ? <button onClick={() => set({ showProblems: true })}>{wrong} problem{wrong > 1 ? 's' : ''}</button> : !running && <span>Ready to run</span>}
      <button className="theme" aria-haspopup="menu" onClick={(e) => openMenu(e, menu(theme.id))} data-tip="Theme|Light, dark, 3D, night and others." aria-label={`Theme: ${theme.name}`}><Icon name={theme.dark ? 'moon' : 'sun'} />{theme.name}</button>
    </footer>
  )
}
