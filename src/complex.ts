// Complex numbers as they are typed: "3 + 4i", "2-j", "1e-3". Kept in the
// program as texts, as the engine writes them.
const n = String.raw`(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?`
const form = new RegExp(`^(?:([+-]?${n})(?![\\d.eij]))?(?:([+-]?)(${n})?[ij])?$`, 'i')
/** As it is kept, or nothing if it is not a number. */
export function readComplex(text: string): string | undefined {
  // "3 4i" is no number.
  if (/[\d.]\s+[\d.]/.test(text)) return
  const s = text.replace(/\s+/g, '').replace(/−/g, '-').replace(/,/g, '.'), m = s && s.match(form)
  if (!m || (m[1] === undefined && !/[ij]$/i.test(s))) return
  const imaginary = /[ij]$/i.test(s)
  if (m[1] !== undefined && imaginary && !m[2]) return
  const a = Number(m[1] ?? 0), b = imaginary ? Number(`${m[2] ?? ''}${m[3] ?? 1}`) : 0
  return Number.isFinite(a) && Number.isFinite(b) ? `${a} ${b < 0 || Object.is(b, -0) ? '-' : '+'} ${Math.abs(b)}i` : undefined
}
/** The real part. */
export const realOf = (v: unknown): number => { const q = parseFloat(String(v ?? 0).replace(/\s+/g, '')); return /^[+-]?[\d.]*(e[+-]?\d+)?[ij]$/i.test(String(v).replace(/\s+/g, '')) || !Number.isFinite(q) ? 0 : q }
