// Makes an application of a program: a window with its front panel.
import { useState } from 'react'
import { call, inWindow, pickPath } from './api'
import type { Card } from './Player'
import { themes } from './theme'

export interface Build extends Card { to: string }
export const plain = (name: string, theme: string): Build => ({ name: name.replace(/[/\\:*?"<>|]/g, ' ').trim() || 'My application', version: '1.0.0', theme, run: true, bar: true, quit: false, to: '~/Documents/VIcraft/Applications' })

/** Gives the path it was built at, or null if one was there that must stay. */
export async function build(b: Build, program: string): Promise<string | null> {
  const { to, ...app } = b, go = (replace: boolean) => call<{ path?: string; there?: string }>('build_app', { app, program, to, replace })
  const r = await go(false)
  if (!r.there) return r.path!
  const again = inWindow ? await (await import('@tauri-apps/api/core')).invoke<boolean>('sure', { title: `Replace “${b.name}”?`, text: 'An application of this name was built here before.', yes: 'Replace' }) : confirm(`Replace “${b.name}”?`)
  return again ? (await go(true)).path! : null
}
export const reveal = (path: string) => call('project_reveal', { path })

export function BuildForm({ start, program, keep, close }: { start: Build; /** The program's text, at the moment it is built. */ program: () => Promise<string>; /** It was changed. */ keep?: (b: Build) => void; close: () => void }) {
  const [b, setB] = useState(start), [busy, setBusy] = useState(false), [done, setDone] = useState<string | null>(null), [error, setError] = useState('')
  const put = (p: Partial<Build>) => { const n = { ...b, ...p }; setB(n); setDone(null); setError(''); keep?.(n) }
  const go = async () => {
    setBusy(true); setDone(null); setError('')
    try { setDone(await build(b, await program())) } catch (e) { setError(e instanceof Error ? e.message : String(e)) }
    setBusy(false)
  }
  const tick = (k: 'run' | 'bar' | 'quit', text: string) => <label className="tick"><input type="checkbox" checked={b[k]} onChange={(e) => put({ [k]: e.target.checked })} />{text}</label>
  return (
    <div className="veil" onPointerDown={(e) => e.stopPropagation()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape' && !busy) close() }}>
      <section className="ask build" role="dialog" aria-modal="true" aria-label="Build an application">
        <h4>Build an application</h4>
        <label>Name<input autoFocus value={b.name} maxLength={100} onChange={(e) => put({ name: e.target.value })} /></label>
        <div className="two"><label>Version<input value={b.version} onChange={(e) => put({ version: e.target.value })} /></label>
          <label>Theme<select value={b.theme} onChange={(e) => put({ theme: e.target.value })}>{themes.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select></label></div>
        <label>Folder<span><input value={b.to} onChange={(e) => put({ to: e.target.value })} />{inWindow && <button onClick={async () => { const p = await pickPath(true); if (p) put({ to: p }) }}>Choose…</button>}</span></label>
        {tick('run', 'The program starts when the application is opened')}{tick('bar', 'A bar with Start, Pause and Stop')}{tick('quit', 'The application closes when the program ends')}
        <small>It works without VIcraft, on this kind of computer. It shows the front panel only, and keeps the theme.</small>
        {error && <p className="bad" role="alert">{error}</p>}
        {done && <p className="good" role="status">Built: {done}</p>}
        <footer>{done && <button onClick={() => void reveal(done).catch((e) => setError(String(e)))}>Show in its folder</button>}<button disabled={busy} onClick={close}>{done ? 'Done' : 'Cancel'}</button><button className="main" disabled={busy} onClick={go}>{busy ? 'Building…' : done ? 'Build again' : 'Build'}</button></footer>
      </section>
    </div>
  )
}
