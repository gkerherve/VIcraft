// The engine: in the desktop window through Tauri, in a browser through the
// development bridge. Same requests, same answers.
export const inWindow = '__TAURI_INTERNALS__' in window

export async function call<T = unknown>(op: string, args: object = {}): Promise<T> {
  if (inWindow) return (await import('@tauri-apps/api/core')).invoke<T>('engine', { op, args })
  const r = await fetch(`/api/${op}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(args) })
  if (r.status >= 500) throw 'The engine is not running (cargo run --bin bridge).'
  const v = await r.json()
  if (!r.ok) throw v
  return v
}

const kinds = [{ name: 'VIcraft program', extensions: ['vicraft'] }]
const readable = ['vicraft', 'klab', 'vi'], tables = ['csv', 'txt', 'tsv', 'dat'], spectra = ['vms', 'vamas']

export interface Opened { path: string | null; name: string; text: string; /** What did not come over from a LabVIEW VI. */ notes?: string[]; /** The file, also of a VI. */ from?: string; /** It shows a data file: it can run at once. */ go?: boolean }
export const isVI = (path: string) => /\.vi$/i.test(path)
/** A LabVIEW VI as a VIcraft program. It has no path: it is saved as a new file. */
export async function readVI(from: { path: string } | { name: string; bytes: number[] }): Promise<Opened> {
  const r = await call<{ program: { name: string }; notes: string[] }>('open_vi', from)
  return { path: null, name: r.program.name, text: JSON.stringify(r.program), notes: r.notes }
}

/** The system's own dialogs, on whichever window can be seen. `leave` asks whether to save `name`: "save", "drop", or null to stay. */
export async function choose(what: 'open' | 'folder' | 'save' | 'leave', name?: string, filters: { name: string; extensions: string[] }[] = []): Promise<string | null> {
  return (await import('@tauri-apps/api/core')).invoke('choose', { what, name, filters: filters.map((f) => [f.name, f.extensions]) })
}

/** With `data`, also a data file. */
export async function pickProgram(data = true): Promise<string | null> {
  const filters = [data ? { name: 'VIcraft programs and projects, LabVIEW VIs and libraries, CSV and VAMAS data', extensions: [...readable, 'vicraftproj', 'lvproj', 'llb', ...tables, ...spectra] } : { name: 'VIcraft programs and LabVIEW VIs', extensions: readable }]
  return choose('open', undefined, filters)
}
/** A data file, in the program that shows such a file. Null if it is none. */
export async function viewer(path: string): Promise<Opened | null> {
  const end = path.split('.').at(-1)!.toLowerCase(), name = tables.includes(end) ? 'Data: look at any CSV file' : spectra.includes(end) ? 'Data: XPS spectra from a VAMAS file' : null
  if (!name) return null
  const p = JSON.parse((await import('./examples')).examples.find((e) => e.name === name)!.text) as { nodes: { id: string; props: { value?: unknown } }[] }
  p.nodes.find((n) => n.id === 'file')!.props.value = path
  if (spectra.includes(end)) p.nodes.find((n) => n.id === 'k')!.props.value = 0
  return { path: null, name: path.split(/[\\/]/).at(-1)!, text: JSON.stringify(p), from: path, go: true }
}
export async function readFile(path: string): Promise<Opened> {
  const data = await viewer(path)
  if (data) return data
  if (isVI(path)) return { ...(await readVI({ path })), from: path }
  const { invoke } = await import('@tauri-apps/api/core')
  return { path, name: baseName(path), text: await invoke('read_program', { path }), from: path }
}
/** Asks for a file and gives its path and text. */
export async function openFile(data = true): Promise<Opened | null> {
  if (inWindow) {
    const path = await pickProgram(data)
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
  return choose(directory ? 'folder' : 'open')
}

/** Gives the path it was saved at, or null if the user backed out. */
export async function saveFile(path: string | null, name: string, text: string): Promise<{ path: string | null; name: string } | null> {
  if (inWindow) {
    if (!path) {
      path = await choose('save', `${name}.vicraft`, kinds)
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

/** Writes a LabVIEW VI; null if the user backed out. What could not be written is in `notes`. */
export async function saveVI(name: string, program: object): Promise<{ name: string; notes: string[] } | null> {
  if (inWindow) {
    const path = await choose('save', `${name}.vi`, [{ name: 'LabVIEW VI', extensions: ['vi'] }])
    if (!path) return null
    return { name: baseName(path), notes: (await call<{ notes: string[] }>('write_vi', { path, program })).notes }
  }
  const r = await call<{ bytes: number[]; notes: string[] }>('write_vi', { name, program })
  const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob([new Uint8Array(r.bytes)])), download: `${name}.vi` })
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  return { name, notes: r.notes }
}

const baseName = (p: string) => p.split(/[\\/]/).pop()!.replace(/\.(vicraft|klab|vi)$/i, '')
