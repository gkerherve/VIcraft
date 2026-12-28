// Draws the graphs. Everything a graph can look like is here; what the mouse
// does with it is in Plot.tsx, what can be set of it in plotSettings.ts.
import { format } from './format'
import type { Node, Props } from './model'
import type { Trace } from './store'

export const looks: [string, string][] = [['line', 'Line'], ['points', 'Points'], ['both', 'Line and points'], ['smooth', 'Smooth line'], ['stairs', 'Stairs'], ['area', 'Area'], ['band', 'Filled to the next curve'], ['bars', 'Bars'], ['stem', 'Stems']]
export const dashes: [string, string][] = [['solid', 'Solid'], ['dash', 'Dashed'], ['dot', 'Dotted'], ['dashdot', 'Dash and dot']]
export const markers: [string, string][] = [['circle', '● Circle'], ['square', '■ Square'], ['diamond', '◆ Diamond'], ['triangle', '▲ Triangle'], ['ring', '○ Ring'], ['cross', '✕ Cross'], ['plus', '+ Plus']]
export const maps: [string, string][] = [['viridis', 'Viridis'], ['blue', 'Blue'], ['heat', 'Heat'], ['grey', 'Grey'], ['split', 'Blue – red, about zero']]
export const legends: [string, string][] = [['top', 'Above the graph'], ['tr', 'Inside, top right'], ['tl', 'Inside, top left'], ['br', 'Inside, bottom right'], ['bl', 'Inside, bottom left'], ['none', 'None']]
/** Chosen to stay apart for colour-blind eyes, in this order. */
const inks = {
  dark: ['#338ced', '#e76624', '#00a888', '#d28e05', '#e24d8b', '#0aac23', '#9887ef', '#eb6263'],
  light: ['#257de0', '#f47230', '#00b894', '#f2a600', '#ee7fac', '#008a17', '#6a4ce2', '#ec4647'],
}
const themes = {
  dark: { back: '#10151c', grid: '#26303c', text: '#a3b2c3', strong: '#eef3f8' },
  light: { back: '#ffffff', grid: '#e4e7ea', text: '#5c6570', strong: '#191919' },
}
/** `lines`: the colours of the curves, where the theme has its own. */
export type PlotColours = typeof themes.dark & { lines?: string[] }
let around: 'dark' | 'light' = 'light', own: PlotColours | undefined
/** The theme of the whole program, which plots without one of their own follow. */
export const plotsIn = (dark: boolean, colours?: PlotColours) => { around = dark ? 'dark' : 'light'; own = colours }
export const mode = (p: Props): 'dark' | 'light' => (p.theme === 'light' || p.theme === 'dark' ? p.theme : around)
/** The colours curves take in turn: the theme's own, unless the graph has chosen light or dark for itself. */
export const swatches = (p: Props) => (p.theme === 'light' || p.theme === 'dark' ? undefined : own?.lines) ?? inks[mode(p)]

export interface Curve { name?: string; look?: string; colour?: string; width?: number; dash?: string; marker?: string; size?: number; right?: boolean; hide?: boolean }
const list = (s: unknown) => String(s ?? '').split(',').map((q) => q.trim())
/** What is set of a curve. Older programs have `names` and `looks` in a line each. */
export function curve(p: Props, k: number): Required<Omit<Curve, 'name'>> & { name: string } {
  const own: Curve = p.curves?.[k] ?? {}, names = list(p.names), all = list(p.looks)
  let look = own.look ?? p.look ?? all[k] ?? all[all.length - 1] ?? ''
  if (!looks.some((l) => l[0] === look)) look = look.includes('bar') ? 'bars' : look.includes('point') ? 'points' : 'line'
  return { name: own.name || names[k] || '', look, colour: own.colour || swatches(p)[k % swatches(p).length], width: own.width ?? 1.6, dash: own.dash ?? 'solid', marker: own.marker ?? 'circle', size: own.size ?? 7, right: !!own.right, hide: !!own.hide }
}

/** Round steps for an axis. */
export function ticks(lo: number, hi: number, about: number): number[] {
  const raw = (hi - lo) / about
  if (!(raw > 0) || !Number.isFinite(raw)) return [lo]
  const p = 10 ** Math.floor(Math.log10(raw))
  const step = p * [1, 2, 5, 10].find((m) => m * p >= raw)!
  const out = []
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9; k++) out.push(+(k * step).toPrecision(12))
  return out
}
export interface Scale { lo: number; hi: number; log?: boolean; rev?: boolean }
/** Where a value is along an axis, from 0 to 1, and back. */
export function part(s: Scale, v: number) {
  const f = s.log ? Math.log(v / s.lo) / Math.log(s.hi / s.lo) : (v - s.lo) / (s.hi - s.lo)
  return s.rev ? 1 - f : f
}
export function value(s: Scale, f: number) {
  if (s.rev) f = 1 - f
  return s.log ? s.lo * (s.hi / s.lo) ** f : s.lo + f * (s.hi - s.lo)
}
export function marks(s: Scale, about: number): number[] {
  if (!s.log) return ticks(s.lo, s.hi, about)
  const a = Math.log10(s.lo), b = Math.log10(s.hi)
  if (b - a < 1) return ticks(s.lo, s.hi, about).filter((v) => v > 0)
  const out: number[] = [], each = Math.max(1, Math.ceil((b - a) / about)), fine = (b - a) * 3 <= about ? [1, 2, 5] : [1]
  for (let e = Math.floor(a); e <= b; e++) if (e % each === 0) for (const m of fine) { const v = +(m * 10 ** e).toPrecision(12); if (v >= s.lo * 0.999 && v <= s.hi * 1.001) out.push(v) }
  return out
}
const tag = (v: number) => (v !== 0 && (Math.abs(v) >= 1e6 || Math.abs(v) < 1e-3) ? v.toExponential(1).replace('e+', 'E').replace('e', 'E') : String(+v.toPrecision(6)))
const label = (p: Props, axis: string) => { const how = p[`${axis}format`]; return how && how !== 'auto' ? (v: number) => format(v, how, p[`${axis}digits`] ?? 2) : tag }

type Nums = (number | null)[]
interface Line { x: Nums; y: Nums; err?: Nums; /** What bars and stems stand on, when stacked. */ base?: number[]; k: number; c: ReturnType<typeof curve> }
export type Box = { x0: number; x1: number; lo: number; hi: number }
export interface Seen { L: number; T: number; pw: number; ph: number; x?: Scale; y?: Scale; /** Where the cursors are drawn. */ cursors?: { x: number; y: number }[]; /** How much finer than all of it this is. */ fine: number }
export interface Look { zoom: Box | null; mouse: { x: number; y: number } | null; from: { x: number; y: number } | null; spin: { a: number; b: number } }

const ok = (v: number | null | undefined): v is number => v != null && Number.isFinite(v)
const rgba = (hex: string, a: number) => { const v = parseInt(hex.slice(1), 16); return `rgba(${v >> 16},${(v >> 8) & 255},${v & 255},${a})` }

function lines(n: Node, chart: Trace[] | undefined, val: any): { all: Line[]; x: [number, number] | null } {
  const p = n.props, out: Line[] = []
  const add = (x: Nums, y: Nums, err?: Nums) => out.push({ x, y, err, k: out.length, c: curve(p, out.length) })
  if (val?.xy) { for (const [x, y, e] of val.xy) add(x, y, e); return { all: out, x: null } }
  const chartKind = n.kind === 'chart', traces: Trace[] = (chartKind ? chart : val?.plots) ?? []
  const dx = val?.dx ?? 1, start = val?.x0 ?? 0
  for (const t of traces) {
    const x: Nums = [], y: Nums = []
    t.lo.forEach((v, j) => {
      const at = chartKind ? (j ? Math.floor(t.first / t.step) * t.step + j * t.step : t.first) : start + dx * j * t.step, top = t.hi[j]
      x.push(at); y.push(v)
      // Thinned out: the lowest and the highest of each group.
      if (top != null && top !== v) { x.push(at); y.push(top) }
    })
    add(x, y)
  }
  if (chartKind) { const a = traces[0]?.first ?? 0; return { all: out, x: [a, a + (p.history ?? 1024) - 1] } }
  return { all: out, x: traces.length ? [start, start + dx * Math.max(1, ...traces.map((t) => t.count - 1))] : null }
}

