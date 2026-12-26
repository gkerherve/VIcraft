import { expect, test } from 'vitest'
import * as E from './edit'
import { type Doc, home, isStructure, route, same, size } from './model'
import { insides } from './subvi'
import { cleanUp, layWires } from './tidy'

/** Wires that run through a node, and nodes that lie on each other. */
function mess(d: Doc) {
  const out: string[] = []
  for (const w of d.wires) {
    const [a, b] = E.wireEnds(d, w)!, p = route(a, b, w.bend)
    for (const n of d.nodes.filter((n) => same(home(n), home(w)))) p.slice(1).forEach((q, k) => {
      if ((k === 0 && n.id === w.from.node) || (k === p.length - 2 && n.id === w.to.node)) return
      const { w: W, h: H } = size(n), x = [p[k][0], q[0]].sort((m, n) => m - n), y = [p[k][1], q[1]].sort((m, n) => m - n)
      if (x[1] > n.x && x[0] < n.x + W && y[1] > n.y && y[0] < n.y + H) out.push(`${w.id} through ${n.id}`)
    })
  }
  // Parts of two wires in one line, on each other or end to end, look joined.
  const parts = d.wires.flatMap((w) => { const [a, b] = E.wireEnds(d, w)!, p = route(a, b, w.bend); return p.slice(1).map((q, k) => ({ w, x: k % 2, at: p[k][1 - (k % 2)], s: [p[k][k % 2], q[k % 2]].sort((m, n) => m - n) })) })
  for (const p of parts) for (const q of parts) if (p.w.id < q.w.id && p.x === q.x && same(home(p.w), home(q.w)) && (p.w.from.node !== q.w.from.node || p.w.from.port !== q.w.from.port) && Math.abs(p.at - q.at) < 3 && Math.min(p.s[1], q.s[1]) - Math.max(p.s[0], q.s[0]) > -4) out.push(`${p.w.id} looks joined to ${q.w.id}`)
  for (const n of d.nodes) {
    const s = size(n), o = d.nodes.find((q) => q.id === n.parent)
    if (o && (n.x < o.x || n.y < o.y || n.x + s.w > o.x + size(o).w || n.y + s.h > o.y + size(o).h)) out.push(`${n.id} outside ${o.id}`)
    const left = (n.tunnels ?? []).filter((t) => t.kind !== 'out').map((t) => t.y).concat(n.kind === 'case' ? [s.h / 2] : []).sort((p, q) => p - q)
    if (left.some((y, k) => k && y - left[k - 1] < 13)) out.push(`tunnels of ${n.id} on each other`)
    for (const m of d.nodes) if (m.id > n.id && same(home(m), home(n)) && m.x < n.x + s.w && m.x + size(m).w > n.x && m.y < n.y + s.h && m.y + size(m).h > n.y) out.push(`${n.id} on ${m.id}`)
  }
  return out
}
const texts = import.meta.glob('../examples/*.labcraft', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>
test.each(Object.keys(texts))('%s is neat, also after Clean Up Diagram', (f) => {
  const d = E.tidy(E.read(texts[f]))
  expect(mess(layWires(d))).toEqual([])
  const c = cleanUp(d)
  expect(mess(c)).toEqual([])
  // Nothing is thrown far from the rest: no level of the diagram is empty.
  const rows = c.nodes.filter((n) => !n.parent).map((n) => [n.y, n.y + size(n).h]).sort((a, b) => a[0] - b[0])
  let low = rows[0][1]
  for (const [y, end] of rows) { expect(y - low).toBeLessThan(250); low = Math.max(low, end) }
  // The same program: nothing is lost or wired otherwise.
  expect(c.wires.map((w) => [w.id, w.parent, w.frame, w.from, w.to])).toEqual(d.wires.map((w) => [w.id, w.parent, w.frame, w.from, w.to]))
  expect(c.nodes.map((n) => [n.id, n.parent, n.props])).toEqual(d.nodes.map((n) => [n.id, n.parent, n.props]))
})
test('a wire laid by hand stays where it is', () => {
  const d = E.tidy(E.read(texts['../examples/arduino-live-chart.labcraft']))
  const w = d.wires.find((q) => !q.parent || !isStructure(d.nodes.find((n) => n.id === q.from.node)!))!
  const m = E.movePart(d, w.id, 1, 9)
  expect(layWires(m).wires.find((q) => q.id === w.id)!.bend).toEqual(m.wires.find((q) => q.id === w.id)!.bend)
})

test.each(Object.keys(insides))('the inside of %s is neat', (k) => {
  const d = E.tidy({ ...insides[k] })
  expect(d.wires).toHaveLength(insides[k].wires.length)
  expect(mess(layWires(d))).toEqual([])
})
