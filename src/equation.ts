// Formulas as one writes them by hand: reads the text of a formula and gives
// MathML. Reads what engine/src/formula.rs reads.
import * as E from './edit'
import { type Doc, type Node, spec } from './model'

type Tree = { n: string } | { v: string } | { op: string; a: Tree; b: Tree } | { minus: Tree } | { not: Tree } | { f: string; args: Tree[] }
const levels = [['||'], ['&&'], ['==', '!=', '<=', '>=', '<', '>'], ['+', '-', '−'], ['*', '×', '·', '/', '÷', '%']]

/** Throws if it cannot be read; the engine says better why. */
export function read(text: string): Tree {
  let at = 0, deep = 0
  const take = (w: string) => { while (/\s/.test(text[at] ?? '')) at++; const yes = text.startsWith(w, at); if (yes) at += w.length; return yes }
  const need = (w: string) => { if (!take(w)) throw new Error(`“${w}” is missing`) }
  const chain = (level: number): Tree => {
    if (level === levels.length) return sign()
    let a = chain(level + 1)
    for (;;) {
      // "**" is a power, not a product.
      const op = levels[level].find((w) => take(w))
      if (!op) return a
      a = { op: op === '−' ? '-' : op === '×' || op === '·' ? '*' : op === '÷' ? '/' : op, a, b: chain(level + 1) }
    }
  }
  const sign = (): Tree => {
    if (++deep > 200) throw new Error('nested too deeply')
    let out: Tree
    if (take('-') || take('−')) out = { minus: sign() }
    else if (take('!')) out = { not: sign() }
    else { take('+'); out = atom(); if (take('^') || take('**')) out = { op: '^', a: out, b: sign() } }
    deep--
    return out
  }
  const atom = (): Tree => {
    if (take('(')) { const q = chain(0); need(')'); return q }
    const m = /^(\d+\.?\d*|\.\d+)(e[+-]?\d+)?/i.exec(text.slice(at))
    if (m) { at += m[0].length; return { n: m[0] } }
    const w = /^[\p{L}_][\p{L}\d_]*/u.exec(text.slice(at))
    if (!w) throw new Error('something is missing')
    at += w[0].length
    if (!take('(')) return { v: w[0] }
    const args = [chain(0)]
    while (take(',')) args.push(chain(0))
    need(')')
    return { f: w[0], args }
  }
  const all = chain(0)
  while (/\s/.test(text[at] ?? '')) at++
  if (at < text.length) throw new Error('something is left over')
  return all
}

const letters: Record<string, string> = { alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsilon: 'ε', theta: 'θ', lambda: 'λ', mu: 'μ', nu: 'ν', pi: 'π', rho: 'ρ', sigma: 'σ', tau: 'τ', phi: 'φ', chi: 'χ', omega: 'ω' }
const safe = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
const row = (...s: string[]) => `<mrow>${s.join('')}</mrow>`, mo = (s: string) => `<mo>${safe(s)}</mo>`
const fence = (a: string, s: string, b: string) => row(`<mo stretchy="true">${a}</mo>`, s, `<mo stretchy="true">${b}</mo>`)
function name(v: string) {
  const m = /^([\p{L}]+?)_?(\d+)$/u.exec(v) ?? /^([\p{L}]+)_(\w+)$/u.exec(v), one = (s: string) => `<mi>${safe(letters[s] ?? s)}</mi>`
  return m ? `<msub>${one(m[1])}<mn>${safe(m[2])}</mn></msub>` : one(v)
}
/** How tightly it holds together: a sum in a product needs brackets. */
const rank = (t: Tree) => ('op' in t ? (t.op === '^' ? 7 : t.op === '/' ? 5.5 : levels.findIndex((l) => l.includes(t.op)) + 1) : 'minus' in t ? 4.5 : 'not' in t ? 6 : 'n' in t && /e/i.test(t.n) ? 5 : 9)
const signs: Record<string, string> = { '-': '−', '==': '=', '!=': '≠', '<=': '≤', '>=': '≥', '&&': 'and', '||': 'or', '%': 'mod' }

