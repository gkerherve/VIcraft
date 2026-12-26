import { expect, test } from 'vitest'
import * as E from './edit'
import { type Doc, terms } from './model'

const blank: Doc = { name: 't', nodes: [], wires: [] }
const term = (d: Doc, id: string, port: string, frame?: number) => terms(d.nodes.find((n) => n.id === id)!, frame).find((t) => t.port === port)!
/** A For loop with an Add in it, and a constant and an indicator outside. */
function setup() {
  let d = blank
  const put = (kind: string, x: number, y: number, more = {}) => { const [next, n] = E.add(d, kind, x, y, more); d = next; return n.id }
  const loop = (() => { const [next, n] = E.addStructure(d, 'for', { x: 200, y: 0, w: 300, h: 200 }); d = next; return n.id })()
  const k = put('num_const', 40, 50), add = put('add', 300, 80), out = put('num_indicator', 600, 80)
  return { get d() { return d }, set d(v) { d = v }, loop, k, add, out }
}
const ends = (d: Doc) => d.wires.map((w) => `${w.parent ? 'in ' : ''}${w.from.port}>${w.to.port.replace(/^t\w+/, 't')}`.replace(/t\w+:/g, 't:')).sort()

test('a node dropped in a loop belongs to it', () => {
  const s = setup()
  expect(s.d.nodes.find((n) => n.id === s.add)!.parent).toBe(s.loop)
  expect(s.d.nodes.find((n) => n.id === s.k)!.parent).toBe(null)
})

test('wires make tunnels at borders, and use them again', () => {
  const s = setup()
  let d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  d = E.connect(d, term(d, s.k, 'value'), term(d, s.add, 'y'), 'dbl')
  const loop = () => d.nodes.find((n) => n.id === s.loop)!
  expect(loop().tunnels).toHaveLength(1)
  expect(loop().tunnels![0].index).toBe(false)
  expect(ends(d)).toEqual(['in t:b>x', 'in t:b>y', 'value>t:a'])
  d = E.connect(d, term(d, s.add, 'x+y'), term(d, s.out, 'value'), 'dbl')
  expect(loop().tunnels![1]).toMatchObject({ kind: 'out', index: true })
  // An array coming in is indexed as well.
  const a = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), '[dbl]')
  expect(a.nodes.find((n) => n.id === s.loop)!.tunnels![0].index).toBe(true)
  // Without any wires a tunnel goes.
  expect(E.remove(d, new Set([s.k, s.out, s.add])).nodes.find((n) => n.id === s.loop)!.tunnels).toEqual([])
})

test('a node dragged out of its loop is wired up directly again', () => {
  const s = setup()
  let d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  d = E.settle(E.change(d, s.add, { x: 60, y: 300 }), new Set([s.add]))
  expect(ends(d)).toEqual(['value>x'])
  d = E.settle(E.change(d, s.add, { x: 300, y: 80 }), new Set([s.add]))
  expect(ends(d)).toEqual(['in t:b>x', 'value>t:a'])
})

test('a structure drawn around nodes takes them and their wires in', () => {
  let [d, a] = E.add(blank, 'num_const', 100, 100)
  let b
  ;[d, b] = E.add(d, 'abs', 200, 100)
  let out
  ;[d, out] = E.add(d, 'num_indicator', 500, 100)
  d = E.connect(d, term(d, a.id, 'value'), term(d, b.id, 'x'))
  d = E.connect(d, term(d, b.id, '|x|'), term(d, out.id, 'value'), 'dbl')
  const [e, w] = E.addStructure(d, 'while', { x: 50, y: 50, w: 300, h: 200 })
  expect(e.nodes.filter((n) => n.parent === w.id)).toHaveLength(2)
  expect(ends(e)).toEqual(['in value>x', 'in |x|>t:a', 't:b>value'])
})

test('case frames each wire the same output tunnel', () => {
  let [d, c] = E.addStructure(blank, 'case', { x: 100, y: 0, w: 300, h: 200 })
  let out, t, f
  ;[d, out] = E.add(d, 'num_indicator', 500, 80)
  ;[d, t] = E.add(d, 'num_const', 200, 80)
  d = E.change(d, c.id, { show: 0 })
  ;[d, f] = E.add(d, 'num_const', 200, 80)
  expect(t.frame).toBe(1)
  expect(f.frame).toBe(0)
  d = E.connect(d, term(d, t.id, 'value'), term(d, out.id, 'value'))
  const id = d.nodes.find((n) => n.id === c.id)!.tunnels![0].id
  d = E.connect(d, term(d, f.id, 'value'), term(d, c.id, `${id}:a`, 0))
  expect(d.wires).toHaveLength(3)
  d = E.removeFrame(d, c.id, 0)
  expect(d.nodes.find((n) => n.id === t.id)!.frame).toBe(0)
  expect(d.wires).toHaveLength(2)
})

test('a tunnel becomes a shift register and keeps its wires', () => {
  const s = setup()
  let d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  const t = d.nodes.find((n) => n.id === s.loop)!.tunnels![0].id
  d = E.tunnelToShift(d, s.loop, t)
  expect(d.wires.map((w) => [w.from.port, w.to.port])).toEqual([['value', `${t}:init`], [`${t}:get`, 'x']])
})

test('copies are wired among themselves, and files read back', () => {
  const s = setup()
  const d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  const [two] = E.duplicate(d, new Set([s.loop, s.k]), 400)
  expect(two.wires).toHaveLength(4)
  expect(new Set(two.nodes.map((n) => n.id)).size).toBe(two.nodes.length)
  expect(E.read(E.write(two))).toEqual(JSON.parse(JSON.stringify(two)))
  expect(() => E.read('{"format":"other"}')).toThrow('not a kLab program')
})
