/** Round numbers across a range. */
export function ticks(lo: number, hi: number, most = 5): number[] {
  const raw = (hi - lo) / most, ten = 10 ** Math.floor(Math.log10(raw)), step = ten * ([1, 2, 5, 10].find((k) => k * ten >= raw) ?? 10), out: number[] = []
  for (let k = Math.ceil(lo / step - 1e-9); k * step <= hi + step * 1e-9 && out.length < 20; k++) out.push(k * step)
  return out
}
