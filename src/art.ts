// Controls and indicators that are drawn: one drawing for the Front Panel, the
// palette and the menus alike. Colours are CSS, so they follow the theme, and
// `--tone` is the control's own colour.
export const safe = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)
const FACE = 'var(--face, var(--paper, light-dark(#fbfcfd, #3a4148)))', EDGE = 'var(--rim, light-dark(#8a96a4, #6a747e))', INK = 'var(--ink, light-dark(#1d232b, #e6e9ed))', DIM = 'var(--soft, light-dark(#ccd3db, #454d55))', DARK = '#23282e', W = '#fff'
const tone = (c: string) => `var(--tone, ${c})`
const RED = tone('#cf2e2e'), GREEN = tone('#28a859'), GLOW = tone('#35d667'), AMBER = tone('#f0a800'), BLUE = 'var(--tone, var(--accent, #1668c7))', DEEP = '#0003'
const paint = (fill: string, line = 'none', w = 1, more = '') => `style="fill:${fill};stroke:${line};stroke-width:${w};${more}"`
const C = (x: number, y: number, r: number, fill: string, line?: string, w?: number, more?: string) => `<circle cx="${x}" cy="${y}" r="${r}" ${paint(fill, line, w, more)}/>`
const R = (x: number, y: number, w: number, h: number, round: number, fill: string, line?: string, lw?: number, more?: string) => `<rect x="${x}" y="${y}" width="${Math.max(0, w)}" height="${Math.max(0, h)}" rx="${round}" ${paint(fill, line, lw, more)}/>`
const P = (d: string, fill: string, line?: string, w?: number, more = '') => `<path d="${d}" ${paint(fill, line, w, `stroke-linecap:round;stroke-linejoin:round;${more}`)}/>`
const T = (s: string, x: number, y: number, size: number, fill = INK, weight = 700, fit = 0) => `<text x="${x}" y="${y}" ${fit && s.length * size * 0.68 > fit ? `textLength="${fit}" lengthAdjust="spacingAndGlyphs"` : ''} style="font:${weight} ${size}px system-ui, sans-serif;text-anchor:middle;fill:${fill}">${safe(s)}</text>`
const G = (move: string, s: string) => `<g transform="${move}">${s}</g>`
const shine = (x: number, y: number, rx: number, ry: number) => `<ellipse cx="${x}" cy="${y}" rx="${rx}" ry="${ry}" style="fill:#fff;opacity:.35"/>`
const glow = (c: string) => `filter:drop-shadow(0 0 5px ${c})`
const eight = (r: number, x = 50, y = 50) => 'M' + Array.from({ length: 8 }, (_, k) => { const a = (Math.PI / 4) * k + Math.PI / 8; return `${(x + r * Math.cos(a)).toFixed(2)} ${(y + r * Math.sin(a)).toFixed(2)}` }).join('L') + 'z'
const spot = (x: number, y: number, r: number, a: number): [number, number] => [+(x + r * Math.cos((a * Math.PI) / 180)).toFixed(2), +(y + r * Math.sin((a * Math.PI) / 180)).toFixed(2)]
const arc = (x: number, y: number, r: number, from: number, to: number) => { const [a, b] = spot(x, y, r, from), [c, d] = spot(x, y, r, to); return `M${a} ${b}A${r} ${r} 0 ${to - from > 180 ? 1 : 0} 1 ${c} ${d}` }

