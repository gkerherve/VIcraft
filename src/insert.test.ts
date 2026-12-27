import { expect, test } from 'vitest'
import * as E from './edit'
import { entries } from './entries'
import { insert, suiting, takes, way } from './insert'
import { type Doc, size, terms } from './model'

const blank: Doc = { name: 't', nodes: [], wires: [] }
const entry = (title: string) => entries.find((e) => e.title === title)!
/** A constant wired to an indicator. */
function wired(kind: string, out: string, type: string, far = 300, inLoop = false) {
  let d = blank, loop
  if (inLoop) [d, loop] = E.addStructure(d, 'while', { x: 0, y: 0, w: 260, h: 200 })
  let a, b
  ;[d, a] = E.add(d, kind, 40, 80)
  ;[d, b] = E.add(d, out, 40 + far, 80)
  const t = (id: string) => terms(d.nodes.find((n) => n.id === id)!)[0]
  d = E.connect(d, t(a.id), t(b.id), type)
  return { d, a: a.id, b: b.id, loop: loop?.id, wire: d.wires[0].id }
}
const names = (type: string) => { const s = suiting(entries, type, blank); return { into: s.into.map((e) => e.title), onto: s.onto.map((e) => e.title) } }

test('what is offered goes by what the wire carries', () => {
  const text = names('str'), number = names('dbl'), list = names('[dbl]'), error = names('err')
  expect(text.into).toEqual(expect.arrayContaining(['To Upper Case', 'Concatenate Strings', 'Trim Whitespace']))
  expect(text.into).not.toContain('Add')
  expect(text.onto).toEqual(expect.arrayContaining(['String Length', 'String Indicator']))
  expect(number.into).toEqual(expect.arrayContaining(['Add', 'Square Root', 'Select']))
  expect(number.into).not.toContain('To Upper Case')
  expect(number.onto).toEqual(expect.arrayContaining(['Greater?', 'Numeric Indicator']))
  expect(list.onto).toContain('Waveform Graph')
  expect(names('bool').into).not.toContain('Add')
  expect(error.into.length).toBeGreaterThan(3)
  expect(error.into).not.toContain('Select')
  for (const s of [text, number, list, error]) expect([...s.into, ...s.onto].some((t) => ['While Loop', 'Numeric Control'].includes(t))).toBe(false)
  expect(way(entry('Select'), 'dbl', blank)).toEqual({ in: 't', out: 's? t:f' })
  expect(way(entry('In Range and Coerce'), 'dbl', blank)!.in).toBe('x')
})

test('inputs take what the engine lets them take', () => {
  expect(takes('dbl', 'i32')).toBe(true)
  expect(takes('dbl', '[dbl]')).toBe(false)
  expect(takes('N', '[i32]')).toBe(true)
  expect(takes('str', 'dbl')).toBe(false)
  expect(takes('[T]', 'str')).toBe(false)
  expect(takes('cluster', '{a:dbl}')).toBe(true)
})

test('a block put into a wire is wired at both sides, on the line', () => {
  const s = wired('num_const', 'num_indicator', 'dbl')
  const [d, id] = insert(s.d, s.wire, entry('Add'), { x: 200, y: 92 }, 'dbl')!
  expect(d.wires.map((w) => [w.from.node, w.to.node])).toEqual([[s.a, id], [id, s.b]])
  expect(d.wires.some((w) => w.id === s.wire)).toBe(false)
  const n = d.nodes.find((q) => q.id === id)!
  expect(n.x + size(n).w / 2).toBe(200)
  expect(d.nodes.find((q) => q.id === s.b)!.x).toBe(340)
})

test('a short wire makes room, and the loop around it grows', () => {
  const s = wired('num_const', 'num_indicator', 'dbl', 60, true)
  const was = s.d.nodes.find((n) => n.id === s.b)!, [d, id] = insert(s.d, s.wire, entry('Square Root'), { x: 90, y: 92 }, 'dbl')!
  const n = d.nodes.find((q) => q.id === id)!, b = d.nodes.find((q) => q.id === s.b)!, a = d.nodes.find((q) => q.id === s.a)!, loop = d.nodes.find((q) => q.id === s.loop)!
  expect(b.x).toBeGreaterThan(was.x)
  expect(n.x).toBeGreaterThanOrEqual(a.x + size(a).w + 20)
  expect(n.x + size(n).w + 20).toBeLessThanOrEqual(b.x)
  expect(n.parent).toBe(s.loop)
  expect(b.x + size(b).w).toBeLessThan(loop.x + size(loop).w)
})

test('what does not give the same back hangs on the wire', () => {
  const s = wired('str_const', 'str_indicator', 'str')
  const [d, id] = insert(s.d, s.wire, entry('String Length'), { x: 200, y: 92 }, 'str')!
  expect(d.wires.map((w) => [w.from.node, w.to.node])).toEqual([[s.a, s.b], [s.a, id]])
})

test('on the part that branches share, it goes before all of them', () => {
  const s = wired('num_const', 'num_indicator', 'dbl')
  let [d, c] = E.add(s.d, 'num_indicator', 340, 200)
  const t = (id: string) => terms(d.nodes.find((n) => n.id === id)!)[0]
  d = E.connect(d, t(s.a), t(c.id), 'dbl')
  const at = (x: number) => { const [q, id] = insert(d, s.wire, entry('Negate'), { x, y: 91 }, 'dbl')!; return q.wires.filter((w) => w.from.node === id).map((w) => w.to.node).sort() }
  expect(at(100)).toEqual([s.b, c.id].sort())
  expect(at(300)).toEqual([s.b])
})
