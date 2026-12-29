// The project's window: a tree of its programs, data, what they depend on, and
// the applications to build, as LabVIEW's Project Explorer. Every change is
// saved at once.
import { Connect } from './Connect'
import { onDrop } from './dropLink'
import { type ReactNode, useEffect, useMemo, useRef, useState } from 'react'
import { type Build, BuildForm, plain, reveal } from './BuildForm'
import { call, choose, inWindow, readFile } from './api'
import { openMenu } from './Diagram'
import { write } from './edit'
import { inApp, onMenu, title } from './link'
import { MenuView } from './Menu'
import { type Look, type Project, add, far, beside, isLabview, isProgram, lookAt, nameOf, openedProject, saveLabview, writeProject } from './projects'
import { type Reply, hearStart, remember, wish } from './startLink'
import { hearSubs } from './subLink'
import { type MenuItem, empty, set } from './store'
import { keptTheme, wear } from './theme'

const first = new URLSearchParams(location.search).get('project') ?? ''
const ends = ['vicraft', 'klab', 'vi', 'csv', 'txt', 'tsv', 'dat', 'vms', 'vamas', 'tdms', 'ini', 'json', 'wav', 'bin', 'md', 'pdf']
const icons: Record<string, ReactNode> = {
  project: <path d="M3 6h7l2 3h13v16H3z M8 13h12M8 17h12M8 21h7" />, folder: <path d="M3 7h8l2 3h12v14H3z" />, program: <path d="M4 5h20v18H4zM4 9h20M8 17c2-5 3-5 5 0s3 5 5 0" />,
  data: <path d="M6 3h11l5 5v17H6zM17 3v5h5M10 13h8M10 17h8M10 21h5" />, part: <path d="M5 5h18v18H5zM1 10h4M1 18h4M23 14h4" />, build: <path d="M5 9l9-5 9 5v10l-9 5-9-5zM5 9l9 5 9-5M14 14v10" />, link: <path d="M4 14h13M12 8l6 6-6 6M23 5v18" />,
}
const Icon = ({ of }: { of: string }) => <svg className={`kind ${of}`} viewBox="0 0 28 28" aria-hidden="true">{icons[of]}</svg>
const said = (e: unknown) => (e instanceof Error ? e.message : String(e))