/** A Boolean: the size of its drawing, and the drawing. */
type Flag = [w: number, h: number, draw: (on: boolean, text: string) => string]
export const flags: Record<string, Flag> = {
  // Buttons that stop
  stop_round: [100, 100, (on, t) => C(50, 50, 46, FACE, EDGE, 2) + G(`translate(0 ${on ? 2 : 0})`, C(50, 50, 36, RED, '#0004', 2) + (on ? C(50, 50, 36, DEEP) : shine(50, 30, 22, 9)) + T(t || 'STOP', 50, 57, 19, W, 800, 60))],
  stop_sign: [100, 100, (on, t) => P(eight(48), RED, '#0005', 1) + P(eight(43), on ? DEEP : 'none', W, 3) + T(t || 'STOP', 50, 59, 25, W, 800, 72)],
  stop_emergency: [100, 100, (on, t) => R(3, 3, 94, 94, 8, '#f6c700', '#a58300', 2) + T('EMERGENCY', 50, 15, 9.5, '#1d1d1d', 800) + T(t || 'STOP', 50, 94, 10, '#1d1d1d', 800, 80) + C(50, 51, 34, '#0003') + C(50, on ? 51 : 48, on ? 30 : 32, RED, '#0006', 2) + (on ? C(50, 51, 30, DEEP) : shine(50, 30, 18, 7)) + P('M38 41A15 15 0 0 1 60 37M62 55A15 15 0 0 1 40 59', 'none', W, 3.5) + P('M56 33L62 37L57 42zM44 63L38 59L43 54z', W)],
  stop_mushroom: [110, 100, (on, t) => R(20, 74, 70, 16, 4, '#5c6773', DARK, 1.5) + R(41, on ? 58 : 46, 28, 30, 2, '#9aa5b1', DARK, 1.5) + G(`translate(0 ${on ? 13 : 0})`, P('M9 48C9 22 30 10 55 10S101 22 101 48C101 54 97 56 92 56H18C13 56 9 54 9 48z', RED, '#0006', 2) + shine(48, 22, 24, 6) + T(t || 'STOP', 55, 46, 18, W, 800, 76))],
  stop_lighted: [100, 74, (on, t) => R(2, 2, 96, 70, 8, '#38414d', '#14171b', 2) + R(10, 10, 80, 54, 5, RED, '#0006', 1.5, on ? glow('#ff5a5a') : 'filter:brightness(.62)') + R(14, 13, 72, 14, 4, '#ffffff2e') + T(t || 'STOP', 50, 45, 22, W, 800, 70)],
  stop_key: [74, 74, (on) => R(3, 3, 68, 68, 10, FACE, EDGE, 2, on ? '' : 'filter:drop-shadow(0 2px 1px #0004)') + (on ? R(3, 3, 68, 68, 10, '#0001') : '') + R(23, 23, 28, 28, 3, RED)],
  stop_pill: [140, 50, (on, t) => R(2, 3, 136, 44, 22, RED, '#0004', 1.5) + (on ? R(2, 3, 136, 44, 22, DEEP) : R(16, 7, 108, 10, 5, '#ffffff35')) + R(22, 17, 16, 16, 2, W) + T(t || 'Stop', 82, 32, 20, W, 700, 74)],
  stop_line: [130, 50, (on, t) => R(3, 3, 124, 44, 8, on ? RED : 'transparent', RED, 3) + R(20, 18, 14, 14, 2, on ? W : RED) + T(t || 'Stop', 78, 32, 20, on ? W : RED, 700, 74)],
  stop_hazard: [150, 70, (on, t) => R(6, 6, 138, 58, 3, RED, '#f6c700', 11) + R(6, 6, 138, 58, 3, 'none', '#1d1d1d', 11, 'stroke-dasharray:9 9') + (on ? R(12, 12, 126, 46, 0, DEEP) : '') + T(t || 'STOP', 75, 45, 27, W, 800, 112)],
  stop_cross: [100, 100, (on) => C(50, 50, 45, RED, '#0004', 2) + (on ? C(50, 50, 45, DEEP) : shine(50, 24, 26, 10)) + P('M34 34L66 66M66 34L34 66', 'none', W, 10)],
  stop_hand: [100, 100, (on) => P(eight(48), RED, '#0005', 1) + P(eight(43), on ? DEEP : 'none', W, 2.5) + P('M37 55V31M46 50V24M55 50V26M64 53V33', 'none', W, 7) + P('M33.500 52H67.500V60C67.500 72 60 79 50 79C42 79 38 74 34 67L25 55C27 50 31 51 33.500 55z', W, W, 2)],
  stop_start: [140, 54, (on, t) => R(2, 2, 136, 50, 8, on ? RED : GREEN, '#0005', 2) + R(8, 6, 124, 12, 5, '#ffffff30') + (on ? R(20, 19, 17, 17, 2, W) : P('M21 17V38L39 27.500z', W)) + T(on ? 'STOP' : t || 'START', 86, 35, 21, W, 800, 84)],
  // Other buttons and switches
  start: [100, 100, (on) => C(50, 50, 46, FACE, EDGE, 2) + C(50, 50, 37, GREEN, '#0004', 2) + (on ? C(50, 50, 37, DEEP) : shine(50, 28, 22, 8)) + P('M40 32V68L70 50z', W, W, 3)],
  power: [100, 100, (on) => C(50, 50, 46, '#2b3036', '#14171b', 3) + C(50, 50, 38, on ? '#1d2226' : '#3a4148') + P(`${arc(50, 52, 19, -52, 232)}M50 26V47`, 'none', on ? GLOW : '#8a96a4', 6, on ? glow(GLOW) : '')],
  arrow: [100, 70, (on, t) => R(3, 3, 94, 64, 9, FACE, EDGE, 2) + (on ? R(3, 3, 94, 64, 9, '#0002') : '') + P(t ? 'M62 24L82 35L62 46z' : 'M34 18L70 35L34 52z', BLUE) + (t ? T(t, 34, 41, 16, INK, 600, 48) : '')],
  touch: [100, 80, (on, t) => R(3, 3, 94, 74, 12, '#1b2026', on ? GLOW : '#4b555f', 3, on ? glow(GLOW) : '') + T(t || (on ? 'ON' : 'OFF'), 50, 48, 21, on ? GLOW : '#aab3bc', 700, 78)],
  segment: [140, 50, (on) => R(3, 3, 134, 44, 8, DIM, EDGE, 2) + R(on ? 70 : 6, 6, 64, 38, 6, on ? GREEN : FACE, '#0003', 1) + T('Off', 38, 31, 17, on ? INK : INK, 600) + T('On', 102, 31, 17, on ? W : INK, 600)],
  key: [100, 100, (on) => T('OFF', 20, 15, 13) + T('ON', 82, 15, 13) + C(50, 56, 40, '#9aa5b1', '#5c6773', 3) + C(50, 56, 29, '#dfe4ea', '#8a96a4', 2) + G(`rotate(${on ? 42 : -42} 50 56)`, R(45, 20, 10, 56, 4, '#38414d') + C(50, 24, 12, '#c9a227', '#7d6310', 2) + C(50, 21, 4, DARK))],
  rotary: [100, 100, (on) => T('OFF', 19, 17, 13) + T('ON', 83, 17, 13, on ? GREEN : INK) + C(50, 57, 38, '#2b3036', '#14171b', 2) + G(`rotate(${on ? 42 : -42} 50 57)`, P('M41 90V32L50 22L59 32V90z', '#5c6773', '#14171b', 2) + P('M50 28V48', 'none', on ? GLOW : W, 4))],
  breaker: [70, 110, (on) => R(3, 3, 64, 104, 5, 'light-dark(#eef1f4, #3a4148)', EDGE, 2) + R(20, 26, 30, 58, 4, DARK) + R(23, on ? 29 : 57, 24, 24, 3, on ? GREEN : '#8a96a4', '#0005', 1.5) + T('ON', 35, 19, 11) + T('OFF', 35, 100, 11)],
  dip: [100, 60, (on) => R(3, 3, 94, 54, 4, '#b3282d', '#6d1417', 2) + R(18, 14, 64, 32, 3, '#5d1013') + R(on ? 52 : 21, 17, 27, 26, 2, W, '#0003', 1) + T(on ? 'ON' : 'OFF', on ? 35 : 65, 34.5, 11, W)],
  wall: [80, 110, (on) => R(3, 3, 74, 104, 8, 'light-dark(#fbfcfd, #4a525a)', EDGE, 2) + C(40, 14, 3, EDGE) + C(40, 96, 3, EDGE) + R(25, 27, 30, 56, 3, DIM, EDGE, 1.5) + R(27, on ? 29 : 55, 26, 26, 2, 'light-dark(#fff, #6a747e)', '#0004', 1) + (on ? R(34, 72, 12, 5, 2, GREEN) : '')],
  lever: [90, 110, (on) => R(12, 62, 66, 42, 7, '#5c6773', DARK, 2) + R(28, 76, 34, 12, 6, DARK) + G(`rotate(${on ? 32 : -32} 45 82)`, R(40, 28, 10, 56, 4, '#c9d0d8', '#6d757d', 1.5) + C(45, 22, 14, on ? GREEN : RED, '#0005', 1.5) + shine(42, 16, 6, 4))],
  // Lamps and signs
  jewel: [90, 90, (on) => C(45, 45, 41, '#c9d0d8', '#6d757d', 2) + C(45, 45, 32, on ? AMBER : '#5b4a20', '#0006', 2, on ? glow(AMBER) : '') + P('M45 13V77M13 45H77M23 23L67 67M67 23L23 67', 'none', '#ffffff30', 2) + shine(38, 29, 13, 7)],
  bulb: [90, 110, (on) => (on ? P('M45 1V8M8 40H1M82 40H89M17 12L12 7M73 12L78 7', 'none', AMBER, 4) : '') + P('M45 12C26 12 17 26 17 41C17 56 32 61 33 78H57C58 61 73 56 73 41C73 26 64 12 45 12z', on ? '#ffd84a' : DIM, EDGE, 2, on ? glow('#ffd84a') : '') + P('M37 77L34 48L41 54L45 47L49 54L56 48L53 77', 'none', on ? '#a36a00' : '#8a96a4', 2) + R(33, 80, 24, 7, 3, '#8a96a4') + R(33, 89, 24, 7, 3, '#8a96a4') + R(38, 98, 14, 7, 3, '#5c6773')],
  beacon: [100, 100, (on) => (on ? P('M12 32L2 27M12 50H1M88 32L98 27M88 50H99M50 9V1', 'none', RED, 5) : '') + P('M23 74V46A27 28 0 0 1 77 46V74z', on ? RED : '#7a3b3b', '#0006', 2, on ? glow('#ff5a5a') : '') + shine(40, 34, 8, 11) + R(14, 74, 72, 18, 4, '#38414d', '#14171b', 2)],
  bar_led: [130, 40, (on) => R(3, 3, 124, 34, 8, '#38414d', '#14171b', 2) + R(11, 11, 108, 18, 5, on ? GLOW : '#2b4b36', 'none', 0, on ? glow(GLOW) : '') + R(15, 13, 100, 5, 2, '#ffffff35')],
  diamond: [90, 90, (on) => P('M45 4L86 45L45 86L4 45z', on ? GLOW : '#2b4b36', '#a9b4c0', 4, on ? glow(GLOW) : '') + P('M45 16L30 31', 'none', '#ffffff80', 5)],
  arrow_led: [100, 80, (on) => P('M5 27H52V6L95 40L52 74V53H5z', on ? GLOW : '#2b4b36', '#a9b4c0', 4, on ? glow(GLOW) : '')],
  tick: [90, 90, (on) => C(45, 45, 40, on ? '#28a859' : '#cf2e2e', '#0004', 2) + P(on ? 'M26 46L40 60L65 32' : 'M31 31L59 59M59 31L31 59', 'none', W, 9)],
  verdict: [130, 50, (on, t) => R(3, 3, 124, 44, 6, on ? '#28a859' : '#cf2e2e', '#0004', 2) + T(on ? t || 'PASS' : 'FAIL', 65, 33, 24, W, 800, 104)],
  warning: [100, 90, (on) => P('M50 8L94 82H6z', on ? AMBER : DIM, on ? '#7d5700' : EDGE, 5, on ? glow(AMBER) : '') + P('M50 34V56', 'none', on ? '#2b1f00' : EDGE, 8) + C(50, 69, 4.5, on ? '#2b1f00' : EDGE)],
  traffic: [60, 120, (on) => R(4, 3, 52, 114, 12, '#2b3036', '#14171b', 2) + C(30, 24, 14, on ? '#4a2020' : '#ff4136', '#0006', 1.500, on ? '' : glow('#ff4136')) + C(30, 60, 14, '#4a3c14', '#0006', 1.5) + C(30, 96, 14, on ? '#35d667' : '#1d3d28', '#0006', 1.5, on ? glow('#35d667') : '')],
  valve: [110, 90, (on) => P('M4 60H16M94 60H106', 'none', EDGE, 10) + P('M14 40V80L55 60zM96 40V80L55 60z', on ? GREEN : DIM, INK, 2.5) + P('M55 60V28', 'none', INK, 4) + P('M35 28A20 20 0 0 1 75 28z', on ? GREEN : DIM, INK, 2.5)],
  pump: [100, 100, (on) => P('M50 12H96V32H70', DIM, INK, 2.5) + C(48, 52, 38, on ? GREEN : DIM, INK, 3) + P('M30 26V78L84 52z', on ? '#ffffffd0' : '#ffffff70', INK, 2.5) + P('M26 88L16 98H80L70 88', DIM, INK, 2.5)],
  fan: [100, 100, (on) => R(3, 3, 94, 94, 10, FACE, EDGE, 2) + C(50, 50, 41, DIM, EDGE, 1.500) + `<g${on ? ' class="turning"' : ''}>` + [0, 120, 240].map((a) => G(`rotate(${a} 50 50)`, P('M50 50C34 40 34 16 52 13C68 18 64 38 50 50z', on ? BLUE : '#8a96a4', '#0004', 1))).join('') + '</g>' + C(50, 50, 8, '#38414d')],
  heater: [100, 90, (on) => R(3, 22, 94, 46, 6, FACE, EDGE, 2) + P('M10 45H20L27 32L39 58L51 32L63 58L75 32L82 45H90', 'none', on ? '#ff5a1f' : '#8a96a4', 5, on ? glow('#ff5a1f') : '') + (on ? P('M30 16Q25 11 30 6M50 16Q45 11 50 6M70 16Q65 11 70 6', 'none', '#ff5a1f', 3) : '')],
}
/** With words of one's own on it. */
export const worded = new Set(['stop', 'stop_round', 'stop_sign', 'stop_emergency', 'stop_mushroom', 'stop_lighted', 'stop_pill', 'stop_line', 'stop_hazard', 'stop_start', 'arrow', 'touch', 'verdict', 'button', 'lamp', 'round', 'check'])

