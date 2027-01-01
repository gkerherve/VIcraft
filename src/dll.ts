// What a function of a library takes and gives, read from how it is written in
// C. The engine has the same rules (dll.rs); a test holds the two together.
import type { Port } from './model'

const whole: Record<string, string> = {
  bool: 'bool', _Bool: 'bool', BOOL: 'i32', LONG: 'i32',
  int8_t: 'i32', int8: 'i32', uint8_t: 'i32', uint8: 'i32', BYTE: 'i32', byte: 'i32', uchar: 'i32', int16_t: 'i32', int16: 'i32', uint16_t: 'i32', uint16: 'i32', WORD: 'i32', ushort: 'i32', int32_t: 'i32', int32: 'i32', INT32: 'i32',
}
const real = ['float', 'sgl', 'double', 'float64', 'HANDLE', 'HWND', 'uintptr_t', 'intptr_t', 'size_t', 'uint64_t', 'uint64', 'UINT64', 'ssize_t', 'int64_t', 'int64', 'INT64', 'uint32_t', 'uint32', 'UINT32', 'DWORD', 'UINT', 'ULONG', 'uint']
const skip = new Set(['struct', 'extern', 'static', 'inline', '__stdcall', '__cdecl', 'WINAPI', 'CALLBACK', 'volatile', 'restrict', 'const'])
/** The type on the wire; "long" is a DBL, since it has 64 bits on some computers. */
function base(w: string[]): string | null {
  const s = w.join(' ')
  if (s === 'void') return 'void'
  if (whole[s]) return whole[s]
  if (real.includes(s)) return 'dbl'
  if (!w.length || w.some((q) => !['unsigned', 'signed', 'int', 'long', 'short', 'char'].includes(q))) return null
  const small = w.includes('char') || w.includes('short')
  return small || (!w.includes('long') && !w.includes('unsigned')) ? 'i32' : 'dbl'
}
interface Piece { type: string; stars: number; name: string; room?: number | null; reads: boolean; letters: boolean }
function piece(text: string): Piece | null {
  const m = text.trim().match(/^([^[\]]*)(?:\[\s*(\d*)\s*\])?$/)
  if (!m) return null
  const all = m[1].replace(/\*/g, ' ').split(/\s+/).filter(Boolean), words = all.filter((w) => !skip.has(w))
  const letters = (w: string[]) => w.includes('char') && !w.includes('unsigned') && !w.includes('signed')
  const rest = { stars: m[1].split('*').length - 1, room: m[2] === undefined ? undefined : m[2] ? +m[2] : null, reads: all.includes('const') }
  let type = base(words)
  if (type) return { ...rest, type, name: '', letters: letters(words) }
  const name = words.pop() ?? ''
  type = base(words)
  return type ? { ...rest, type, name, letters: letters(words) } : null
}

const none = { in: [] as Port[], out: [] as Port[] }
/** Of `double hypot(double x, double y);`; nothing while it cannot be read. */
export function signature(code: string): { in: Port[]; out: Port[] } {
  const s = code.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/\/\/[^\n]*/g, '').replace(/"C"/g, ' ').replace(/__(declspec|attribute__)\s*\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)/g, ' ').trim().replace(/[;\s]+$/, '')
  const m = s.match(/^([^(]*)\(([^(){;]*)\)$/), head = m && piece(m[1])
  if (!head?.name || head.room !== undefined) return none
  const out: Port[] = [], ins: Port[] = []
  if (head.stars || head.type !== 'void') out.push({ name: 'result', type: head.stars === 1 && head.letters ? 'str' : head.stars ? 'dbl' : head.type })
  const list = ['', 'void'].includes(m![2].trim()) ? [] : m![2].split(','), names = new Set(['library', 'error in', 'error out', 'result'])
  for (const [k, q] of list.entries()) {
    const p = piece(q), name = p?.name || `input ${k + 1}`
    if (!p || names.has(name) || p.room === 0) return none
    names.add(name)
    const { stars, room, letters } = p, text = letters && ((stars === 1 && room === undefined) || (!stars && room !== undefined))
    const many = !text && !stars && room !== undefined, handle = p.type === 'void' && stars === 1 && room === undefined
    const one = !text && ((stars === 1 && room === undefined && !handle) || (stars === 2 && room === undefined))
    if (!text && !many && !handle && !one && !(stars === 0 && p.type !== 'void')) return none
    if (p.type === 'void' && !stars) return none
    const item = stars === 2 || p.type === 'void' ? 'dbl' : p.type, type = text ? 'str' : many ? `[${item}]` : item
    if (!((text || many) && room)) ins.push({ name, type, ...(one ? { default: type === 'bool' ? false : 0 } : {}) })
    if ((text || many || one) && !p.reads) out.push({ name, type })
  }
  return { in: ins, out }
}
