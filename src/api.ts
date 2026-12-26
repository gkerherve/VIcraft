// The engine: in the desktop window through Tauri, in a browser through the
// development bridge. Same requests, same answers.
const inWindow = '__TAURI_INTERNALS__' in window

export async function call<T = unknown>(op: string, args: object = {}): Promise<T> {
  if (inWindow) return (await import('@tauri-apps/api/core')).invoke<T>('engine', { op, args })
  const r = await fetch(`/api/${op}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args) })
  if (r.status >= 500) throw 'The engine is not running (cargo run --bin bridge).'
  const v = await r.json()
  if (!r.ok) throw v
  return v
}

const kinds = [{ name: 'kLab program', extensions: ['klab'] }]

/** Asks for a file and gives its path and text. */
export async function openFile(): Promise<{ path: string | null; name: string; text: string } | null> {
  if (inWindow) {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const path = await open({ filters: kinds, multiple: false })
    if (!path) return null
    const { invoke } = await import('@tauri-apps/api/core')
    return { path, name: baseName(path), text: await invoke('read_program', { path }) }
  }
  return new Promise((done) => {
    const f = Object.assign(document.createElement('input'), { type: 'file', accept: '.klab' })
    f.onchange = async () => done(f.files?.[0] ? { path: null, name: baseName(f.files[0].name), text: await f.files[0].text() } : null)
    f.oncancel = () => done(null)
    f.click()
  })
}

/** A data file's path, or null. */
export async function pickPath(): Promise<string | null> {
  return (await import('@tauri-apps/plugin-dialog')).open({ multiple: false })
}

/** Gives the path it was saved at, or null if the user backed out. */
export async function saveFile(path: string | null, name: string, text: string): Promise<{ path: string | null; name: string } | null> {
  if (inWindow) {
    if (!path) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      path = await save({ filters: kinds, defaultPath: `${name}.klab` })
      if (!path) return null
    }
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('write_program', { path, text })
    return { path, name: baseName(path) }
  }
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([text])), download: `${name}.klab` })
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  return { path: null, name }
}

const baseName = (p: string) => p.split(/[\\/]/).pop()!.replace(/\.klab$/i, '')
