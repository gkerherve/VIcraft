// The start-up image, and Getting Started with What's New.
import { Connect } from './Connect'
import { onDrop } from './dropLink'
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { pickProgram } from './api'
import { examples, groupOf, groups } from './examples'
import { lessons } from './lessons'
import { inApp, onMenu, product } from './link'
import { news } from './news'
import { type Reply, forget, hearStart, ofExample, recents, seeNews, seenNews, startWindow, want, wanted, wish } from './startLink'
import { keptTheme, wear } from './theme'

const version = product.replace('VIcraft', '').trim()

/** A small diagram whose wires carry something, and its graph. */
function Art() {
  const wave = Array.from({ length: 97 }, (_, k) => `${k ? 'L' : 'M'}${372 + k * 2} ${(150 - 46 * Math.exp(-k / 60) * Math.sin(k / 6.5)).toFixed(1)}`).join('')
  const block = (x: number, y: number, inside: ReactNode) => <g transform={`translate(${x} ${y})`}><rect width="46" height="46" rx="6" className="block" />{inside}</g>
  return (
    <svg className="scene" viewBox="0 0 600 340" preserveAspectRatio="xMaxYMid slice" aria-hidden="true">
      <defs><pattern id="dots" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="1" /></pattern></defs>
      <rect width="600" height="340" fill="url(#dots)" className="dots" />
      <path className="wire a" d="M196 106H232V150H268M314 150H352" /><path className="wire b" d="M196 214H232V166H268" /><path className="wire c" d="M291 173V262H420" />
      <path className="flow" d="M196 106H232V150H268M314 150H352" /><path className="flow" d="M196 214H232V166H268" /><path className="flow" d="M291 173V262H420" />
      {block(150, 83, <path className="sign" d="M9 23C14 8 19 8 23 23S32 38 37 23" />)}
      {block(150, 191, <><circle className="sign" cx="23" cy="24" r="12" /><path className="sign" d="M23 24L30 15" /></>)}
      {block(268, 127, <path className="sign" d="M14 14L32 32M32 14L14 32" />)}
      <rect x="352" y="84" width="224" height="132" rx="8" className="screen" /><path className="lines" d="M364 117H564M364 150H564M364 183H564M414 94V206M464 94V206M514 94V206" /><path className="wave" d={wave} pathLength="1" />
      <circle cx="434" cy="262" r="13" className="lamp" />
    </svg>
  )
}
const Mark = () => <img src="/icon.svg" alt="" draggable={false} />

export function Splash() {
  // Once: after its time, or with a click.
  const begun = useRef(false), begin = () => { if (!begun.current) { begun.current = true; void wish({ do: 'begin' }) } }
  useEffect(() => {
    // Its window has the picture's colour, so nothing white flashes. Not in an
    // animation frame: a Mac has none for a window that does not show yet.
    let t = 0, gone = false
    void startWindow('splash').catch(() => {}).then(() => { if (!gone) t = window.setTimeout(begin, 2200) })
    return () => { gone = true; clearTimeout(t) }
  }, [])
  return <div className="splash" onClick={begin} role="img" aria-label={`${product} is starting`}><Art /><div className="words"><Mark /><h1>VIcraft</h1><p>Programs drawn with wires</p></div><footer><i /><span>Version {version}</span></footer></div>
}

const match = (text: string, q: string) => q.toLowerCase().split(/\s+/).every((w) => text.toLowerCase().includes(w))