function marker(g: CanvasRenderingContext2D, x: number, y: number, how: string, size: number, back: string) {
  const r = size / 2
  g.beginPath()
  if (how === 'cross') { const d = r * 0.8; g.moveTo(x - d, y - d); g.lineTo(x + d, y + d); g.moveTo(x + d, y - d); g.lineTo(x - d, y + d); return g.stroke() }
  if (how === 'plus') { g.moveTo(x - r, y); g.lineTo(x + r, y); g.moveTo(x, y - r); g.lineTo(x, y + r); return g.stroke() }
  if (how === 'square') g.rect(x - r * 0.9, y - r * 0.9, r * 1.8, r * 1.8)
  else if (how === 'diamond') { g.moveTo(x, y - r * 1.2); g.lineTo(x + r * 1.2, y); g.lineTo(x, y + r * 1.2); g.lineTo(x - r * 1.2, y); g.closePath() }
  else if (how === 'triangle') { g.moveTo(x, y - r * 1.15); g.lineTo(x + r * 1.1, y + r * 0.85); g.lineTo(x - r * 1.1, y + r * 0.85); g.closePath() }
  else g.arc(x, y, r, 0, 7)
  if (how === 'ring') return g.stroke()
  g.fill()
  const ink = g.strokeStyle, w = g.lineWidth
  g.strokeStyle = back; g.lineWidth = 1; g.stroke()
  g.strokeStyle = ink; g.lineWidth = w
}
const dashOf = (c: { dash: string; width: number }) => { const w = Math.max(1, c.width); return { dash: [6 * w, 4 * w], dot: [1.2 * w, 2.6 * w], dashdot: [7 * w, 3 * w, 1.2 * w, 3 * w] }[c.dash] ?? [] }

/** Runs of points without a gap, in pixels. */
function runs(x: Nums, y: Nums, X: (v: number) => number, Y: (v: number) => number) {
  const out: [number, number][][] = []
  let run: [number, number][] | null = null
  x.forEach((v, j) => {
    const w = y[j], a = ok(v) ? X(v) : NaN, b = ok(w) ? Y(w) : NaN
    if (!Number.isFinite(a) || !Number.isFinite(b)) return void (run = null)
    if (!run) out.push((run = []))
    run.push([a, b])
  })
  return out
}
function path(g: CanvasRenderingContext2D, r: [number, number][], look: string) {
  r.forEach(([x, y], j) => {
    if (!j) return void g.lineTo(x, y)
    if (look === 'stairs') { g.lineTo(x, r[j - 1][1]); g.lineTo(x, y) }
    else if (look === 'smooth' && r.length < 4000) {
      const [a, b, c, d] = [r[j - 2] ?? r[j - 1], r[j - 1], r[j], r[j + 1] ?? r[j]]
      g.bezierCurveTo(b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6, c[0] - (d[0] - b[0]) / 6, c[1] - (d[1] - b[1]) / 6, x, y)
    } else g.lineTo(x, y)
  })
}

export function draw(g: CanvasRenderingContext2D, W: number, H: number, n: Node, chart: Trace[] | undefined, val: any, l: Look): Seen {
  // A plot put together by the Plot blocks says how it wants to look.
  const made = val && typeof val === 'object' && !Array.isArray(val) ? (val.plot as Props | undefined) : undefined
  const p = made ? dressedPlot(n.props, made) : n.props, base = p.theme === 'light' || p.theme === 'dark' ? themes[p.theme as 'light'] : own ?? themes[around], size = Math.max(7, Math.min(30, p.text ?? 11))
  const t = { ...base, back: p.back || base.back, grid: p.gridink || base.grid, text: p.ink || base.text }
  g.fillStyle = t.back
  g.fillRect(0, 0, W, H)
  g.font = `${size}px system-ui, sans-serif`
  g.lineJoin = 'round'
  const c: Ctx = { g, W, H, p, t, size, l }
  if (n.kind === 'intensity_graph') return grid(c, val)
  if (n.kind === 'stat_graph') return groups(c, val)
  const { all, x } = lines(made ? { ...n, props: p } : n, chart, val), shown = all.filter((q) => !q.c.hide)
  if (n.kind === 'xy_graph' && p.view === 'polar') return polar(c, all, shown)
  const s = cartesian(c, all, shown, x)
  if (made) notes(c, s, made)
  return s
}
/** The graph's own settings with what the plot says laid over them. */
function dressedPlot(own: Props, m: Props): Props {
  const p: Props = { ...own }, num = (v: any): v is number => typeof v === 'number' && Number.isFinite(v)
  for (const k of ['xlabel', 'ylabel'] as const) if (typeof m[k] === 'string' && m[k]) p[k] = m[k]
  if (num(m.xmin) && num(m.xmax)) { p.xauto = false; p.xmin = Math.min(m.xmin, m.xmax); p.xmax = Math.max(m.xmin, m.xmax); if (m.xmin > m.xmax) p.xrev = true }
  if (num(m.ymin) && num(m.ymax)) { p.auto = false; p.min = Math.min(m.ymin, m.ymax); p.max = Math.max(m.ymin, m.ymax); if (m.ymin > m.ymax) p.yrev = true }
  if (Array.isArray(m.names) && m.names.some((t: any) => t) && !p.names && !p.curves) p.names = m.names.map((t: any) => String(t ?? '').replaceAll(',', '‚')).join(', ')
  return p
}
/** A plot's title and the texts written into it. */
function notes({ g, t, size }: Ctx, s: Seen, m: Props) {
  g.fillStyle = t.text
  g.textBaseline = 'middle'
  if (typeof m.title === 'string' && m.title) { g.save(); g.font = `600 ${size + 2}px system-ui, sans-serif`; g.textAlign = 'center'; g.fillText(m.title, s.L + s.pw / 2, s.T + size + 2); g.restore() }
  g.textAlign = 'left'
  for (const [text, x, y, relative] of Array.isArray(m.texts) ? (m.texts as [string, number, number, boolean][]) : []) {
    if (!ok(x) || !ok(y)) continue
    const fx = relative || !s.x ? x : part(s.x, x), fy = relative || !s.y ? y : part(s.y, y)
    if (ok(fx) && ok(fy)) g.fillText(String(text), s.L + fx * s.pw, s.T + (1 - fy) * s.ph)
  }
}
type Theme = typeof themes.dark
interface Ctx { g: CanvasRenderingContext2D; W: number; H: number; p: Props; t: Theme; size: number; l: Look }

