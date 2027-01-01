// The texts of the Formula Node and the Python Node: colours and indents.
const words = { formula_node: 'if else for while do switch case default break continue float float32 float64 int int8 int16 int32 uint8 uint16 uint32 uInt8 uInt16 uInt32 pi',
  python_node: 'and as assert async await break class continue def del elif else except finally for from global if import in is lambda None nonlocal not or pass raise return True False try while with yield',
  dll_node: 'void int unsigned signed long short char float double bool const size_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t BOOL BYTE WORD DWORD HANDLE extern' } as Record<string, string>

/** The text in pieces, each with what it is: '' for nothing special. */
export function pieces(kind: string, text: string): [string, string][] {
  const python = kind === 'python_node', key = new Set((words[kind] ?? '').split(' ')), out: [string, string][] = []
  const look = python ? /(#[^\n]*)|('''[\s\S]*?(?:'''|$)|"""[\s\S]*?(?:"""|$)|'(?:\\.|[^'\\\n])*'?|"(?:\\.|[^"\\\n])*"?)|([\p{L}_][\p{L}\d_]*)|(\d[\d.]*(?:e[+-]?\d+)?)/giu
    : /(\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))|(\0)|([\p{L}_][\p{L}\d_]*)|(\d[\d.]*(?:e[+-]?\d+)?)/giu
  let at = 0
  for (const m of text.matchAll(look)) {
    if (m.index > at) out.push(['', text.slice(at, m.index)])
    out.push([m[1] ? 'note' : m[2] ? 'text' : m[3] ? (key.has(m[3]) ? 'word' : /^\s*\(/.test(text.slice(m.index + m[0].length)) ? 'call' : '') : 'number', m[0]])
    at = m.index + m[0].length
  }
  if (at < text.length) out.push(['', text.slice(at)])
  return out
}

/** Tab, and Enter with the indent of the line before: what to put where the cursor is. */
export function typed(key: string, kind: string, before: string): string | null {
  const step = kind === 'python_node' ? '    ' : '  '
  if (key === 'Tab') return step
  if (key !== 'Enter') return null
  const line = before.slice(before.lastIndexOf('\n') + 1), indent = line.match(/^\s*/)![0]
  return `\n${indent}${/[:{]\s*$/.test(line) ? step : ''}`
}