export function Start() {
  const [q, setQ] = useState(''), [files, setFiles] = useState(recents), [error, setError] = useState(''), [show, setShow] = useState(wanted)
  const [connecting, setConnecting] = useState(false)
  const [seen] = useState(seenNews), newsAt = useRef<HTMLElement>(null)
  const go = (m: Parameters<typeof wish>[0]) => { setError(''); void wish(m) }
  const act = (name: string) => go({ do: 'act', name })
  const open = async () => { const path = await pickProgram(); if (path) go({ do: 'file', path }) }
  useEffect(() => {
    document.title = 'Getting Started'
    void onDrop((path) => go({ do: 'file', path }))
    seeNews()
    void onMenu((name) => { if (name === 'open') void open(); else if (name === 'news') newsAt.current?.scrollTo({ top: 0 }); else if (name !== 'start') act(name) })
    void hearStart<Reply>((m) => {
      setFiles(recents()); setShow(wanted()); wear(keptTheme())
      if (m.t === 'error') setError(m.text)
      else { setError(''); if (m.news) newsAt.current?.scrollTo({ top: 0 }) }
    })
  }, [])
  const list = useMemo(() => [
    { name: 'Show me how', items: lessons.map((l) => ({ kind: 'lesson' as const, name: l.name })) },
    ...groups.map((g) => ({ name: g, items: examples.filter((x) => groupOf(x.name) === g).map((x) => ({ kind: 'example' as const, name: x.name })) })),
  ].map((g) => ({ ...g, items: g.items.filter((i) => match(`${g.name} ${i.name}`, q)) })).filter((g) => g.items.length), [q])
  return (
    <div className="start">
      <div className="band"><Art /><Mark /><h1>VIcraft</h1><small>Version {version}</small></div>
      {error && <div className="oops" role="alert"><span>{error}</span><button onClick={() => setError('')}>Close</button></div>}
      <div className="cols">
        <section aria-labelledby="s-new">
          <button className="big" onClick={() => act('new')}><svg viewBox="0 0 32 32"><path d="M8 3H19L25 9V29H8zM19 3V9H25M16.500 14V24M11.500 19H21.500" /></svg><span><b id="s-new">New program</b>An empty front panel and diagram</span></button>
          <h2>Examples</h2>
          <input type="search" placeholder="Find an example" aria-label="Find an example" value={q} onChange={(e) => setQ(e.target.value)} />
          <div className="scroll">{list.map((g) => <details key={g.name} open={!!q || undefined}><summary>{g.name}<em>{g.items.length}</em></summary>{g.items.map((i) => <button key={i.name} className="row" onClick={() => go({ do: i.kind, name: i.name })}>{i.name}</button>)}</details>)}{!list.length && <p className="none">No example has that name.</p>}</div>
        </section>
        <section aria-labelledby="s-open">
          <button className="big" onClick={open} disabled={!inApp}><svg viewBox="0 0 32 32"><path d="M3 26V7H12L15 10H26V14M3 26L8 14H30L25 26z" /></svg><span><b id="s-open">Open a program</b>VIcraft, LabVIEW (.vi), a project, CSV or VAMAS</span></button>
          <div className="pair"><button onClick={() => act('project-new')}>New project</button><button onClick={() => act('project-open')}>Open a project</button></div>
          <h2>Recent programs and projects</h2>
          <div className="scroll">{files.map((f) => <div className="file" key={f.path}><button className="row" title={f.path.startsWith(ofExample) ? undefined : f.path} onClick={() => go({ do: 'file', path: f.path })}><b>{f.name}</b><small>{f.path.startsWith(ofExample) ? 'Example' : f.path.replace(/[\\/][^\\/]*$/, '')}</small></button><button className="x" aria-label={`Take ${f.name} off this list`} title="Take off this list" onClick={() => { forget(f.path); setFiles(recents()) }}>✕</button></div>)}{!files.length && <p className="none">What you open and save will be here.</p>}</div>
        </section>
        <section className="news" ref={newsAt} aria-labelledby="s-news">
          <h2 id="s-news">What’s new</h2>
          {news.map((n) => <article key={n.version} className={n === news[0] ? 'first' : ''}><h3>{n.title}</h3><small>Version {n.version}{seen > 0 && n.version > seen && <i>new</i>}</small><ul>{n.points.map((p) => <li key={p}>{p}</li>)}</ul></article>)}
        </section>
      </div>
      <footer><label><input type="checkbox" checked={show} onChange={(e) => { want(e.target.checked); setShow(e.target.checked) }} /> Show this window when VIcraft starts</label><button onClick={() => setConnecting(true)}>Connect an AI…</button></footer>
      {connecting && <Connect close={() => setConnecting(false)} />}
    </div>
  )
}
