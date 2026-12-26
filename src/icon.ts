// A sub-VI's own icon: 32 x 32 squares, each one of sixteen colours, written as
// 1024 hexadecimal digits from the top left.
export const SIDE = 32
export const colours = ['#000000', '#ffffff', '#c9ced6', '#7a828c', '#d43030', '#e2700a', '#ffd23c', '#f7efc6', '#138a3c', '#8fd19e', '#0a8790', '#1b5fd0', '#a9cbf5', '#7b41b3', '#cf3595', '#8a5a2b']
export type Icon = string
export const isIcon = (s: unknown): s is Icon => typeof s === 'string' && /^[0-9a-f]{1024}$/.test(s)
export const plain: Icon = '1'.repeat(SIDE * SIDE)

type P = [x: number, y: number]
const on = ([x, y]: P) => x >= 0 && y >= 0 && x < SIDE && y < SIDE
export function dots(i: Icon, at: P[], c: number): Icon {
  const a = [...i], h = c.toString(16)
  for (const p of at) if (on(p)) a[p[1] * SIDE + p[0]] = h
  return a.join('')
}
export function line([x, y]: P, [u, v]: P): P[] {
  const n = Math.max(Math.abs(u - x), Math.abs(v - y), 1)
  return Array.from({ length: n + 1 }, (_, k): P => [Math.round(x + ((u - x) * k) / n), Math.round(y + ((v - y) * k) / n)])
}
export function box(a: P, b: P, filled: boolean): P[] {
  const [x0, x1] = [Math.min(a[0], b[0]), Math.max(a[0], b[0])], [y0, y1] = [Math.min(a[1], b[1]), Math.max(a[1], b[1])], out: P[] = []
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) if (filled || x === x0 || x === x1 || y === y0 || y === y1) out.push([x, y])
  return out
}
/** All squares of the same colour that hang together. */
export function area(i: Icon, at: P): P[] {
  const c = i[at[1] * SIDE + at[0]], seen = new Set<number>(), todo = [at], out: P[] = []
  while (todo.length) {
    const p = todo.pop()!, k = p[1] * SIDE + p[0]
    if (!on(p) || seen.has(k) || i[k] !== c) continue
    seen.add(k)
    out.push(p)
    todo.push([p[0] + 1, p[1]], [p[0] - 1, p[1]], [p[0], p[1] + 1], [p[0], p[1] - 1])
  }
  return out
}
// Letters three wide and five high; each digit is one row.
const font: Record<string, string> = { A: '25755', B: '65656', C: '34443', D: '65556', E: '74647', F: '74644', G: '34553', H: '55755', I: '72227', J: '11152', K: '55655', L: '44447', M: '57755', N: '65555', O: '25552', P: '65644', Q: '25563', R: '65655', S: '34216', T: '72222', U: '55557', V: '55552', W: '55775', X: '55255', Y: '55222', Z: '71247', 0: '75557', 1: '26227', 2: '61247', 3: '61216', 4: '55711', 5: '74616', 6: '34757', 7: '71222', 8: '75757', 9: '75716', '+': '02720', '-': '00700', '.': '00002', ',': '00024', '/': '11244', '=': '07070', '%': '51245', '?': '71202', '!': '22202', '*': '05250', ':': '02020', '(': '24442', ')': '21112', '°': '25200', 'µ': '05564', '×': '05250', '>': '42124', '<': '12421' }
export function letters(text: string, [x, y]: P, size = 1): P[] {
  return [...text.replace(/µ|μ/g, 'µ').normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^µ]/g, (c) => c.toUpperCase())].flatMap((c, n) => [...(font[c] ?? '')].flatMap((row, r) => [4, 2, 1].flatMap((bit, k) => (Number(row) & bit ? box([x + (n * 4 + k) * size, y + r * size], [x + (n * 4 + k + 1) * size - 1, y + (r + 1) * size - 1], true) : []))))
}
/** To begin with: a border and the name, as much of it as there is room for. */
export function starter(name: string): Icon {
  const words = name.split(/\s+/).flatMap((w) => w.match(/.{1,7}/g) ?? []).slice(0, 4), top = Math.round(16 - words.length * 3.5)
  return dots(dots(plain, box([0, 0], [31, 31], false), 0), words.flatMap((w, k) => letters(w, [Math.max(2, Math.round(16 - w.length * 2)), top + k * 7])), 11)
}
/** As strips of one colour, for drawing. */
export function strips(i: Icon): { x: number; y: number; w: number; c: string }[] {
  const out = []
  for (let y = 0; y < SIDE; y++) for (let x = 0; x < SIDE; ) {
    const c = i[y * SIDE + x]
    let w = 1
    while (x + w < SIDE && i[y * SIDE + x + w] === c) w++
    out.push({ x, y, w, c: colours[parseInt(c, 16)] })
    x += w
  }
  return out
}