export function ProjectWindow() {
  const [file, setFile] = useState(first), [p, setP] = useState<Project | null>(null), [looks, setLooks] = useState<Map<string, Look>>(new Map())
  const [connecting, setConnecting] = useState(false)
  const [shut, setShut] = useState<Set<string>>(new Set()), [chosen, setChosen] = useState(''), [error, setError] = useState(''), [notes, setNotes] = useState<string[]>([])
  const [asking, setAsking] = useState<{ text: string; value: string; give: (v: string) => void } | null>(null), [building, setBuilding] = useState<number | null>(null)
  const change = (f: (p: Project) => Project) => {
    if (!p) return
    const now = f(latest.current ?? p)
    latest.current = now
    setP(now)
    // LabVIEW's project stays as it is: from the first change on it is one of VIcraft's, beside it.
    saving.current = saving.current.then(async () => {
      if (isLabview(at.current)) {
        at.current = await beside(at.current)
        setNotes([`Saved as a VIcraft project: ${nameOf(at.current)}. The LabVIEW project stays as it was.`])
        remember(at.current, now.name)
        setFile(at.current)
      }
      await writeProject(at.current, now)
    }).catch((e) => setError(said(e)))
  }
  const latest = useRef<Project | null>(null), at = useRef(file), saving = useRef<Promise<unknown>>(Promise.resolve())
  const look = async (q = p) => { if (q) setLooks(new Map((await lookAt(q.items.map((i) => far(file, i.path)))).map((l) => [l.path, l]))) }
  useEffect(() => {
    wear(keptTheme())
    addEventListener('keydown', (e) => { if (e.key === 'Escape') set({ menu: null }) })
    if (inApp) void import('@tauri-apps/api/webviewWindow').then((a) => a.getCurrentWebviewWindow().listen<string>('project', (e) => setFile(e.payload)))
    void hearSubs((m) => { if (m.t === 'theme') wear(m.id) })
    // What the program's window could not do for this one.
    void hearStart<Reply>((m) => { if (m.t === 'error') setError(m.text) })
    void onDrop((path) => void wish({ do: 'file', path }))
    void onMenu((name) => { if (name === 'mcp') setConnecting(true); else if (['new', 'open', 'start', 'news', 'quit', 'project-new', 'project-open'].includes(name)) void wish({ do: 'act', name }) })
  }, [])
  useEffect(() => {
    // Its own new name beside LabVIEW's: it is open already.
    if (!file || (latest.current && at.current === file)) return
    at.current = file; latest.current = null
    setP(null); setError(''); setNotes([])
    openedProject(file).then(({ project: q, notes }) => { latest.current = q; setP(q); setNotes(notes); remember(file, q.name); void title(`${q.name} – Project`) }, (e) => setError(said(e)))
  }, [file])
  // Files come, go and change behind its back.
  const kept = p && JSON.stringify(p.items)
  useEffect(() => {
    if (!p) return
    const again = () => void look().catch((e) => setError(said(e)))
    again()
    addEventListener('focus', again)
    return () => removeEventListener('focus', again)
  }, [kept, file])

  const items = useMemo(() => (p?.items ?? []).map((i) => { const path = far(file, i.path); return { ...i, path, kept: i.path, name: nameOf(path), look: looks.get(path) } }).sort((a, b) => +isProgram(b.path) - +isProgram(a.path) || a.name.localeCompare(b.name)), [p, looks, file])
  if (!p) return <div className="project"><p className="oops" role="alert">{error || 'Opening…'}</p></div>
  const have = new Set(items.map((i) => i.path)), wants = [...new Set(items.flatMap((i) => i.look?.files ?? []))].filter((f) => !have.has(f))
  const parts = [...new Set(items.flatMap((i) => i.look?.subs ?? []))].sort()
  const home = file.replace(/[^\\/]*$/, '')
  const toggle = (key: string) => setShut((s) => { const n = new Set(s); if (!n.delete(key)) n.add(key); return n })
  const open = (path: string) => { setError(''); isProgram(path) || /\.(csv|txt|tsv|dat|vms|vamas)$/i.test(path) ? void wish({ do: 'file', path }) : void reveal(path).catch((e) => setError(said(e))) }
  const put = (paths: string[], into?: string) => change((q) => add(q, file, paths, into))

  const addFile = async (into?: string) => { const path = await choose('open', undefined, [{ name: 'Programs and data', extensions: ends }]); if (path) put([path], into) }
  const addFolder = async () => {
    const path = await choose('folder')
    if (!path) return
    const found = await call<string[]>('project_folder', { path })
    if (!found.length) return setError(`There are no programs or data in ${path}.`)
    const name = nameOf(path)
    change((q) => ({ ...add(q, file, found, name), folders: [...new Set([...q.folders, name])] }))
  }
  const newProgram = (into?: string) => setAsking({ text: 'Name of the new program', value: 'Untitled', give: async (name) => {
    const path = `${home}${name.replace(/\.vicraft$/i, '').replace(/[/\\:*?"<>|]/g, ' ').trim() || 'Untitled'}.vicraft`
    await call('project_new', { path, text: write({ ...empty, name: nameOf(path).replace(/\.vicraft$/, '') }) })
    put([path], into)
    open(path)
  } })
  const newFolder = () => setAsking({ text: 'Name of the folder in the project', value: 'New folder', give: (name) => change((q) => ({ ...q, folders: [...new Set([...q.folders, name])] })) })
  const newBuild = (path?: string) => {
    const of = path ?? items.find((i) => isProgram(i.path))?.path
    if (!of) return setError('Put a program into the project first.')
    change((q) => ({ ...q, builds: [...q.builds, { ...plain(nameOf(of).replace(/\.\w+$/, ''), keptTheme()), to: `${home}Applications`, program: add({ ...q, items: [] }, file, [of]).items[0].path }] }))
    setBuilding(p.builds.length)
  }
  const guard = (f: () => unknown) => () => { setError(''); void (async () => f())().catch((e) => setError(said(e))) }

  const forLabview = async () => {
    let path = await choose('save', `${p.name}.lvproj`, [{ name: 'LabVIEW project', extensions: ['lvproj'] }])
    if (!path) return
    if (!/\.lvproj$/i.test(path)) path += '.lvproj'
    const r = await saveLabview(file, p, path)
    setNotes([`Saved ${nameOf(path)}, with its programs as VIs beside it.`, ...r.notes])
  }

  const topMenu = (into?: string): (MenuItem | null)[] => [{ text: 'New program…', do: () => newProgram(into) }, { text: 'Add a file…', do: guard(() => addFile(into)), off: !inWindow }, ...(into ? [] : [{ text: 'Add all of a folder…', do: guard(addFolder), off: !inWindow }, { text: 'New folder in the project…', do: newFolder }])]
  const itemMenu = (i: (typeof items)[number]): (MenuItem | null)[] => [
    { text: 'Open', do: () => open(i.path), off: i.look && !i.look.there }, { text: 'Show in its folder', do: guard(() => reveal(i.path)) },
    ...(isProgram(i.path) ? [{ text: 'Build an application…', do: () => newBuild(i.path) }] : []), null,
    { text: 'Put into folder', sub: () => [{ text: 'None: at the top', ticked: !i.in, do: () => change((q) => ({ ...q, items: q.items.map((x) => (x.path === i.kept ? { path: x.path } : x)) })) }, ...p.folders.map((f) => ({ text: f, ticked: i.in === f, do: () => change((q) => ({ ...q, items: q.items.map((x) => (x.path === i.kept ? { path: x.path, in: f } : x)) })) }))] },
    { text: 'Take out of the project', do: () => change((q) => ({ ...q, items: q.items.filter((x) => x.path !== i.kept) })) },
  ]
  const t: Tree = { chosen, setChosen, shut, toggle }
  const file_ = (i: (typeof items)[number], deep: number) => <Row t={t} key={i.path} id={i.path} deep={deep} icon={isProgram(i.path) ? 'program' : 'data'} name={i.name} bad={i.look && !i.look.there} note={i.look && !i.look.there ? 'not found' : undefined} act={() => open(i.path)} menu={() => itemMenu(i)} />
  const seen = (key: string) => !shut.has(key), now = building === null ? null : p.builds[building]
  return (
    <div className="project">
      <header className="plain">
        <button onClick={() => newProgram()}>New program</button><button onClick={guard(() => addFile())} disabled={!inWindow}>Add a file</button><button onClick={guard(addFolder)} disabled={!inWindow}>Add a folder</button><button onClick={guard(() => newBuild())}>New application</button>
      </header>
      {error && <div className="oops" role="alert"><span>{error}</span><button onClick={() => setError('')}>Close</button></div>}
      {notes.length > 0 && <div className="heard" role="status"><ul>{notes.map((n, k) => <li key={k}>{n}</li>)}</ul><button onClick={() => setNotes([])}>Close</button></div>}
      <div className="tree" role="tree" aria-label="Project" onContextMenu={(e) => openMenu(e, topMenu())}>
        <Row t={t} id="top" deep={0} icon="project" name={`Project: ${p.name}`} more menu={() => [...topMenu(), null, { text: 'Rename the project…', do: () => setAsking({ text: 'Name of the project', value: p.name, give: (name) => { change((q) => ({ ...q, name })); void title(`${name} – Project`); remember(file, name) } }) }, { text: 'Save a copy as LabVIEW project…', do: guard(forLabview), off: !inWindow }, { text: 'Show in its folder', do: guard(() => reveal(file)) }]} />
        {seen('top') && <>
          {p.folders.map((f) => [<Row t={t} key={`in:${f}`} id={`in:${f}`} deep={1} icon="folder" name={f} more menu={() => [...topMenu(f), null,
            { text: 'Rename…', do: () => setAsking({ text: 'Name of the folder', value: f, give: (name) => change((q) => ({ ...q, folders: [...new Set(q.folders.map((x) => (x === f ? name : x)))], items: q.items.map((x) => (x.in === f ? { ...x, in: name } : x)) })) }) },
            { text: 'Take the folder out, keep what is in it', do: () => change((q) => ({ ...q, folders: q.folders.filter((x) => x !== f), items: q.items.map((x) => (x.in === f ? { path: x.path } : x)) })) }]} />,
            seen(`in:${f}`) && items.filter((i) => i.in === f).map((i) => file_(i, 2))])}
          {items.filter((i) => !i.in).map((i) => file_(i, 1))}
          <Row t={t} id="needs" deep={1} icon="link" name="Dependencies" more note={parts.length + wants.length ? String(parts.length + wants.length) : 'none'} />
          {seen('needs') && <>
            {parts.map((s) => <Row t={t} key={`sub:${s}`} id={`sub:${s}`} deep={2} icon="part" name={s} note={`sub-VI in ${items.filter((i) => i.look?.subs.includes(s)).map((i) => i.name).join(', ')}`} />)}
            {wants.map((f) => <Row t={t} key={`want:${f}`} id={`want:${f}`} deep={2} icon="data" name={nameOf(f)} note="named by a program" act={() => put([f])} menu={() => [{ text: 'Put into the project', do: () => put([f]) }, { text: 'Show in its folder', do: guard(() => reveal(f)) }]} />)}
          </>}
          <Row t={t} id="builds" deep={1} icon="build" name="Applications to build" more note={p.builds.length ? undefined : 'none'} menu={() => [{ text: 'New application…', do: () => newBuild() }]} />
          {seen('builds') && p.builds.map((b, k) => <Row t={t} key={k} id={`build:${k}`} deep={2} icon="build" name={b.name} note={`${b.version} · ${nameOf(b.program)}`} act={() => setBuilding(k)} menu={() => [{ text: 'Build…', do: () => setBuilding(k) },
            { text: 'Program', note: nameOf(b.program), sub: () => items.filter((i) => isProgram(i.path)).map((i) => ({ text: i.name, ticked: i.kept === b.program, do: () => change((q) => ({ ...q, builds: q.builds.map((x, j) => (j === k ? { ...x, program: i.kept } : x)) })) })) },
            { text: 'Take out of the project', do: () => change((q) => ({ ...q, builds: q.builds.filter((_, j) => j !== k) })) }]} />)}
        </>}
      </div>
      {asking && <Name {...asking} close={() => setAsking(null)} failed={(e) => setError(said(e))} />}
      {connecting && <Connect close={() => setConnecting(false)} />}
      {now && <BuildForm key={building} start={now} close={() => setBuilding(null)} keep={(b: Build) => change((q) => ({ ...q, builds: q.builds.map((x, j) => (j === building ? { ...x, ...b } : x)) }))} program={async () => (await readFile(far(file, now.program))).text} />}
      <MenuView />
    </div>
  )
}

