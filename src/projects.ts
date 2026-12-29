// Project files: which programs and data belong together, in which folders of
// the project, and the applications to build. Paths are kept from the
// project's own folder on, so that the whole may be moved.
import type { Build } from './BuildForm'
import { call, choose, inWindow } from './api'

export interface Item { path: string; /** The project's folder it stands in; none: at the top. */ in?: string }
export interface Project { format: 'vicraft-project'; version: 1; name: string; items: Item[]; folders: string[]; builds: (Build & { program: string })[] }
/** What the disk says of a file. */
export interface Look { path: string; there: boolean; subs: string[]; files: string[] }

export const isProject = (path: string) => /\.(vicraftproj|lvproj|llb)$/i.test(path)
/** LabVIEW's own project, or its library of VIs. It is only read; changes go to a VIcraft project beside it. */
export const isLabview = (path: string) => /\.(lvproj|llb)$/i.test(path)
export const isProgram = (path: string) => /\.(vicraft|klab|vi)$/i.test(path)
export const nameOf = (path: string) => path.split(/[\\/]/).at(-1)!
export const fresh = (name: string): Project => ({ format: 'vicraft-project', version: 1, name, items: [], folders: [], builds: [] })

const slash = (p: string) => p.replace(/\\/g, '/'), dir = (p: string) => slash(p).split('/').slice(0, -1)
/** From the project's folder on; whole, if they have nothing in common. */
export function near(project: string, path: string): string {
  const from = dir(project), to = slash(path).split('/')
  let k = 0
  while (k < from.length && k < to.length - 1 && from[k] === to[k]) k++
  // Only the root, or not even that: another disk.
  return k < 2 ? path : [...from.slice(k).map(() => '..'), ...to.slice(k)].join('/')
}
export function far(project: string, path: string): string {
  if (/^([\\/~]|[A-Za-z]:|example:)/.test(path)) return path
  const at = dir(project)
  for (const p of slash(path).split('/')) p === '..' ? at.pop() : p !== '.' && at.push(p)
  return at.join('/')
}

const texts = (v: unknown) => (Array.isArray(v) ? v.filter((t): t is string => typeof t === 'string') : [])
/** Takes in what is right in a file, which may be from another version. */
export function tidy(v: any, name: string): Project {
  const items: Item[] = (Array.isArray(v?.items) ? v.items : []).filter((i: any) => typeof i?.path === 'string').map((i: any) => ({ path: i.path, ...(typeof i.in === 'string' ? { in: i.in } : {}) }))
  const folders = [...new Set([...texts(v?.folders), ...items.flatMap((i) => i.in ?? [])])]
  return { ...fresh(typeof v?.name === 'string' && v.name ? v.name : name), items, folders, builds: (Array.isArray(v?.builds) ? v.builds : []).filter((b: any) => typeof b?.program === 'string' && typeof b.name === 'string') }
}
/** Files put in, each once. */
export function add(p: Project, file: string, paths: string[], into?: string): Project {
  const have = new Set(p.items.map((i) => far(file, i.path)))
  return { ...p, items: [...p.items, ...[...new Set(paths)].filter((q) => !have.has(slash(q)) && !have.has(q) && !isProject(q)).map((q) => ({ path: near(file, q), ...(into ? { in: into } : {}) }))] }
}
export const readProject = async (path: string) => (await openedProject(path)).project
export async function openedProject(path: string): Promise<{ project: Project; notes: string[] }> {
  const v = await call<any>('project_read', { path }), project = tidy(v, nameOf(path).replace(/\.(vicraftproj|lvproj|llb)$/i, ''))
  // LabVIEW's come with whole paths.
  if (isLabview(path)) { project.items = project.items.map((i) => ({ ...i, path: near(path, i.path) })); project.builds = project.builds.map((b) => ({ ...b, program: near(path, b.program) })) }
  return { project, notes: texts(v?.notes) }
}
/** A name beside it that is still free. */
export async function beside(path: string): Promise<string> {
  const names = Array.from({ length: 50 }, (_, k) => path.replace(/\.(lvproj|llb)$/i, `${k ? ` ${k + 1}` : ''}.vicraftproj`))
  const free = (await lookAt(names)).find((l) => !l.there)
  if (!free) throw new Error('There are too many projects of this name in the folder.')
  return free.path
}
export const saveLabview = (file: string, p: Project, path: string) => call<{ path: string; notes: string[] }>('project_labview', { path, items: p.items.map((i) => ({ ...i, path: far(file, i.path) })), builds: p.builds.length })
export const writeProject = (path: string, project: Project) => call('project_write', { path, project })
export const lookAt = (paths: string[]) => call<Look[]>('project_look', { paths })

const readKinds = [{ name: 'VIcraft and LabVIEW projects, LabVIEW libraries', extensions: ['vicraftproj', 'lvproj', 'llb'] }]
const kinds = [{ name: 'VIcraft project', extensions: ['vicraftproj'] }]
/** Its window, or the one that is open, with this project. */
export async function openProject(path: string) {
  await readProject(path)
  if (inWindow) await (await import('@tauri-apps/api/core')).invoke('project_window', { path })
  else window.open(`${location.pathname}?project=${encodeURIComponent(path)}`, 'vicraft-project', 'width=560,height=620')
}
export async function pickProject() {
  const path = inWindow ? await choose('open', undefined, readKinds) : prompt('Path of the project')
  if (path) await openProject(path)
}
export async function newProject() {
  let path = inWindow ? await choose('save', 'My project.vicraftproj', kinds) : prompt('Path of the new project')
  if (!path) return
  if (!isProject(path) || isLabview(path)) path = path.replace(/\.(lvproj|llb)$/i, '') + '.vicraftproj'
  await writeProject(path, fresh(nameOf(path).replace(/\.vicraftproj$/i, '')))
  await openProject(path)
}
