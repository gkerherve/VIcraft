// The values of array controls and constants, and how they are typed in.
export const listTypes: [string, string][] = [['[dbl]', 'DBL (real numbers)'], ['[i32]', 'I32 (integers)'], ['[bool]', 'Booleans'], ['[str]', 'Strings']]
export const isList = (t?: string) => listTypes.some((l) => l[0] === t)

/** One element from what was typed; undefined if it is none. */
export function one(type: string, text: string): any {
  if (type === '[str]') return text
  const s = text.trim()
  if (type === '[bool]') return /^(true|t|1|yes)$/i.test(s) ? true : /^(false|f|0|no)$/i.test(s) ? false : undefined
  const v = Number(s.replace(',', '.'))
  if (!s || Number.isNaN(v)) return undefined
  return type === '[i32]' ? Math.round(v) : v
}
/** Several, pasted from a spreadsheet or a file: one to a line or a cell.
 *  Null if there is only one, or something among them does not suit. */
export function many(type: string, text: string): any[] | null {
  const parts = text.replace(/[\r\n]+$/, '').split(type === '[str]' ? /\r?\n|\t/ : /\r?\n|[\t;]| +/).filter((p) => type === '[str]' || p.trim())
  if (parts.length < 2) return null
  const all = parts.map((p) => one(type, p))
  return all.includes(undefined) ? null : all
}
/** A constant on the diagram: "1, 2, 3". Null if it cannot be read. */
export function fromLine(type: string, text: string): any[] | null {
  if (!text.trim()) return []
  const all = text.split(type === '[str]' ? /\s*,\s*/ : /[\s,;]+/).filter((p, k, a) => p || (type === '[str]' && k < a.length)).map((p) => one(type, p))
  return all.includes(undefined) ? null : all
}
export const toLine = (v: any) => (Array.isArray(v) ? v.map((x) => (x === true ? 'T' : x === false ? 'F' : String(x))).join(', ') : '')
/** The same elements as another type, as well as they can be. */
export function convert(type: string, v: any): any[] {
  const blank = ({ '[str]': '', '[bool]': false } as Record<string, any>)[type] ?? 0
  return (Array.isArray(v) ? v : []).map((x) => (type === '[bool]' && typeof x === 'number' ? x !== 0 : typeof x === 'boolean' && type !== '[str]' && type !== '[bool]' ? +x : one(type, String(x)) ?? blank))
}