function Name({ text, value, give, close, failed }: { text: string; value: string; give: (v: string) => unknown; close: () => void; failed: (e: unknown) => void }) {
  const [v, setV] = useState(value), ok = () => { if (!v.trim()) return; close(); void (async () => give(v.trim()))().catch(failed) }
  return (
    <div className="veil" onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') close(); if (e.key === 'Enter' && (e.target as Element).matches('input')) ok() }}>
      <section className="ask" role="dialog" aria-modal="true" aria-label={text}><p>{text}</p><input autoFocus value={v} aria-label={text} onFocus={(e) => e.target.select()} onChange={(e) => setV(e.target.value)} /><footer><button onClick={close}>Cancel</button><button className="main" onClick={ok}>OK</button></footer></section>
    </div>
  )
}

interface Tree { chosen: string; setChosen: (id: string) => void; shut: Set<string>; toggle: (id: string) => void }
function Row({ t: { chosen, setChosen, shut, toggle }, id, deep, icon, name, note, bad, more, act, menu }: { t: Tree; id: string; deep: number; icon: string; name: string; note?: string; bad?: boolean; more?: boolean; act?: () => void; menu?: () => (MenuItem | null)[] }) {
  return (
    <div className={`line ${chosen === id ? 'chosen' : ''} ${bad ? 'bad' : ''}`} role="treeitem" aria-level={deep + 1} aria-expanded={more ? !shut.has(id) : undefined} aria-selected={chosen === id} tabIndex={0} style={{ paddingLeft: 8 + deep * 20 }}
      onClick={() => setChosen(id)} onDoubleClick={() => (act ?? (() => more && toggle(id)))()} onContextMenu={(e) => { setChosen(id); menu ? openMenu(e, menu()) : e.preventDefault() }}
      onKeyDown={(e) => { if (e.key === 'Enter') (act ?? (() => toggle(id)))(); if (more && (e.key === 'ArrowRight') === shut.has(id) && e.key.startsWith('Arrow') && /Left|Right/.test(e.key)) toggle(id); const to = e.key === 'ArrowDown' ? e.currentTarget.nextElementSibling : e.key === 'ArrowUp' ? e.currentTarget.previousElementSibling : null; if (to) { e.preventDefault(); (to as HTMLElement).focus(); (to as HTMLElement).click() } }}>
      <button className="twist" tabIndex={-1} aria-hidden="true" style={{ visibility: more ? 'visible' : 'hidden' }} onClick={(e) => { e.stopPropagation(); toggle(id) }}>{shut.has(id) ? '▸' : '▾'}</button><Icon of={icon} /><span>{name}</span>{note && <small>{note}</small>}
    </div>
  )
}
