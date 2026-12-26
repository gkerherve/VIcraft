// An application built from a program: its front panel in one window, with the
// theme it was built with, and nothing to change it with.
import { useEffect } from 'react'
import { Ask } from './Ask'
import { read } from './edit'
import { inApp, onMenu, title } from './link'
import { PanelView, Shades } from './Panel'
import { RunBar, Tip } from './RunBar'
import { abort, get, load, pause, run, say, set, use } from './store'
import { wear } from './theme'
import { sizes } from './windowSize'

/** What the application is, as written when it was built (engine/src/project.rs). */
export interface Card { name: string; version: string; theme: string; run: boolean; bar: boolean; quit: boolean }
type Inside = Card & { program: object }

async function inside(): Promise<Inside> {
  if (inApp) return (await import('@tauri-apps/api/core')).invoke('card')
  // To look at it in a browser: ?player=<example>&theme=<theme>
  const q = new URLSearchParams(location.search), x = (await import('./examples')).examples.find((e) => e.name === q.get('player'))!
  return { name: x.name, version: '1.0.0', theme: q.get('theme') ?? 'light', run: true, bar: !q.has('bare'), quit: false, program: JSON.parse(x.text) }
}
const act = (name: string) => { if (name === 'run') void run(); else if (name === 'pause') void pause(); else if (name === 'abort') void abort() }
const card = inside()

export function Player() {
  const doc = use((s) => s.doc), message = use((s) => s.message), running = use((s) => s.running)
  useEffect(() => {
    let began = false, quits = false, stop = () => {}
    void (async () => {
      const c = await card
      wear(c.theme)
      set({ theme: c.theme })
      document.documentElement.classList.toggle('bare', !c.bar)
      await load({ ...read(JSON.stringify(c.program)), name: c.name }, null)
      await title(c.name)
      void onMenu(act)
      if (inApp) {
        const { panel } = sizes(get().doc, false)
        // No status bar here, and perhaps no bar above.
        await (await import('@tauri-apps/api/core')).invoke('fit', { w: panel.w, h: panel.h - 22 - (c.bar ? 0 : 36), dark: document.documentElement.classList.contains('dark') })
      }
      quits = c.quit
      // As soon as a program ends by itself, so may the application.
      const t = setInterval(() => {
        if (get().running) began = true
        else if (began && quits && !get().message && inApp) { clearInterval(t); void import('@tauri-apps/api/core').then((a) => a.invoke('leave')) }
      }, 200)
      stop = () => clearInterval(t)
      if (c.run) await run()
      if (get().problems.length) say(get().problems[0].message)
    })().catch(say)
    const keys = (e: KeyboardEvent) => {
      const k = (e.metaKey || e.ctrlKey) && ({ r: 'run', '.': 'abort', p: 'pause' } as Record<string, string>)[e.key.toLowerCase()]
      if (k) { e.preventDefault(); act(k) }
    }
    addEventListener('keydown', keys)
    return () => { stop(); removeEventListener('keydown', keys) }
  }, [])
  return (
    <>
      <header className="plain player"><RunBar act={act} /><span className="name">{doc.name}</span></header>
      <Shades /><PanelView /><Ask />
      {message && !running && <div className="notice" role="alert"><p>{message}</p><button onClick={() => set({ message: null })}>Close</button></div>}
      <Tip />
    </>
  )
}