/** What a number is drawn from: how far it is along its range, and as text. */
export interface Level { f: number; shown: string; min: number; max: number; at: number; items: string[] }
/** `pull`: how a control is dragged, across or up between two places, or round a middle. */
type Pull = { way: 'across' | 'up'; a: number; b: number } | { way: 'round'; x: number; y: number; from: number; sweep: number }
type Scale = [w: number, h: number, draw: (q: Level) => string, pull?: Pull]
const segments: Record<string, string> = { 0: 'abcdef', 1: 'bc', 2: 'abged', 3: 'abgcd', 4: 'fgbc', 5: 'afgcd', 6: 'afgedc', 7: 'abc', 8: 'abcdefg', 9: 'abcdfg', '-': 'g', E: 'afged', e: 'afged', A: 'abcefg', B: 'cdefg', C: 'afed', D: 'bcdeg', F: 'afeg', a: 'abcefg', b: 'cdefg', c: 'afed', d: 'bcdeg', f: 'afeg' }
const parts: Record<string, string> = { a: 'M5 2H21', b: 'M23 4V20', c: 'M23 24V40', d: 'M5 42H21', e: 'M3 24V40', f: 'M3 4V20', g: 'M5 22H21' }
function seven(s: string) {
  const cells: string[] = []
  for (const c of s) c === '.' && cells.length ? (cells[cells.length - 1] += C(28.5, 42, 2.5, tone('#ff4136'))) : cells.push(Object.entries(parts).map(([k, d]) => P(d, 'none', segments[c]?.includes(k) ? tone('#ff4136') : '#3a1a18', 4)).join(''))
  const wide = cells.length * 33, k = Math.min(1, 180 / Math.max(1, wide))
  return G(`translate(${190 - wide * k} ${30 - 22 * k}) scale(${k})`, cells.map((c, j) => G(`translate(${j * 33} 0)`, c)).join(''))
}
const zone = (f: number) => (f > 0.85 ? '#e53b3b' : f > 0.65 ? '#f0b400' : '#35c45f')
const lamps = 14, lit = (k: number, f: number) => (k + 0.5) / lamps <= f
const ends = (q: Level) => [q.min, (q.min + q.max) / 2, q.max].map((v) => String(+v.toPrecision(3)))
const round: Pull = { way: 'round', x: 50, y: 50, from: -225, sweep: 270 }
const star = (x: number) => 'M' + Array.from({ length: 10 }, (_, k) => spot(x, 19, k % 2 ? 6.5 : 15, -90 + 36 * k).join(' ')).join('L') + 'z'
export const scales: Record<string, Scale> = {
  // To set a number
  pot: [100, 96, (q) => Array.from({ length: 11 }, (_, k) => P(`M${spot(50, 50, 40, -225 + 27 * k).join(' ')}L${spot(50, 50, k % 5 ? 44 : 47, -225 + 27 * k).join(' ')}`, 'none', INK, k % 5 ? 1.2 : 2.2)).join('') + C(50, 50, 34, '#2b3036', '#14171b', 2) + G(`rotate(${-135 + 270 * q.f} 50 50)`, P('M42 80V24L50 12L58 24V80z', '#5c6773', '#14171b', 1.5) + P('M50 19V44', 'none', W, 3)), round],
  ringknob: [100, 96, (q) => Array.from({ length: 21 }, (_, k) => C(...spot(50, 50, 43, -225 + 13.5 * k), 2.6, k / 20 <= q.f + 1e-9 && q.f > 0 ? BLUE : DIM)).join('') + C(50, 50, 32, FACE, EDGE, 2, 'filter:drop-shadow(0 2px 2px #0004)') + C(...spot(50, 50, 22, -225 + 270 * q.f), 4.5, BLUE), round],
  bigdial: [100, 96, (q) => P(arc(50, 50, 40, -225, 45), 'none', DIM, 10) + (q.f > 0.001 ? P(arc(50, 50, 40, -225, -225 + 270 * q.f), 'none', BLUE, 10) : '') + C(...spot(50, 50, 40, -225 + 270 * q.f), 8, W, EDGE, 1.5) + T(q.shown, 50, 56, 18, INK, 700, 56), round],
  fader: [80, 190, (q) => { const y = 170 - 150 * q.f; return R(36, 14, 8, 162, 4, DARK) + Array.from({ length: 11 }, (_, k) => P(`M${k % 5 ? 20 : 14} ${20 + 15 * k}H28M52 ${20 + 15 * k}H${k % 5 ? 60 : 66}`, 'none', EDGE, 1.5)).join('') + R(18, y - 14, 44, 28, 4, '#5c6773', '#14171b', 2) + R(20, y - 12, 40, 7, 2, '#ffffff35') + P(`M20 ${y}H60`, 'none', tone(W), 3) }, { way: 'up', a: 170, b: 20 }],
  wedge: [180, 70, (q) => P('M8 60L172 60V8z', DIM, EDGE, 1.500) + P(`M8 60L${8 + 164 * q.f} 60V${60 - 52 * q.f}z`, BLUE) + R(4 + 164 * q.f, 4, 8, 60, 3, FACE, EDGE, 1.5), { way: 'across', a: 8, b: 172 }],
  blocks: [190, 46, (q) => Array.from({ length: 10 }, (_, k) => R(4 + 18.4 * k, 6, 15, 34, 3, (k + 0.5) / 10 <= q.f ? BLUE : DIM, EDGE, 1)).join(''), { way: 'across', a: 4, b: 186 }],
  wheel: [80, 130, (q) => R(14, 6, 52, 118, 8, '#38414d', '#14171b', 2) + Array.from({ length: 13 }, (_, k) => { const a = ((k + 1 - ((q.f * 60) % 1)) / 13 - 0.5) * Math.PI, y = 65 + 54 * Math.sin(a); return P(`M20 ${y}H60`, 'none', `rgba(255,255,255,${(0.75 * Math.cos(a) + 0.08).toFixed(2)})`, 1 + 3 * Math.cos(a)) }).join('') + P('M4 65L12 60V70zM76 65L68 60V70z', BLUE), { way: 'up', a: 118, b: 12 }],
  stars: [170, 38, (q) => [0, 1, 2, 3, 4].map((k) => P(star(18 + 33.500 * k), k + 0.5 <= q.f * 5 ? tone('#f0a800') : DIM, EDGE, 1)).join(''), { way: 'across', a: -15.5, b: 152 }],
  // To show a number
  seven: [200, 64, (q) => R(1, 1, 198, 62, 6, '#170b0b', '#000', 2) + G('translate(0 2)', seven(q.shown))],
  hleds: [200, 56, (q) => R(2, 2, 196, 34, 5, '#1b2026', '#000', 1.5) + Array.from({ length: lamps }, (_, k) => R(8 + 13.300 * k, 8, 10.500, 22, 2, lit(k, q.f) ? zone(k / (lamps - 1)) : '#343c44')).join('') + ends(q).map((s, k) => T(s, [12, 100, 186][k], 51, 11, INK, 500)).join('')],
  vleds: [80, 200, (q) => R(8, 2, 34, 196, 5, '#1b2026', '#000', 1.5) + Array.from({ length: lamps }, (_, k) => R(14, 182 - 13.300 * k, 22, 10.500, 2, lit(k, q.f) ? zone(k / (lamps - 1)) : '#343c44')).join('') + ends(q).map((s, k) => T(s, 62, [194, 104, 14][k], 11, INK, 500)).join('')],
  ringgauge: [100, 96, (q) => P(arc(50, 50, 40, -225, 45), 'none', DIM, 9) + (q.f > 0.001 ? P(arc(50, 50, 40, -225, -225 + 270 * q.f), 'none', BLUE, 9) : '') + T(q.shown, 50, 57, 20, INK, 700, 58)],
  zones: [120, 80, (q) => P(arc(60, 66, 50, -180, -71), 'none', '#35c45f', 11, 'stroke-linecap:butt') + P(arc(60, 66, 50, -69, -30), 'none', '#f0b400', 11, 'stroke-linecap:butt') + P(arc(60, 66, 50, -28, 0), 'none', '#e53b3b', 11, 'stroke-linecap:butt') + G(`rotate(${-90 + 180 * q.f} 60 66)`, P('M57 66L60 22L63 66z', INK)) + C(60, 66, 7, INK) + ends(q).map((s, k) => T(s, [12, 60, 108][k], [78, 32, 78][k], 9, INK, 500)).filter((_, k) => k !== 1).join('')],
  pie: [100, 100, (q) => C(50, 50, 44, DIM, EDGE, 2) + (q.f >= 0.999 ? C(50, 50, 42, BLUE) : q.f > 0.001 ? P(`M50 50L50 8${arc(50, 50, 42, -90, -90 + 360 * q.f).replace(/^M\S+ [^A]+/, '')}z`, BLUE) : '') + T(`${Math.round(q.f * 100)}%`, 50, 57, 20, INK, 800)],
  battery: [160, 74, (q) => R(3, 6, 140, 62, 9, FACE, INK, 4) + R(145, 24, 11, 26, 3, INK) + R(10, 13, 126 * q.f, 48, 4, q.f < 0.2 ? '#e53b3b' : q.f < 0.4 ? '#f0b400' : tone('#35c45f')) + T(`${Math.round(q.f * 100)}%`, 73, 46, 24, INK, 700)],
  signal: [110, 80, (q) => [0, 1, 2, 3, 4].map((k) => R(6 + 20.500 * k, 62 - 13 * k, 15, 14 + 13 * k, 3, q.f > 0 && (k + 0.5) / 5 <= q.f ? BLUE : DIM, EDGE, 1)).join('')],
  compass: [110, 110, (q) => C(55, 55, 51, FACE, EDGE, 3) + ['N', 'E', 'S', 'W'].map((s, k) => T(s, ...((([x, y]) => [x, y + 5]) (spot(55, 55, 40, -90 + 90 * k)) as [number, number]), 14, k ? INK : '#cf2e2e')).join('') + G(`rotate(${360 * q.f} 55 55)`, P('M55 24L62 55H48z', tone('#cf2e2e')) + P('M55 86L62 55H48z', '#8a96a4')) + C(55, 55, 4, INK)],
  flask: [100, 130, (q) => { const y = 118 - 72 * q.f, side = (v: number) => 12 + (32 * (112 - Math.min(112, v))) / 66; return (q.f > 0 ? P(`M${side(y)} ${y}H${100 - side(y)}L88 112Q88 118 82 118H18Q12 118 12 112z`, tone('#2f8fd8')) : '') + P('M40 8V44L10 108Q8 120 18 120H82Q92 120 90 108L60 44V8M34 8H66', 'none', INK, 3.5) + [0.25, 0.5, 0.75].map((f) => P(`M${100 - side(118 - 72 * f) - 14} ${118 - 72 * f}h9`, 'none', INK, 1.500)).join('') }],
  silo: [90, 130, (q) => R(14, 14, 62, 86, 3, FACE, INK, 3) + R(17, 97 - 80 * q.f, 56, 80 * q.f, 0, tone('#c98a2b')) + P('M14 100L38 118V126H52V118L76 100z', '#9aa5b1', INK, 3) + P('M14 14L45 3L76 14z', '#9aa5b1', INK, 3)],
  // One of several
  selector: [150, 120, (q) => { const n = q.items.length, step = n > 1 ? Math.min(60, 200 / (n - 1)) : 0, a = (k: number) => -90 + (k - (n - 1) / 2) * step; return q.items.map((s, k) => { const [x, y] = spot(75, 74, 46, a(k)); return T(s, x + 12 * Math.cos((a(k) * Math.PI) / 180), y + 4, 11, k === q.at ? BLUE : INK, k === q.at ? 800 : 500, 44) }).join('') + q.items.map((_, k) => P(`M${spot(75, 74, 35, a(k)).join(' ')}L${spot(75, 74, 40, a(k)).join(' ')}`, 'none', INK, 2)).join('') + C(75, 74, 31, '#2b3036', '#14171b', 2) + G(`rotate(${a(q.at) + 90} 75 74)`, P('M68 100V52L75 44L82 52V100z', '#5c6773', '#14171b', 1.5) + P('M75 50V66', 'none', W, 3)) }],
}
/** Where a drag has brought it, from 0 to 1. */
export function pulled(p: Pull, x: number, y: number, now: number): number {
  const keep = (v: number) => Math.min(1, Math.max(0, v))
  if (p.way !== 'round') return keep(((p.way === 'up' ? y : x) - p.a) / (p.b - p.a))
  let a = (Math.atan2(y - p.y, x - p.x) * 180) / Math.PI - p.from
  if (a >= 180 + p.sweep / 2) a -= 360
  // Past either end it stays there instead of jumping to the other.
  const to = keep(a / p.sweep)
  return Math.abs(to - now) < 0.6 ? to : now
}
/** As a picture of 32 by 32. */
export function small(style: string): string | undefined {
  const a = flags[style], b = scales[style]
  if (!a && !b) return
  const [w, h] = a ?? b, inside = a ? a[2](!style.startsWith('stop') && style !== 'start', '') : b[2]({ f: 0.6, shown: '6.4', min: 0, max: 10, at: 1, items: ['1', '2', '3'] })
  return `<svg x="1" y="1" width="30" height="30" viewBox="0 0 ${w} ${h}">${inside}</svg>`
}