/** The names of the curves; gives back how much room it took at the top. */
function legend({ g, W, p, t, size }: Ctx, names: { text: string; colour: string; mark?: string }[], area?: { L: number; T: number; pw: number; ph: number }): number {
  const where = p.legend ?? 'top'
  if (where === 'none' || !names.length || (names.length < 2 && !names[0].text.trim())) return 0
  g.textAlign = 'left'
  g.textBaseline = 'middle'
  const row = size + 6, key = (x: number, y: number, q: (typeof names)[0]) => {
    g.fillStyle = q.colour
    if (q.mark === 'dot') { g.beginPath(); g.arc(x + 6, y, 3.6, 0, 7); g.fill() } else if (q.mark === 'box') g.fillRect(x + 1, y - 5, 10, 10); else g.fillRect(x, y - 1.2, 13, 2.4)
    g.fillStyle = t.text
    g.fillText(q.text, x + 18, y + 0.5)
  }
  if (where === 'top') {
    if (area) return 0
    let x = 10, y = 4 + row / 2
    for (const q of names.slice(0, 24)) {
      const w = g.measureText(q.text).width + 34
      if (x > 10 && x + w > W) { x = 10; y += row }
      key(x, y, q)
      x += w
    }
    return y + row / 2 - 2
  }
  if (!area) return 0
  const few = names.slice(0, Math.max(1, Math.floor(area.ph / row) - 1)), wide = Math.max(...few.map((q) => g.measureText(q.text).width)) + 30, high = few.length * row + 6
  const x = where[1] === 'r' ? area.L + area.pw - wide - 5 : area.L + 5, y = where[0] === 't' ? area.T + 5 : area.T + area.ph - high - 5
  g.fillStyle = rgba(/^#[0-9a-f]{6}$/i.test(t.back) ? t.back : '#000000', 0.82)
  g.fillRect(x, y, wide, high)
  few.forEach((q, k) => key(x + 6, y + 3 + row * (k + 0.5), q))
  return 0
}
function box({ g, t, size, W, H }: Ctx, x: number, y: number, rows: { text: string; colour?: string }[]) {
  const row = size + 5, wide = Math.max(...rows.map((r) => g.measureText(r.text).width + (r.colour ? 12 : 0))) + 14, high = rows.length * row + 7
  if (x + wide > W - 4) x -= wide + 24
  y = Math.max(2, Math.min(y, H - high - 2)); x = Math.max(2, x)
  g.fillStyle = rgba(/^#[0-9a-f]{6}$/i.test(t.back) ? t.back : '#000000', 0.92)
  g.strokeStyle = t.grid
  g.lineWidth = 1
  g.fillRect(x, y, wide, high); g.strokeRect(x + 0.5, y + 0.5, wide, high)
  g.textAlign = 'left'
  g.textBaseline = 'middle'
  rows.forEach((r, k) => {
    const at = y + 4 + row * (k + 0.5)
    if (r.colour) { g.fillStyle = r.colour; g.beginPath(); g.arc(x + 10, at, 3, 0, 7); g.fill() }
    g.fillStyle = k ? t.text : t.strong
    g.fillText(r.text, x + (r.colour ? 18 : 7), at)
  })
}

/** Axes and the grid behind the curves. */
function axes(c: Ctx, top: number, sx: Scale, sy: Scale, sr?: Scale | null, o: { xs?: string[]; right?: number } = {}) {
  const { g, W, H, p, t, size } = c
  const ly = label(p, 'y'), lx = label(p, 'x'), lr = label(p, 'r')
  const B = (p.xlabel ? size + 6 : 0) + size + 11, T = Math.max(8, top), ph = Math.max(10, H - T - B)
  const wide = (s: Scale, f: (v: number) => string) => Math.max(size * 1.6, ...marks(s, Math.max(2, ph / (size * 3.4))).map((v) => g.measureText(f(v)).width))
  const L = wide(sy, ly) + 12 + (p.ylabel ? size + 6 : 0), R = sr ? wide(sr, lr) + 12 + (p.rlabel ? size + 6 : 0) : 10 + (o.right ?? 0), pw = Math.max(10, W - L - R)
  const X = (v: number) => L + part(sx, v) * pw, Y = (v: number) => T + ph - part(sy, v) * ph
  g.lineWidth = 1
  g.strokeStyle = t.grid
  g.fillStyle = t.text
  g.textBaseline = 'middle'
  g.textAlign = 'right'
  g.beginPath()
  for (const v of marks(sy, Math.max(2, ph / (size * 3.4)))) { const y = Math.round(Y(v)) + 0.5; if (p.ygrid !== false) { g.moveTo(L, y); g.lineTo(L + pw, y) } g.fillText(ly(v), L - 6, y) }
  if (sr) { g.textAlign = 'left'; for (const v of marks(sr, Math.max(2, ph / (size * 3.4)))) g.fillText(lr(v), L + pw + 6, T + ph - part(sr, v) * ph) }
  g.textAlign = 'center'
  g.textBaseline = 'top'
  if (o.xs) {
    // Names under their places; every other one if they are too many.
    const each = Math.ceil(o.xs.length / Math.max(1, pw / Math.max(30, Math.max(...o.xs.map((s) => g.measureText(s).width)) + 8)))
    o.xs.forEach((s, k) => { if (k % each === 0) g.fillText(s, X(k), T + ph + 5) })
  } else {
    const at = marks(sx, Math.max(2, pw / (size * 7))), room = at.length > 1 ? Math.abs(X(at[1]) - X(at[0])) : pw, skip = Math.max(1, Math.ceil((Math.max(...at.map((v) => g.measureText(lx(v)).width)) + 8) / room))
    at.forEach((v, k) => { const x = Math.round(X(v)) + 0.5; if (p.xgrid !== false) { g.moveTo(x, T); g.lineTo(x, T + ph) } const s = lx(v); if (sx.log || k % skip === 0) g.fillText(s, Math.min(x, W - g.measureText(s).width / 2 - 2), T + ph + 5) })
  }
  if (p.xgrid === false) { g.moveTo(L, T + ph + 0.5); g.lineTo(L + pw, T + ph + 0.5) }
  if (p.ygrid === false) { g.moveTo(L + 0.5, T); g.lineTo(L + 0.5, T + ph) }
  g.stroke()
  if (p.xlabel) g.fillText(p.xlabel, L + pw / 2, H - size - 4)
  const side = (text: string, x: number) => { g.save(); g.translate(x, T + ph / 2); g.rotate(-Math.PI / 2); g.fillText(text, 0, 0); g.restore() }
  if (p.ylabel) side(p.ylabel, 4)
  if (sr && p.rlabel) side(p.rlabel, W - size - 4)
  return { L, T, pw, ph, X, Y }
}

function cartesian(c: Ctx, all: Line[], shown: Line[], xs: [number, number] | null): Seen {
  const { g, p, t, l } = c
  const span = (v: Iterable<number | null | undefined>, log: boolean): [number, number] | null => {
    let a = Infinity, b = -Infinity
    for (const q of v) if (ok(q) && (!log || q > 0)) { if (q < a) a = q; if (q > b) b = q }
    return b >= a ? [a, b] : null
  }
  const bars = shown.filter((q) => q.c.look === 'bars')
  if (p.stacked) {
    const up = new Map<number, number>(), down = new Map<number, number>()
    for (const q of bars) q.base = q.x.map((x, j) => { const y = q.y[j]; if (!ok(x) || !ok(y)) return 0; const m = y < 0 ? down : up, was = m.get(x) ?? 0; m.set(x, was + y); return was })
  }
  // Across.
  const xlog = !!p.xlog, room = bars.length || shown.some((q) => ['points', 'both', 'stem'].includes(q.c.look))
  let x = p.xauto === false ? [p.xmin ?? 0, p.xmax ?? 10] : (xs && !(xlog && xs[0] <= 0) ? xs : span(shown.flatMap((q) => q.x), xlog)) ?? [xlog ? 1 : 0, xlog ? 10 : 1]
  if (!(x[1] > x[0])) x = xlog ? [Math.abs(x[0]) / 2 || 1, Math.abs(x[0]) * 2 || 10] : [x[0] - 1, x[0] + 1]
  let gap = Infinity
  for (const q of bars) for (let j = 1; j < q.x.length; j++) gap = Math.min(gap, Math.abs((q.x[j] ?? 0) - (q.x[j - 1] ?? 0)) || Infinity)
  if (p.xauto !== false && room && !xlog && (!xs || bars.length)) { const m = bars.length ? (Number.isFinite(gap) ? gap * 0.55 : 0.6) : (x[1] - x[0]) * 0.02; x = [x[0] - m, x[1] + m] }
  // Up, on the left and on the right.
  const rise = (own: Line[], log: boolean, auto: boolean, a: number, b: number): [number, number] => {
    if (!auto) return b > a && (!log || a > 0) ? [a, b] : log ? [1, 10] : [a, a + 1]
    const stood = own.some((q) => ['bars', 'area', 'stem'].includes(q.c.look))
    const r = span((function* () { for (const q of own) for (let j = 0; j < q.y.length; j++) { const y = q.y[j]; if (!ok(y)) continue; const e = q.err?.[j] ?? 0; yield y + (q.base?.[j] ?? 0) + e; yield y + (q.base?.[j] ?? 0) - e } })(), log)
    if (!r) return log ? [1, 10] : [0, 1]
    let [lo, hi] = r
    if (log) return hi > lo ? [lo / 1.3, hi * 1.3] : [lo / 2, hi * 2]
    if (stood) { lo = Math.min(lo, 0); hi = Math.max(hi, 0) }
    const m = (hi - lo || Math.abs(hi) || 1) * 0.06
    return [stood && lo === 0 ? 0 : lo - m, stood && hi === 0 ? 0 : hi + m]
  }
  const left = shown.filter((q) => !q.c.right), right = shown.filter((q) => q.c.right)
  const [lo, hi] = rise(left.length ? left : shown, !!p.ylog, !!p.auto, p.min ?? 0, p.max ?? 10)
  const whole: { x: Scale; y: Scale } = { x: { lo: x[0], hi: x[1], log: xlog, rev: !!p.xrev }, y: { lo, hi, log: !!p.ylog, rev: !!p.yrev } }
  const sx = l.zoom ? { ...whole.x, lo: l.zoom.x0, hi: l.zoom.x1 } : whole.x, sy = l.zoom ? { ...whole.y, lo: l.zoom.lo, hi: l.zoom.hi } : whole.y
  let sr: Scale | null = null
  if (right.length) {
    const [a, b] = rise(right, !!p.rlog, p.rauto !== false, p.rmin ?? 0, p.rmax ?? 10)
    sr = { lo: a, hi: b, log: !!p.rlog }
    // Zoomed by as much as the left one.
    if (l.zoom) { const f = { ...sr }, w = { ...whole.y, rev: false }; sr = { ...sr, lo: value(f, part(w, sy.lo)), hi: value(f, part(w, sy.hi)) } }
  }
  const names = all.map((q) => ({ text: q.c.name || (all.length > 1 ? `Plot ${q.k}` : ''), colour: q.c.colour, mark: { points: 'dot', bars: 'box', area: 'box', band: 'box' }[q.c.look], hide: q.c.hide })).filter((q) => !q.hide)
  const { L, T, pw, ph, X, Y } = axes(c, legend(c, names) + 4, sx, sy, sr)
  const Yr = sr ? (v: number) => T + ph - part(sr!, v) * ph : Y

  g.save()
  g.beginPath()
  g.rect(L, T - 1, pw, ph + 2)
  g.clip()
  const zero = (q: Line) => { const s = q.c.right && sr ? sr : sy, f = q.c.right ? Yr : Y; return s.log ? T + ph : f(0) }
  shown.forEach((q, at) => {
    const { c: s } = q, up = s.right ? Yr : Y
    g.strokeStyle = g.fillStyle = s.colour
    g.lineWidth = s.width
    g.setLineDash(dashOf(s))
    const parts = q.x.length ? runs(q.x, q.y, X, up) : []
    if (s.look === 'bars') {
      const k = bars.indexOf(q), of = p.stacked ? 1 : bars.length
      const full = Number.isFinite(gap) ? (xlog ? pw / Math.max(1, q.x.length) : (gap / (sx.hi - sx.lo)) * pw) * 0.86 : 30, wide = Math.max(1, full / of - (of > 1 && full / of > 5 ? 1.5 : 0))
      q.x.forEach((v, j) => {
        const y = q.y[j]
        if (!ok(v) || !ok(y)) return
        const b = q.base?.[j] ?? 0, a = up(b + y), z = q.base ? up(b) : zero(q), left = X(v) - full / 2 + (p.stacked ? 0 : (k * full) / of) + (full / of - wide) / 2
        const top = Math.min(a, z), high = Math.abs(a - z), r = Math.min(3, wide / 3, high)
        g.beginPath()
        if (q.base) g.rect(left, top, wide, Math.max(0.5, high - 1.5)); else g.roundRect(left, top, wide, Math.max(0.5, high), a <= z ? [r, r, 0, 0] : [0, 0, r, r])
        g.fill()
      })
    } else if (s.look === 'stem') {
      const z = zero(q)
      g.beginPath()
      for (const r of parts) for (const [a, b] of r) { g.moveTo(a, z); g.lineTo(a, b) }
      g.stroke()
    } else if (s.look !== 'points') {
      if (s.look === 'area' || s.look === 'band') {
        const next = s.look === 'band' ? shown[at + 1] : null, z = zero(q)
        const other = next ? runs(next.x, next.y, X, next.c.right ? Yr : Y).flat().reverse() : null
        g.fillStyle = rgba(s.colour, 0.28)
        for (const r of next ? [parts.flat()] : parts) {
          if (!r.length) continue
          g.beginPath()
          path(g, r, s.look)
          if (other) path(g, other, 'line'); else { g.lineTo(r[r.length - 1][0], z); g.lineTo(r[0][0], z) }
          g.closePath()
          g.fill()
        }
        g.fillStyle = s.colour
      }
      g.beginPath()
      for (const r of parts) { g.moveTo(...r[0]); path(g, r, s.look) }
      g.stroke()
      // A point alone would not be seen.
      if (s.look !== 'both') for (const r of parts) if (r.length === 1) g.fillRect(r[0][0] - 1.5, r[0][1] - 1.5, 3, 3)
    }
    g.setLineDash([])
    if (q.err) {
      g.lineWidth = Math.max(1, s.width * 0.8)
      g.beginPath()
      q.x.forEach((v, j) => {
        const y = q.y[j], e = q.err![j], b = q.base?.[j] ?? 0
        if (!ok(v) || !ok(y) || !ok(e)) return
        const a = X(v), u = up(b + y + e), d = up(b + y - e), foot = Number.isFinite(d) ? d : T + ph
        g.moveTo(a, u); g.lineTo(a, foot); g.moveTo(a - 3.5, u); g.lineTo(a + 3.5, u); g.moveTo(a - 3.5, foot); g.lineTo(a + 3.5, foot)
      })
      if (s.look === 'bars') g.strokeStyle = t.strong
      g.stroke()
      g.strokeStyle = s.colour
    }
    if (['points', 'both', 'stem'].includes(s.look)) { g.lineWidth = Math.max(1, s.width); for (const r of parts) for (const [a, b] of r) marker(g, a, b, s.marker, s.size, t.back) }
  })
  g.restore()
  const area = { L, T, pw, ph }
  legend(c, names, area)
  pointer(c, area, shown, X, (q) => (q.c.right ? Yr : Y), (v) => label(p, 'x')(+v.toPrecision(6)))
  return { ...area, cursors: cursors(c, area, X, Y), x: sx, y: sy, fine: l.zoom && !xlog ? Math.max(1, (whole.x.hi - whole.x.lo) / (sx.hi - sx.lo)) : 1 }
}

export const cursorColours = ['#e0a800', '#d43030', '#1f9d55', '#8250df', '#0a84c4', '#c2410c', '#be185d', '#475569']
/** A graph's cursors, as the program left them: lines through a point, with its numbers. Gives where each is. */
function cursors({ g, p, t, size }: Ctx, { L, T, pw, ph }: { L: number; T: number; pw: number; ph: number }, X: (v: number) => number, Y: (v: number) => number) {
  const c: number[] = Array.isArray(p.cursorsNow) ? p.cursorsNow : [], out: { x: number; y: number }[] = []
  g.save()
  g.beginPath(); g.rect(L, T, pw, ph); g.clip()
  for (let k = 0; 1 + 3 * k + 2 < c.length; k++) {
    const vx = c[1 + 3 * k], vy = c[2 + 3 * k], x = X(vx), y = Y(vy), colour = cursorColours[k % cursorColours.length]
    out.push({ x: ok(vx) ? x : NaN, y })
    if (!ok(vx) || !ok(x)) continue
    g.strokeStyle = colour
    g.lineWidth = c[0] === k ? 1.6 : 1
    g.beginPath(); g.moveTo(x, T); g.lineTo(x, T + ph)
    if (ok(y)) { g.moveTo(L, y); g.lineTo(L + pw, y) }
    g.stroke()
    if (ok(y)) { g.fillStyle = t.back; g.fillRect(x - 4, y - 4, 8, 8); g.strokeRect(x - 4, y - 4, 8, 8) }
    const text = `${k}: ${+vx.toPrecision(6)}${ok(vy) ? `, ${+vy.toPrecision(6)}` : ''}`, w = g.measureText(text).width + 8, left = x + w + 6 > L + pw ? x - w - 4 : x + 4, top = T + 3 + k * (size + 7)
    g.fillStyle = colour; g.fillRect(left, top, w, size + 5)
    g.fillStyle = '#ffffff'; g.textAlign = 'left'; g.textBaseline = 'middle'; g.fillText(text, left + 4, top + (size + 5) / 2)
  }
  g.restore()
  return out
}

/** The box being drawn, or what the curves are under the pointer. */
function pointer(c: Ctx, { L, T, pw, ph }: { L: number; T: number; pw: number; ph: number }, shown: Line[], X: (v: number) => number, up: (q: Line) => (v: number) => number, lx: (v: number) => string) {
  const { g, p, t, l } = c, m = l.mouse
  if (l.from && m) {
    g.fillStyle = '#4fb3ff30'
    g.strokeStyle = '#4fb3ff'
    g.lineWidth = 1
    g.fillRect(l.from.x, l.from.y, m.x - l.from.x, m.y - l.from.y)
    return g.strokeRect(l.from.x, l.from.y, m.x - l.from.x, m.y - l.from.y)
  }
  if (!m || p.reading === false || m.x < L || m.x > L + pw || m.y < T || m.y > T + ph) return
  const found: { q: Line; j: number; d: number }[] = []
  for (const q of shown) {
    let best = -1, d = Infinity
    const Y = up(q)
    q.x.forEach((v, j) => { const y = q.y[j]; if (!ok(v) || !ok(y)) return; const e = Math.abs(X(v) - m.x) + Math.abs(Y(y + (q.base?.[j] ?? 0)) - m.y) * 0.05; if (e < d) { d = e; best = j } })
    if (best >= 0) found.push({ q, j: best, d })
  }
  if (!found.length) return
  const near = found.reduce((a, b) => (b.d < a.d ? b : a)), at = near.q.x[near.j]!, x = X(at)
  if (x < L - 1 || x > L + pw + 1) return
  g.strokeStyle = rgba(/^#[0-9a-f]{6}$/i.test(t.text) ? t.text : '#888888', 0.6)
  g.lineWidth = 1
  g.setLineDash([3, 3])
  g.beginPath(); g.moveTo(x, T); g.lineTo(x, T + ph); g.stroke()
  g.setLineDash([])
  const same = found.filter((f) => Math.abs(X(f.q.x[f.j]!) - x) < 12).slice(0, 12)
  for (const f of same) { const y = up(f.q)(f.q.y[f.j]! + (f.q.base?.[f.j] ?? 0)); if (y >= T - 1 && y <= T + ph + 1) { g.fillStyle = f.q.c.colour; g.strokeStyle = t.back; g.lineWidth = 2; g.beginPath(); g.arc(X(f.q.x[f.j]!), y, 4.5, 0, 7); g.fill(); g.stroke() } }
  const say = (v: number) => tag(+v.toPrecision(5))
  box(c, x + 12, m.y - 10, [{ text: `${p.xlabel || 'X'}: ${lx(at)}` }, ...same.map((f) => ({ text: `${f.q.c.name ? `${f.q.c.name}: ` : ''}${say(f.q.y[f.j]!)}${ok(f.q.err?.[f.j]) ? ` ± ${say(f.q.err![f.j]!)}` : ''}`, colour: f.q.c.colour }))])
}

function polar(c: Ctx, all: Line[], shown: Line[]): Seen {
  const { g, W, H, p, t, size } = c
  const top = legend(c, all.filter((q) => !q.c.hide).map((q) => ({ text: q.c.name || (all.length > 1 ? `Plot ${q.k}` : ''), colour: q.c.colour })))
  let lo = 0, hi = -Infinity
  for (const q of shown) for (const y of q.y) if (ok(y)) { lo = Math.min(lo, y); hi = Math.max(hi, y) }
  if (!p.auto) [lo, hi] = [p.min ?? 0, p.max ?? 10]
  if (!(hi > lo)) hi = lo + 1
  const cx = W / 2, cy = top + (H - top) / 2, R = Math.max(10, Math.min(W / 2, (H - top) / 2) - size * 2)
  const at = (deg: number, r: number): [number, number] => { const a = (deg * Math.PI) / 180, d = ((r - lo) / (hi - lo)) * R; return [cx + d * Math.cos(a), cy - d * Math.sin(a)] }
  g.strokeStyle = t.grid
  g.fillStyle = t.text
  g.lineWidth = 1
  g.textAlign = 'center'
  g.textBaseline = 'middle'
  for (let a = 0; a < 360; a += 30) {
    g.beginPath(); g.moveTo(cx, cy); g.lineTo(...at(a, hi)); g.stroke()
    const [x, y] = [cx + (R + size * 1.3) * Math.cos((a * Math.PI) / 180), cy - (R + size) * Math.sin((a * Math.PI) / 180)]
    g.fillText(p.radians ? ['0', 'π/6', 'π/3', 'π/2', '2π/3', '5π/6', 'π', '7π/6', '4π/3', '3π/2', '5π/3', '11π/6'][a / 30] : `${a}°`, x, y)
  }
  const rings = ticks(lo, hi, 4).filter((v) => v > lo)
  for (const v of rings) { g.beginPath(); g.arc(cx, cy, ((v - lo) / (hi - lo)) * R, 0, 7); g.stroke() }
  g.beginPath(); g.arc(cx, cy, R, 0, 7); g.stroke()
  g.save()
  g.beginPath(); g.arc(cx, cy, R + 4, 0, 7); g.clip()
  for (const q of shown) {
    const s = q.c, pts = q.x.map((x, j) => (ok(x) && ok(q.y[j]) ? at(p.radians ? (x * 180) / Math.PI : x, q.y[j]!) : null))
    g.strokeStyle = g.fillStyle = s.colour
    g.lineWidth = s.width
    if (s.look !== 'points') {
      g.setLineDash(dashOf(s))
      g.beginPath()
      let on = false
      for (const q of pts) { if (!q) { on = false; continue } if (s.look === 'stem' || s.look === 'bars') { g.moveTo(cx, cy); g.lineTo(...q) } else if (on) g.lineTo(...q); else g.moveTo(...q); on = true }
      if (s.look === 'area') { g.fillStyle = rgba(s.colour, 0.28); g.fill(); g.fillStyle = s.colour }
      g.stroke()
      g.setLineDash([])
    }
    if (['points', 'both', 'stem'].includes(s.look)) for (const q of pts) if (q) marker(g, q[0], q[1], s.marker, s.size, t.back)
  }
  g.restore()
  g.fillStyle = t.text
  g.textAlign = 'left'
  for (const v of rings) g.fillText(label(p, 'y')(v), at(75, v)[0] + 3, at(75, v)[1])
  return { L: 0, T: 0, pw: W, ph: H, fine: 1 }
}

// ---------------------------------------------------------------- Maps

const stops: Record<string, string[]> = {
  viridis: ['#440154', '#472d7b', '#3b528b', '#2c728e', '#21918c', '#28ae80', '#5ec962', '#addc30', '#fde725'],
  blue: ['#0b1f3f', '#0f4a96', '#1b64be', '#338ced', '#6aabf1', '#9dc8f7', '#e6f1fe'],
  heat: ['#120606', '#5c0f12', '#a81f17', '#dd4a1c', '#f58a25', '#fcc75a', '#fff6d5'],
  grey: ['#101010', '#f4f4f4'],
  split: ['#1b64be', '#6aabf1', '#efefef', '#f09a94', '#c22f35'],
}
/** 256 colours, each as red, green, blue. */
export function shades(name: string): number[][] {
  const s = (stops[name] ?? stops.viridis).map((h) => [1, 3, 5].map((k) => parseInt(h.slice(k, k + 2), 16)))
  return Array.from({ length: 256 }, (_, k) => { const f = (k / 255) * (s.length - 1), a = Math.min(s.length - 2, Math.floor(f)); return s[a].map((v, q) => Math.round(v + (s[a + 1][q] - v) * (f - a))) })
}
interface Grid { z: Nums[]; nx: number; ny: number; lo: number; hi: number }

function grid(c: Ctx, v: Grid | undefined): Seen {
  const { g, W, H, p, t, size, l } = c, view = p.view ?? 'heat', none = !v?.z?.length || !v.z[0].length
  let lo = p.auto === false ? p.min ?? 0 : v?.lo ?? 0, hi = p.auto === false ? p.max ?? 10 : v?.hi ?? 1
  if (!(hi > lo)) { lo -= 0.5; hi = lo + 1 }
  if (p.map === 'split' && p.auto !== false) { hi = Math.max(Math.abs(lo), Math.abs(hi)); lo = -hi }
  const map = shades(p.map ?? 'viridis'), ink = (z: number) => map[Math.max(0, Math.min(255, Math.round(((z - lo) / (hi - lo)) * 255)))], css = (z: number) => `rgb(${ink(z)})`
  const nx = v?.nx ?? 1, ny = v?.ny ?? 1, z = v?.z ?? []
  const range = (a: string, n: number): [number, number] => (p[`${a}auto`] === false ? [p[`${a}min`] ?? 0, p[`${a}max`] ?? n] : [0, Math.max(1, n - 1)])
  const [x0, x1] = range('x', nx), [y0, y1] = p.yspan ? [p.ymin ?? 0, p.ymax ?? ny] : [0, Math.max(1, ny - 1)]
  if (view === 'surface' || view === 'waterfall') { if (!none) solid(c, z, lo, hi, css, view, [x0, x1], [y0, y1]); return { L: 0, T: 0, pw: W, ph: H, fine: 1 } }

  const barw = p.scale === false ? 0 : 16 + Math.max(...ticks(lo, hi, 5).map((q) => g.measureText(tag(q)).width)) + 16
  // Half a cell more at each end, as each is drawn about its place.
  const mx = (x1 - x0) / Math.max(1, nx - 1) / 2, my = (y1 - y0) / Math.max(1, ny - 1) / 2
  const whole = { x: { lo: x0 - mx, hi: x1 + mx, rev: !!p.xrev }, y: { lo: y0 - my, hi: y1 + my, rev: !!p.yrev } }
  const sx: Scale = l.zoom ? { ...whole.x, lo: l.zoom.x0, hi: l.zoom.x1 } : whole.x, sy: Scale = l.zoom ? { ...whole.y, lo: l.zoom.lo, hi: l.zoom.hi } : whole.y
  const a = axes(c, 8, sx, sy, null, { right: barw }), { L, T, pw, ph, X, Y } = a
  const rows = z.length, cols = rows ? z[0].length : 0
  if (!none) {
    g.save()
    g.beginPath(); g.rect(L, T, pw, ph); g.clip()
    const cell = document.createElement('canvas')
    cell.width = cols; cell.height = rows
    const cg = cell.getContext('2d')!, im = cg.createImageData(cols, rows)
    z.forEach((r, j) => r.forEach((q, k) => { if (!ok(q)) return; const at = 4 * ((rows - 1 - j) * cols + k), [cr, cgr, cb] = ink(q); im.data[at] = cr; im.data[at + 1] = cgr; im.data[at + 2] = cb; im.data[at + 3] = view === 'contour' ? 70 : 255 }))
    cg.putImageData(im, 0, 0)
    g.imageSmoothingEnabled = !!p.blend
    const [xa, xb, ya, yb] = [X(whole.x.lo), X(whole.x.hi), Y(whole.y.hi), Y(whole.y.lo)]
    g.save()
    g.translate(xa, ya); g.scale(Math.sign(xb - xa) || 1, Math.sign(yb - ya) || 1)
    g.drawImage(cell, 0, 0, Math.abs(xb - xa), Math.abs(yb - ya))
    g.restore()
    if (view === 'contour' || p.contours) {
      const px = (k: number) => X(x0 + ((x1 - x0) * k) / Math.max(1, cols - 1)), py = (j: number) => Y(y0 + ((y1 - y0) * j) / Math.max(1, rows - 1))
      const count = Math.max(1, Math.min(40, p.levels ?? 10))
      g.lineWidth = 1.3
      for (let q = 1; q <= count; q++) {
        const at = lo + ((hi - lo) * q) / (count + 1)
        g.strokeStyle = view === 'contour' ? css(at) : rgba('#ffffff', 0.7)
        g.beginPath()
        for (let j = 0; j + 1 < rows; j++) for (let k = 0; k + 1 < cols; k++) {
          const e = [[z[j][k], k, j], [z[j][k + 1], k + 1, j], [z[j + 1][k + 1], k + 1, j + 1], [z[j + 1][k], k, j + 1]] as [number | null, number, number][]
          if (e.some((s) => !ok(s[0]))) continue
          const cut: [number, number][] = []
          for (let s = 0; s < 4; s++) { const [a, b] = [e[s], e[(s + 1) % 4]]; if (a[0]! < at !== b[0]! < at) { const f = (at - a[0]!) / (b[0]! - a[0]!); cut.push([px(a[1] + (b[1] - a[1]) * f), py(a[2] + (b[2] - a[2]) * f)]) } }
          for (let s = 0; s + 1 < cut.length; s += 2) { g.moveTo(...cut[s]); g.lineTo(...cut[s + 1]) }
        }
        g.stroke()
      }
    }
    g.restore()
  }
  if (barw) {
    const x = L + pw + 12
    for (let k = 0; k < ph; k++) { g.fillStyle = css(hi - ((hi - lo) * k) / ph); g.fillRect(x, T + k, 12, 1.5) }
    g.fillStyle = t.text
    g.textAlign = 'left'
    g.textBaseline = 'middle'
    for (const q of ticks(lo, hi, Math.max(2, ph / (size * 4)))) g.fillText(tag(q), x + 17, T + ph - ((q - lo) / (hi - lo)) * ph)
  }
  const m = l.mouse
  if (l.from) pointer(c, a, [], X, () => Y, String)
  else if (m && !none && p.reading !== false && m.x >= L && m.x <= L + pw && m.y >= T && m.y <= T + ph) {
    const vx = value(sx, (m.x - L) / pw), vy = value(sy, (T + ph - m.y) / ph), k = Math.round(((vx - x0) / (x1 - x0)) * (cols - 1)), j = Math.round(((vy - y0) / (y1 - y0)) * (rows - 1)), q = z[j]?.[k]
    if (ok(q)) box(c, m.x + 14, m.y - 8, [{ text: tag(+q.toPrecision(5)) }, { text: `${p.xlabel || 'X'}: ${tag(+vx.toPrecision(4))}` }, { text: `${p.ylabel || 'Y'}: ${tag(+vy.toPrecision(4))}` }])
  }
  return { L, T, pw, ph, x: sx, y: sy, fine: 1 }
}

/** A surface seen from the side, or its rows one behind the other. */
function solid(c: Ctx, z: Nums[], lo: number, hi: number, css: (v: number) => string, view: string, xs: [number, number], ys: [number, number]) {
  const { g, W, H, p, t, l, size } = c, rows = z.length, cols = z[0].length
  const { a, b } = l.spin, ca = Math.cos(a), sa = Math.sin(a), cb = Math.cos(b), sb = Math.sin(b), tall = 0.62
  // Its corners stay in the frame, with room for the names, however it is turned.
  const S = Math.max(20, Math.min((W - 96) / 1.42, (H - 64) / (1.42 * Math.abs(sb) + tall * Math.abs(cb))))
  // x and y from -½ to ½, up from 0 to 1.
  const at = (x: number, y: number, u: number): [number, number] => { const q = x * sa + y * ca; return [W / 2 + (x * ca - y * sa) * S, H / 2 - 8 - (q * sb + (u - 0.5) * tall * cb) * S] }
  const far = (x: number, y: number) => x * sa + y * ca
  const px = (k: number) => (cols > 1 ? k / (cols - 1) - 0.5 : 0), py = (j: number) => (rows > 1 ? j / (rows - 1) - 0.5 : 0), up = (v: number) => Math.max(0, Math.min(1, (v - lo) / (hi - lo)))
  // The floor and the two walls behind.
  const bx = far(0.5, 0) > 0 ? 0.5 : -0.5, by = far(0, 0.5) > 0 ? 0.5 : -0.5
  g.strokeStyle = t.grid
  g.lineWidth = 1
  g.beginPath()
  const seg = (p: [number, number], q: [number, number]) => { g.moveTo(...p); g.lineTo(...q) }
  for (let k = 0; k <= 4; k++) {
    const f = k / 4 - 0.5, u = k / 4
    seg(at(f, -0.5, 0), at(f, 0.5, 0)); seg(at(-0.5, f, 0), at(0.5, f, 0))
    seg(at(-0.5, by, u), at(0.5, by, u)); seg(at(f, by, 0), at(f, by, 1)); seg(at(bx, -0.5, u), at(bx, 0.5, u)); seg(at(bx, f, 0), at(bx, f, 1))
  }
  g.stroke()
  g.fillStyle = t.text
  g.textAlign = 'center'
  g.textBaseline = 'middle'
  // Each edge has its numbers on its own side, so that they do not meet at the corner in front.
  const out = (x: number, y: number, text: string, mid: [number, number]) => { const [a, b] = at(x, y, 0), side = Math.sign(mid[0] - W / 2) || 1; g.textAlign = side < 0 ? 'right' : 'left'; g.fillText(text, a + side * 7, b + size * 0.8) }
  for (const f of [0, 0.5, 1]) { out(f - 0.5, -by, tag(+(xs[0] + (xs[1] - xs[0]) * f).toPrecision(3)), at(0, -by, 0)); out(-bx, f - 0.5, tag(+(ys[0] + (ys[1] - ys[0]) * f).toPrecision(3)), at(-bx, 0, 0)) }
  g.textAlign = 'center'
  if (p.xlabel) { const [x, y] = at(0, -by * 1.32, 0); g.fillText(p.xlabel, x, y + size) }
  if (p.ylabel) { const [x, y] = at(-bx * 1.36, 0, 0); g.fillText(p.ylabel, x, y + size) }
  for (const v of ticks(lo, hi, 4)) { const [x, y] = at(bx, -by, up(v)); g.textAlign = x < W / 2 ? 'right' : 'left'; g.fillText(tag(v), x + (x < W / 2 ? -5 : 5), y) }

  if (view === 'waterfall') {
    const order = Array.from({ length: rows }, (_, j) => j).sort((i, j) => far(0, py(j)) - far(0, py(i)))
    for (const j of order) {
      const r = z[j].map((v, k) => (ok(v) ? at(px(k), py(j), up(v)) : null)).filter((q) => !!q)
      if (r.length < 2) continue
      g.beginPath()
      r.forEach((q) => g.lineTo(...q)); g.lineTo(...at(0.5, py(j), 0)); g.lineTo(...at(-0.5, py(j), 0)); g.closePath()
      g.fillStyle = rgba(/^#[0-9a-f]{6}$/i.test(t.back) ? t.back : '#000000', 0.88); g.fill()
      g.beginPath(); r.forEach((q) => g.lineTo(...q))
      g.strokeStyle = css(lo + ((hi - lo) * j) / Math.max(1, rows - 1)); g.lineWidth = 1.4; g.stroke()
    }
    return
  }
  // Farthest first; coarser than the data when there is a lot of it.
  const sk = Math.max(1, Math.ceil(cols / 90)), sj = Math.max(1, Math.ceil(rows / 90)), face: { d: number; q: [number, number][]; v: number }[] = []
  for (let j = 0; j + sj < rows; j += sj) for (let k = 0; k + sk < cols; k += sk) {
    const e = [[j, k], [j, k + sk], [j + sj, k + sk], [j + sj, k]] as const, v = e.map(([j, k]) => z[j][k])
    if (!v.every(ok)) continue
    face.push({ d: far(px(k + sk / 2), py(j + sj / 2)), v: (v as number[]).reduce((a, b) => a + b) / 4, q: e.map(([j, k]) => at(px(k), py(j), up(z[j][k]!))) })
  }
  face.sort((a, b) => b.d - a.d)
  g.lineWidth = 0.6
  const mesh = face.length < 2500
  for (const f of face) {
    g.beginPath(); f.q.forEach((q) => g.lineTo(...q)); g.closePath()
    g.fillStyle = css(f.v); g.fill()
    g.strokeStyle = mesh ? 'rgba(0,0,0,.35)' : css(f.v); g.stroke()
  }
}

// ---------------------------------------------------------------- Groups

interface Group { n: number; mean: number | null; sd: number | null; q: Nums; reach: Nums; out: Nums; bins: number[]; fine: number[]; data: Nums }
interface Groups { groups: Group[]; lo: number | null; hi: number | null }

/** A bell of a few bins laid over each, so that chance does not make spikes. */
function smooth(v: number[]) {
  const bell = [0.06, 0.12, 0.2, 0.24, 0.2, 0.12, 0.06]
  return v.map((_, j) => bell.reduce((s, b, k) => s + b * (v[j + k - 3] ?? 0), 0))
}
function groups(c: Ctx, v: Groups | undefined): Seen {
  const { g, W, H, p, t, size, l } = c, view = p.view ?? 'histogram', all = v?.groups ?? [], area = { L: 0, T: 0, pw: W, ph: H, fine: 1 }
  const colour = (k: number) => curve(p, k).colour, name = (k: number, or: string) => curve(p, k).name || or
  const say = (x: number | null | undefined) => (ok(x) ? tag(+x.toPrecision(5)) : '–'), m = l.mouse
  const cats = list(p.cats), cat = (k: number) => cats[k] || String(k)

  if (view === 'pie' || view === 'donut') {
    const d = (all[0]?.data ?? []).map((x) => (ok(x) && x > 0 ? x : 0)), sum = d.reduce((a, b) => a + b, 0)
    const top = legend(c, d.map((_, k) => ({ text: cat(k), colour: colour(k), mark: 'box' }))), cx = W / 2, cy = top + (H - top) / 2, R = Math.max(10, Math.min(W, H - top) / 2 - 12)
    let a = -Math.PI / 2, tip = -1
    d.forEach((x, k) => {
      if (!sum || !x) return
      const b = a + (x / sum) * 2 * Math.PI, mid = (a + b) / 2, inner = view === 'donut' ? R * 0.58 : 0
      if (m) { const dx = m.x - cx, dy = m.y - cy, r = Math.hypot(dx, dy); let w = Math.atan2(dy, dx); if (w < -Math.PI / 2) w += 2 * Math.PI; if (r <= R && r >= inner && w >= a && w < b) tip = k }
      g.beginPath(); g.arc(cx, cy, R, a, b); if (inner) g.arc(cx, cy, inner, b, a, true); else g.lineTo(cx, cy); g.closePath()
      g.fillStyle = colour(k); g.fill(); g.strokeStyle = t.back; g.lineWidth = 2; g.stroke()
      if (b - a > 0.28) { const r = inner ? (R + inner) / 2 : R * 0.68; g.fillStyle = '#ffffff'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(`${Math.round((x / sum) * 100)} %`, cx + r * Math.cos(mid), cy + r * Math.sin(mid)) }
      a = b
    })
    if (view === 'donut' && sum) { g.fillStyle = t.strong; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(say(sum), cx, cy) }
    if (tip >= 0 && m) box(c, m.x + 14, m.y - 8, [{ text: cat(tip) }, { text: `${say(d[tip])} (${((d[tip] / sum) * 100).toFixed(1)} %)`, colour: colour(tip) }])
    return area
  }

  const series = all.map((_, k) => ({ text: name(k, all.length > 1 ? `Plot ${k}` : ''), colour: colour(k), mark: 'box' }))
  if (view === 'radar') {
    const top = legend(c, series), count = Math.max(3, ...all.map((q) => q.data.length)), cx = W / 2, cy = top + (H - top) / 2, R = Math.max(10, Math.min(W / 2 - size * 4, (H - top) / 2 - size * 2))
    let [lo, hi] = p.auto === false ? [p.min ?? 0, p.max ?? 10] : [Math.min(0, v?.lo ?? 0), v?.hi ?? 1]
    if (!(hi > lo)) hi = lo + 1
    const at = (k: number, f: number): [number, number] => { const a = (k / count) * 2 * Math.PI - Math.PI / 2; return [cx + R * f * Math.cos(a), cy + R * f * Math.sin(a)] }
    g.strokeStyle = t.grid; g.lineWidth = 1; g.fillStyle = t.text; g.textBaseline = 'middle'
    for (let r = 1; r <= 4; r++) { g.beginPath(); for (let k = 0; k < count; k++) g.lineTo(...at(k, r / 4)); g.closePath(); g.stroke() }
    for (let k = 0; k < count; k++) { g.beginPath(); g.moveTo(cx, cy); g.lineTo(...at(k, 1)); g.stroke(); const [x, y] = at(k, 1 + (size * 1.1) / R); g.textAlign = Math.abs(x - cx) < 4 ? 'center' : x < cx ? 'right' : 'left'; g.fillText(cat(k), x, y) }
    all.forEach((q, k) => { g.beginPath(); q.data.forEach((x, j) => g.lineTo(...at(j, Math.max(0, ((x ?? lo) - lo) / (hi - lo))))); g.closePath(); g.fillStyle = rgba(colour(k), 0.2); g.fill(); g.strokeStyle = colour(k); g.lineWidth = curve(p, k).width; g.stroke() })
    return area
  }

  const auto = p.auto !== false, fixed: [number, number] = [p.min ?? 0, (p.max ?? 10) > (p.min ?? 0) ? p.max ?? 10 : (p.min ?? 0) + 1]
  const pad = (lo: number, hi: number, zero: boolean): [number, number] => { if (zero) { lo = Math.min(0, lo); hi = Math.max(0, hi) } const m = (hi - lo || 1) * 0.06; return [zero && lo === 0 ? 0 : lo - m, zero && hi === 0 ? 0 : hi + m] }
  if (view === 'histogram') {
    const lo = v?.lo ?? 0, top = v?.hi ?? 1, hi = top > lo ? top : lo + 1, bins = all[0]?.bins.length ?? 1, w = (hi - lo) / bins
    const [a, b] = auto ? pad(0, Math.max(1, ...all.flatMap((q) => q.bins)), true) : fixed
    const sx = { lo: lo - w * 0.3, hi: hi + w * 0.3 }, sy = { lo: a, hi: b }, told = p.stats !== false && W > size * 26 ? Math.min(3, all.length) * (size * 9.5 + 6) + 4 : 0, s = axes(c, legend(c, series) + 4, sx, sy, null, { right: told })
    g.save(); g.beginPath(); g.rect(s.L, s.T, s.pw, s.ph); g.clip()
    const z = s.Y(Math.max(0, a)), one = all.length === 1
    all.forEach((q, k) => {
      q.bins.forEach((n, j) => { const x = s.X(lo + j * w), x2 = s.X(lo + (j + 1) * w), y = s.Y(n); g.fillStyle = one ? colour(k) : rgba(colour(k), 0.5); g.beginPath(); const r = Math.min(3, (x2 - x) / 3, Math.max(0, z - y)); g.roundRect(x + 0.7, y, Math.max(1, x2 - x - 1.4), Math.max(0, z - y), [r, r, 0, 0]); g.fill() })
      // The normal curve of the same mean, spread and count.
      if (p.normal && ok(q.mean) && ok(q.sd) && q.sd > 0) {
        g.beginPath()
        for (let j = 0; j <= 200; j++) { const x = sx.lo + ((sx.hi - sx.lo) * j) / 200; g.lineTo(s.X(x), s.Y(((q.n * w) / (q.sd * Math.sqrt(2 * Math.PI))) * Math.exp(-((x - q.mean) ** 2) / (2 * q.sd * q.sd)))) }
        g.strokeStyle = one ? t.strong : colour(k); g.lineWidth = 1.8; g.stroke()
      }
    })
    g.restore()
    const j = m && m.x >= s.L && m.x <= s.L + s.pw && m.y >= s.T && m.y <= s.T + s.ph ? Math.floor((value(sx, (m.x - s.L) / s.pw) - lo) / w) : -1
    if (j >= 0 && j < bins && all.length) box(c, m!.x + 14, m!.y - 8, [{ text: `${say(lo + j * w)} to ${say(lo + (j + 1) * w)}` }, ...all.slice(0, 10).map((q, k) => ({ text: String(q.bins[j]), colour: colour(k) }))])
    if (told) all.slice(0, 3).forEach((q, k) => box({ ...c, W: Infinity }, s.L + s.pw + 8 + k * (size * 9.5 + 6), s.T, [{ text: name(k, 'Statistics'), ...(one ? {} : { colour: colour(k) }) }, { text: `n = ${q.n}` }, { text: `mean = ${say(q.mean)}` }, { text: `σ = ${say(q.sd)}` }, { text: `median = ${say(q.q[2])}` }]))
    return { ...area, L: s.L, T: s.T, pw: s.pw, ph: s.ph }
  }
  if (view === 'columns' || view === 'rows') {
    const count = Math.max(1, ...all.map((q) => q.data.length)), flat = all.flatMap((q) => q.data).filter(ok), [a, b] = auto ? pad(Math.min(...flat, 0), Math.max(...flat, flat.length ? 0 : 1), true) : fixed
    const per = Math.max(1, all.length), top = legend(c, series) + 4
    if (view === 'columns') {
      const s = axes(c, top, { lo: -0.5, hi: count - 0.5 }, { lo: a, hi: b }, null, { xs: Array.from({ length: count }, (_, k) => cat(k)) }), wide = (s.pw / count) * 0.8, z = s.Y(Math.max(a, Math.min(b, 0)))
      all.forEach((q, k) => q.data.forEach((x, j) => { if (!ok(x)) return; const y = s.Y(Math.max(a, Math.min(b, x))), left = s.X(j) - wide / 2 + (k * wide) / per, w = Math.max(1, wide / per - 1.5); g.fillStyle = colour(k); g.beginPath(); g.roundRect(left, Math.min(y, z), w, Math.abs(z - y), y <= z ? [3, 3, 0, 0] : [0, 0, 3, 3]); g.fill(); if (p.numbers && w > size * 1.6) { const up = y <= z, inside = up ? y - size - 3 < s.T : y + size + 3 > s.T + s.ph; g.fillStyle = inside ? '#fff' : t.strong; g.textAlign = 'center'; g.textBaseline = up !== inside ? 'bottom' : 'top'; g.fillText(say(x), left + w / 2, y + (up !== inside ? -2 : 3)) } }))
      return { ...area, L: s.L, T: s.T, pw: s.pw, ph: s.ph }
    }
    const names = Array.from({ length: count }, (_, k) => cat(k)), L = Math.max(...names.map((s) => g.measureText(s).width)) + 14, B = size + 12, pw = Math.max(10, W - L - 14), ph = Math.max(10, H - top - B)
    const sx = { lo: a, hi: b }, X = (x: number) => L + part(sx, Math.max(a, Math.min(b, x))) * pw, each = ph / count, wide = each * 0.8
    g.strokeStyle = t.grid; g.fillStyle = t.text; g.lineWidth = 1; g.textAlign = 'center'; g.textBaseline = 'top'; g.beginPath()
    for (const x of ticks(a, b, Math.max(2, pw / (size * 7)))) { const at = Math.round(X(x)) + 0.5; g.moveTo(at, top); g.lineTo(at, top + ph); g.fillText(label(p, 'y')(x), at, top + ph + 5) }
    g.stroke(); g.textAlign = 'right'; g.textBaseline = 'middle'
    names.forEach((s, j) => g.fillText(s, L - 7, top + each * (j + 0.5)))
    all.forEach((q, k) => q.data.forEach((x, j) => { if (!ok(x)) return; const z = X(0), at = X(x), y = top + each * j + (each - wide) / 2 + (k * wide) / per; g.fillStyle = colour(k); g.beginPath(); g.roundRect(Math.min(z, at), y, Math.abs(at - z), Math.max(1, wide / per - 1.5), x >= 0 ? [0, 3, 3, 0] : [3, 0, 0, 3]); g.fill(); if (p.numbers) { g.fillStyle = t.strong; g.textAlign = x >= 0 ? 'left' : 'right'; g.fillText(say(x), at + (x >= 0 ? 4 : -4), y + wide / per / 2) } }))
    return area
  }
  // Boxes and violins: a group each.
  const [a, b] = auto ? pad(v?.lo ?? 0, v?.hi ?? 1, false) : fixed, s = axes(c, 8, { lo: -0.5, hi: Math.max(1, all.length) - 0.5 }, { lo: a, hi: b }, null, { xs: all.map((_, k) => name(k, String(k))) })
  const wide = Math.min(80, (s.pw / Math.max(1, all.length)) * 0.6), peak = Math.max(1e-9, ...all.map((q) => Math.max(...smooth(q.fine)) / Math.max(1, q.n)))
  g.save(); g.beginPath(); g.rect(s.L, s.T, s.pw, s.ph); g.clip()
  all.forEach((q, k) => {
    const x = s.X(k), Y = s.Y, [, q1, mid, q3] = q.q
    if (!ok(q1) || !ok(mid) || !ok(q3)) return
    g.strokeStyle = colour(k); g.fillStyle = rgba(colour(k), 0.3); g.lineWidth = 1.6
    if (view === 'violin') {
      const lo = v!.lo!, step = ((v!.hi! > lo ? v!.hi! : lo + 1) - lo) / q.fine.length, soft = smooth(q.fine), half = soft.map((n) => ((n / Math.max(1, q.n) / peak) * wide) / 2), some = half.map((h, j) => [h, lo + (j + 0.5) * step] as const).filter((h) => h[0] > 0.2)
      g.beginPath(); some.forEach(([h, y]) => g.lineTo(x + h, Y(y))); [...some].reverse().forEach(([h, y]) => g.lineTo(x - h, Y(y))); g.closePath(); g.fill(); g.stroke()
      g.fillStyle = colour(k); g.fillRect(x - 3, Y(q3), 6, Math.max(1, Y(q1) - Y(q3)))
      g.fillStyle = t.strong; g.beginPath(); g.arc(x, Y(mid), 3.4, 0, 7); g.fill()
      return
    }
    const [lo, hi] = q.reach as number[]
    g.beginPath(); g.moveTo(x, Y(hi)); g.lineTo(x, Y(q3)); g.moveTo(x, Y(q1)); g.lineTo(x, Y(lo)); g.moveTo(x - wide / 4, Y(hi)); g.lineTo(x + wide / 4, Y(hi)); g.moveTo(x - wide / 4, Y(lo)); g.lineTo(x + wide / 4, Y(lo)); g.stroke()
    g.beginPath(); g.roundRect(x - wide / 2, Y(q3), wide, Math.max(1, Y(q1) - Y(q3)), 3); g.fill(); g.stroke()
    g.lineWidth = 2.4; g.beginPath(); g.moveTo(x - wide / 2, Y(mid)); g.lineTo(x + wide / 2, Y(mid)); g.stroke(); g.lineWidth = 1.2
    if (ok(q.mean)) marker(g, x, Y(q.mean), 'plus', 8, t.back)
    for (const o of q.out) if (ok(o)) marker(g, x, Y(o), 'ring', 5, t.back)
  })
  g.restore()
  const k = m && m.x > s.L && m.x < s.L + s.pw && m.y > s.T && m.y < s.T + s.ph ? Math.round(value({ lo: -0.5, hi: all.length - 0.5 }, (m.x - s.L) / s.pw)) : -1, q = all[k]
  if (q) box(c, m!.x + 14, m!.y - 20, [{ text: name(k, `Group ${k}`), colour: colour(k) }, { text: `n = ${q.n}` }, { text: `median = ${say(q.q[2])}` }, { text: `quartiles = ${say(q.q[1])}, ${say(q.q[3])}` }, { text: `mean = ${say(q.mean)}, σ = ${say(q.sd)}` }])
  return { ...area, L: s.L, T: s.T, pw: s.pw, ph: s.ph }
}
