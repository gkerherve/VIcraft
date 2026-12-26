// How large the two windows must be to show just what is in them.
import { type Doc, size } from './model'

/** Header and status bar. */
const BARS = 36 + 22
/** Beside the diagram, so that the floating palette covers nothing. */
export const PALETTE = 212
export interface Size { w: number; h: number }

export function sizes(doc: Doc, palette: boolean): { panel: Size; diagram: Size } {
  const on = doc.nodes.flatMap((n) => (n.panel ? [n.panel] : []))
  const span = (lo: number[], hi: number[]) => (lo.length ? Math.max(...hi) - Math.min(...lo) : 0)
  const all = doc.nodes.filter((n) => n.kind !== 'decor')
  const w = span(all.map((n) => n.x), all.map((n) => n.x + size(n).w)), h = span(all.map((n) => n.y), all.map((n) => n.y + size(n).h))
  // A wide diagram is shown a little smaller, down to 80 %.
  const k = Math.min(1, Math.max(0.8, 620 / Math.max(w, 1)))
  return {
    panel: { w: Math.max(380, ...on.map((p) => p.x + p.w + 20)), h: BARS + Math.max(160, ...on.map((p) => p.y + p.h + 20)) },
    // Labels stand above the blocks, the tools below.
    diagram: { w: Math.max(700, Math.ceil(w * k) + 40 + (palette ? PALETTE : 0)), h: BARS + Math.max(380, Math.ceil((h + 40) * k) + 40 + 40) },
  }
}
