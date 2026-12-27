// The tools put down last, newest first: the palette and the right-click
// menu show them on top. Kept for each of the two windows.
export interface Used { title: string; sub?: string }
const key = (panel: boolean) => `klab-used-${panel ? 'panel' : 'diagram'}`
export const most = 12

/** The list with this tool in front, once. */
export const after = (list: Used[], t: Used): Used[] => [{ title: t.title, ...(t.sub ? { sub: t.sub } : {}) }, ...list.filter((q) => q.title !== t.title || (q.sub ?? '') !== (t.sub ?? ''))].slice(0, most)

export function recent(panel: boolean): Used[] {
  try {
    const l = JSON.parse(localStorage.getItem(key(panel)) ?? '[]')
    return Array.isArray(l) ? l.filter((q) => q && typeof q.title === 'string').slice(0, most) : []
  } catch { return [] }
}
export function use(panel: boolean, t: Used) {
  try { localStorage.setItem(key(panel), JSON.stringify(after(recent(panel), t))) } catch { /* No room: nothing is remembered. */ }
  dispatchEvent(new Event('klab-used'))
}
/** Tells when the list changed, here or in another window. Gives what ends it. */
export function watch(f: () => void) {
  addEventListener('klab-used', f); addEventListener('storage', f)
  return () => { removeEventListener('klab-used', f); removeEventListener('storage', f) }
}

const shutKey = (panel: boolean) => `klab-palette-shut-${panel ? 'panel' : 'diagram'}`
/** The palette's sections that are collapsed: as they were left, or `first` if never touched. */
export function closedSections(panel: boolean, first: string[]): string[] {
  try {
    const l = JSON.parse(localStorage.getItem(shutKey(panel)) ?? 'null')
    return Array.isArray(l) ? l.filter((q) => typeof q === 'string') : first
  } catch { return first }
}
export const keepSections = (panel: boolean, l: string[]) => { try { localStorage.setItem(shutKey(panel), JSON.stringify(l)) } catch { /* Not remembered. */ } }
