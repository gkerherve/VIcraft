// How a number is written on the front panel. It changes nothing in the value.
export const formats: [string, string][] = [['auto', 'Automatic'], ['fixed', 'Decimals'], ['sig', 'Significant digits'], ['sci', 'Scientific (1.23E-4)'], ['eng', 'Engineering (123E-6)'], ['si', 'SI prefix (123 µ)'], ['hex', 'Hexadecimal'], ['bin', 'Binary']]
const prefixes = ['p', 'n', 'µ', 'm', '', 'k', 'M', 'G', 'T']

export function format(v: number, how = 'auto', digits = 3): string {
  if (!Number.isFinite(v)) return Number.isNaN(v) ? 'NaN' : v > 0 ? 'Inf' : '-Inf'
  digits = Math.max(0, Math.min(15, Math.round(digits)))
  const thirds = (lo: number, hi: number) => {
    let e = v === 0 ? 0 : Math.max(lo, Math.min(hi, Math.floor(Math.log10(Math.abs(v)) / 3)))
    // 999.9996 becomes 1000 when rounded: then the next step up.
    if (Math.abs(+(v / 10 ** (3 * e)).toFixed(digits)) >= 1000 && e < hi) e++
    return [(v / 10 ** (3 * e)).toFixed(digits), e] as const
  }
  switch (how) {
    case 'fixed': return Math.abs(v) < 1e21 ? v.toFixed(digits) : String(v)
    case 'sig': return String(+v.toPrecision(Math.max(1, digits)))
    case 'sci': return v.toExponential(digits).replace('e+', 'E').replace('e', 'E')
    case 'eng': { const [m, e] = thirds(-100, 100); return e ? `${m}E${3 * e}` : m }
    case 'si': { const [m, e] = thirds(-4, 4); return e ? `${m} ${prefixes[e + 4]}` : m }
    case 'hex': case 'bin': { const w = Math.round(v), s = Math.abs(w).toString(how === 'hex' ? 16 : 2).toUpperCase(); return `${w < 0 ? '-' : ''}${how === 'hex' ? '0x' : '0b'}${s}` }
    default: return String(+v.toPrecision(7))
  }
}
/** What was typed: a comma for the point, an SI prefix, 0x and 0b work too. */
export function parse(text: string): number | undefined {
  const s = text.trim().replace(',', '.').replace(/^-0/, '-0')
  const base = s.match(/^(-?)(0[xb][0-9a-f]+)$/i)
  if (base) { const v = Number(base[2]); return Number.isNaN(v) ? undefined : base[1] ? -v : v }
  const m = s.match(/^(.*?)\s*([pnuµmkMGT])$/), v = Number(m ? m[1] : s)
  if (!s || Number.isNaN(v) || (m && !m[1].trim())) return undefined
  return m ? +(v * 10 ** (3 * (prefixes.indexOf(m[2] === 'u' ? 'µ' : m[2]) - 4))).toPrecision(15) : v
}