function draw(t: Tree): string {
  const within = (q: Tree, least: number) => (rank(q) < least ? fence('(', draw(q), ')') : draw(q))
  if ('n' in t) {
    const [m, e] = t.n.toLowerCase().split('e')
    return e === undefined ? `<mn>${m}</mn>` : row(`<mn>${m}</mn>`, mo('×'), `<msup><mn>10</mn><mn>${String(+e).replace('-', '−')}</mn></msup>`)
  }
  if ('v' in t) return name(t.v)
  if ('minus' in t) return row(mo('−'), within(t.minus, 5))
  if ('not' in t) return row(mo('¬'), within(t.not, 6))
  if ('op' in t) {
    const { op, a, b } = t
    if (op === '/') return `<mfrac>${row(draw(a))}${row(draw(b))}</mfrac>`
    if (op === '^') {
      // sin²(x), as one writes it.
      if ('f' in a && 'n' in b && ['sin', 'cos', 'tan', 'sinh', 'cosh', 'tanh', 'ln', 'log'].includes(a.f)) return row(`<msup><mi>${a.f}</mi>${draw(b)}</msup>`, fence('(', draw(a.args[0]), ')'))
      return `<msup>${row('f' in a && a.f !== 'abs' ? fence('(', draw(a), ')') : within(a, 8))}${row(draw(b))}</msup>`
    }
    if (op === '*') {
      const first = (q: Tree): Tree => ('op' in q && q.op !== '/' ? first(q.a) : q), last = (q: Tree): Tree => ('op' in q && q.op === '*' ? last(q.b) : q)
      // 2x, but 2·3, 2·4ˣ and x·(…)/…
      const dot = 'n' in first(b) || ('op' in last(a) && 'op' in b && b.op === '/') || 'minus' in b
      return row(within(a, 5), dot ? mo('·') : '<mspace width="0.17em"/>', within(b, 5.2))
    }
    const l = rank(t)
    return row(within(a, l), l < 3 || op === '%' ? `<mspace width="0.3em"/>${`<mtext>${safe(signs[op] ?? op)}</mtext>`}<mspace width="0.3em"/>` : mo(signs[op] ?? op), within(b, l + 0.5))
  }
  const [a, b, c] = t.args, in_ = () => fence('(', t.args.map(draw).join(mo(',')), ')')
  if (t.f === 'sqrt' && !b) return `<msqrt>${draw(a)}</msqrt>`
  if (t.f === 'cbrt' && !b) return `<mroot>${row(draw(a))}<mn>3</mn></mroot>`
  if (t.f === 'abs' && !b) return fence('|', draw(a), '|')
  if (t.f === 'floor' && !b) return fence('⌊', draw(a), '⌋')
  if (t.f === 'ceil' && !b) return fence('⌈', draw(a), '⌉')
  if (t.f === 'exp' && !b) return `<msup><mi>e</mi>${row(draw(a))}</msup>`
  if (t.f === 'pow' && b) return draw({ op: '^', a, b })
  if (t.f === 'gamma' && !b) return row('<mi mathvariant="normal">Γ</mi>', in_())
  if (['log', 'log10', 'log2'].includes(t.f) && !b) return row(`<msub><mi>log</mi><mn>${t.f === 'log2' ? 2 : 10}</mn></msub>`, in_())
  if (t.f === 'logb' && b) return row(`<msub><mi>log</mi>${row(draw(b))}</msub>`, fence('(', draw(a), ')'))
  if (t.f === 'if' && c) return row('<mo stretchy="true">{</mo>', `<mtable columnalign="left">${[[b, row('<mtext>if </mtext>', draw(a))], [c, '<mtext>otherwise</mtext>']].map(([q, s]) => `<mtr><mtd>${draw(q as Tree)}</mtd><mtd>${s}</mtd></mtr>`).join('')}</mtable>`)
  return row(`<mi>${safe(t.f)}</mi>`, in_())
}
/** The formula as MathML, or null while it cannot be read. */
export function drawn(text: string, before = ''): string | null {
  try { return `<math display="block">${before ? row(name(before), mo('=')) : ''}${draw(read(text))}</math>` } catch { return null }
}

/** Puts a piece in at the cursor. In the piece, $ is what was chosen, # what to write next. */
export function insert(text: string, from: number, to: number, piece: string): [text: string, from: number, to: number] {
  const held = text.slice(from, to), hole = (c: string) => piece.indexOf(c)
  let s = piece.replace('$', () => held)
  const next = s.indexOf('#', hole('$') >= 0 ? hole('$') + held.length : 0)
  s = next >= 0 ? s.slice(0, next) + s.slice(next + 1) : s
  const at = from + (held || hole('$') < 0 ? (next >= 0 ? next : s.length) : hole('$'))
  return [text.slice(0, from) + s + text.slice(to), at, at]
}

