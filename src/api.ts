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

const kinds = [{ name: 'VIcraft program', extensions: ['vicraft'] }]
const readable = [{ name: 'VIcraft programs and LabVIEW VIs', extensions: ['vicraft', 'klab', 'vi'] }]

export interface Opened { path: string | null; name: string; text: string; /** What did not come over from a LabVIEW VI. */ notes?: string[]; /** The file, also of a VI. */ from?: string }
export const isVI = (path: string) => /\.vi$/i.test(path)
/** A LabVIEW VI as a VIcraft program. It has no path: it is saved as a new file. */
export async function readVI(from: { path: string } | { name: string; bytes: number[] }): Promise<Opened> {
  const r = await call<{ program: { name: string }; notes: string[] }>('open_vi', from)
  return { path: null, name: r.program.name, text: JSON.stringify(r.program), notes: r.notes }
}

export async function pickProgram(): Promise<string | null> {
  return (await import('@tauri-apps/plugin-dialog')).open({ filters: readable, multiple: false })
}
export async function readFile(path: string): Promise<Opened> {
  if (isVI(path)) return { ...(await readVI({ path })), from: path }
  const { invoke } = await import('@tauri-apps/api/core')
  return { path, name: baseName(path), text: await invoke('read_program', { path }), from: path }
}
/** Asks for a file and gives its path and text. */
export async function openFile(): Promise<Opened | null> {
  if (inWindow) {
    const path = await pickProgram()
    return path ? readFile(path) : null
  }
  return new Promise((done, fail) => {
    const f = Object.assign(document.createElement('input'), { type: 'file', accept: '.vicraft,.klab,.vi' })
    f.onchange = async () => f.files?.[0] && isVI(f.files[0].name) ? readVI({ name: f.files[0].name.replace(/\.vi$/i, ''), bytes: [...new Uint8Array(await f.files[0].arrayBuffer())] }).then(done, fail) : done(f.files?.[0] ? { path: null, name: baseName(f.files[0].name), text: await f.files[0].text() } : null)
    f.oncancel = () => done(null)
    f.click()
  })
}

/** A data file's path, or null. */
export async function pickPath(directory = false): Promise<string | null> {
  return (await import('@tauri-apps/plugin-dialog')).open({ multiple: false, directory })
}

/** Gives the path it was saved at, or null if the user backed out. */
export async function saveFile(path: string | null, name: string, text: string): Promise<{ path: string | null; name: string } | null> {
  if (inWindow) {
    if (!path) {
      const { save } = await import('@tauri-apps/plugin-dialog')
      path = await save({ filters: kinds, defaultPath: `${name}.vicraft` })
      if (!path) return null
    }
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('write_program', { path, text })
    return { path, name: baseName(path) }
  }
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([text])), download: `${name}.vicraft` })
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  return { path: null, name }
}

const baseName = (p: string) => p.split(/[\\/]/).pop()!.replace(/\.(vicraft|klab)$/i, '')
