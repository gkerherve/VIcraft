// Clusters in the editor. A type like "{Speed:dbl,On:bool}" tells the names and
// types of the elements; what would look like part of it is written %XX.
import { toLine } from './lists'

export interface Part { name: string; type: string }
const hide = (s: string) => s.replace(/[%,:{}[\]]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase().padStart(2, '0')}`)
const unhide = (s: string) => s.replace(/%([0-9A-F]{2})/gi, (_, h) => String.fromCharCode(parseInt(h, 16)))
export const isCluster = (type?: string) => !!type?.startsWith('{')

/** The elements of a cluster; none if it is no cluster. */
export function parts(type?: string): Part[] {
  if (!type || !isCluster(type)) return []
  const s = type.slice(1, -1), out: Part[] = []
  let deep = 0, from = 0
  for (let k = 0; k <= s.length; k++) {
    if (k < s.length && '{['.includes(s[k])) deep++
    else if (k < s.length && '}]'.includes(s[k])) deep--
    else if ((k === s.length || s[k] === ',') && !deep) {
      const [, name, t] = s.slice(from, k).match(/^(?:([^{[:]*):)?(.*)$/s)!
      if (t) out.push({ name: name ? unhide(name) : `element ${out.length}`, type: t })
      from = k + 1
    }
  }
  return out
}
export const clusterOf = (list: Part[]) => `{${list.map((p) => `${hide(p.name)}:${p.type}`).join(',')}}`

export const blank = (type: string): any => (type.startsWith('[') ? [] : isCluster(type) ? parts(type).map((p) => blank(p.type)) : type === 'str' ? '' : type === 'bool' ? false : type === 'cdb' ? '0 + 0i' : 0)
/** A name none of the others has. */
export function fresh(list: Part[], name: string, but = -1) {
  const has = (n: string) => list.some((p, k) => k !== but && p.name === n)
  let k = 2, own = name.trim() || 'Element'
  const base = own
  while (has(own)) own = `${base} ${k++}`
  return own
}
/** What an element can be made; clusters within clusters come from wires. */
export const kinds: [type: string, title: string][] = [['dbl', 'Number (DBL)'], ['i32', 'Whole number (I32)'], ['bool', 'Boolean'], ['str', 'Text'], ['cdb', 'Complex number (CDB)'], ['[dbl]', 'Array of numbers'], ['[i32]', 'Array of whole numbers'], ['[bool]', 'Array of Booleans'], ['[str]', 'Array of texts']]

/** On one line, for the diagram. */
export const inShort = (type: string, value: any): string => parts(type).map((p, k) => {
  const v = value?.[k]
  return isCluster(p.type) ? `{${inShort(p.type, v)}}` : Array.isArray(v) ? `[${toLine(v)}]` : v === true ? 'T' : v === false ? 'F' : p.type === 'str' ? `“${v ?? ''}”` : String(v ?? 0)
}).join(', ')

/** The blocks whose rows are elements by name. */
export const byName = (kind: string) => kind === 'bundle_name' || kind === 'unbundle_name'
export const chosen = (n: { props: Record<string, any> }): string[] => (Array.isArray(n.props.names) ? n.props.names.map(String) : [])
/** What such a block takes when a cluster is first wired to it. */
export const firstNames = (kind: string, type?: string) => { const all = parts(type).map((p) => p.name); return kind === 'bundle_name' ? all.slice(0, 1) : all.slice(0, 16) }