/** Well-known ones: name, formula, then a, b, c and the range that show them well. */
export const known: [string, string, number[], [number, number]][] = [
  ['Straight line', 'a*x + b', [1, 0, 0], [-10, 10]],
  ['Parabola', 'a*x^2 + b*x + c', [1, 0, -4], [-5, 5]],
  ['Power law', 'a*x^b', [1, 1.5, 0], [0, 10]],
  ['Sine wave', 'a*sin(2*pi*b*x + c)', [1, 0.5, 0], [0, 10]],
  ['Damped wave', 'a*exp(-x/b)*cos(2*pi*c*x)', [1, 3, 1], [0, 10]],
  ['Exponential decay', 'a*exp(-x/b) + c', [1, 2, 0], [0, 10]],
  ['Charging (saturation)', 'a*(1 - exp(-x/b))', [1, 2, 0], [0, 10]],
  ['Gaussian peak', 'a*exp(-(x - b)^2/(2*c^2))', [1, 0, 1], [-5, 5]],
  ['Lorentzian peak', 'a/(1 + ((x - b)/c)^2)', [1, 0, 1], [-10, 10]],
  ['Logistic (S curve)', 'a/(1 + exp(-(x - b)/c))', [1, 0, 1], [-10, 10]],
  ['Michaelis–Menten', 'a*x/(b + x)', [1, 2, 0], [0, 20]],
  ['Arrhenius', 'a*exp(-b/(8.314*x))', [1, 5000, 0], [200, 1000]],
  ['Diode', 'a*(exp(x/(b*0.02585)) - 1)', [1e-9, 1.5, 0], [0, 0.8]],
  ['Low-pass filter gain', '1/sqrt(1 + (x/a)^2)', [10, 0, 0], [0, 100]],
  ['Step at a', 'if(x < a, b, c)', [0, 0, 1], [-5, 5]],
]

export interface Place {
  text: string
  /** What the formula may use; the first goes along the plot. */
  names: string[]
  /** Where the text goes back to. */
  put: (d: Doc, text: string) => Doc
}
const uses: Record<string, string[]> = { formula: ['x', 'a', 'b', 'c'], formula_xy: ['x', 'y'], sig_formula: ['t'], minimum_many: ['x0', 'x1', 'x2'], fit_formula: ['x', 'a', 'b', 'c', 'd', 'f', 'g', 'h', 'k'] }
const plain = ['formula', 'formula_plot', 'formula_xy', 'find_zero', 'all_zeros', 'minimum', 'minimum_many', 'fit_formula', 'area_formula', 'slope_formula', 'sig_formula']

export const hasFormula = (kind: string) => kind === 'formula_node' || plain.includes(kind)

/** Where a block has its formula; null if it has none, or it comes from elsewhere. */
export function placeOf(d: Doc, id: string): Place | null {
  const n = d.nodes.find((q) => q.id === id)
  if (!n) return null
  if (n.kind === 'formula_node') return { text: '', names: (n.props.ins as string[]).filter(Boolean), put: (d, text) => E.change(d, id, (q) => ({ props: { ...q.props, code: `${String(q.props.code).trimEnd()}\n${text}`.trimStart() } })) }
  if (!plain.includes(n.kind)) return null
  const names = uses[n.kind] ?? ['x'], w = d.wires.find((w) => w.to.node === id && w.to.port === 'formula')
  if (!w) return { text: String(n.inputs.formula ?? port(n)), names, put: (d, text) => E.change(d, id, (q) => ({ inputs: { ...q.inputs, formula: text } })) }
  const from = d.nodes.find((q) => q.id === w.from.node)
  if (from?.kind !== 'str_const' && from?.kind !== 'str_control') return null
  return { text: String(from.props.value ?? ''), names, put: (d, text) => E.setProps(d, from.id, { value: text }) }
}
const port = (n: Node) => spec(n.kind).in.find((p) => p.name === 'formula')?.default ?? ''
/** For the Formula Node, whose ^ is not a power, and which has no if( , , ). */
export const asCode = (out: string, text: string) => `${out} = ${text.replaceAll('^', '**')};`
