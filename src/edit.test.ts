import { expect, test } from 'vitest'
import * as E from './edit'
import { type Doc, route, terms } from './model'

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
  // Saved before the program was called VIcraft.
  expect(E.read('{"format":"klab","version":1,"nodes":[],"wires":[]}').nodes).toEqual([])
  expect(() => E.read('{"format":"other"}')).toThrow('not a VIcraft program')
})

test('any part of a wire can be moved, and follows its nodes', () => {
  let d = blank
  const put = (kind: string, x: number, y: number) => { const [next, n] = E.add(d, kind, x, y); d = next; return n.id }
  const k = put('num_const', 40, 40), one = put('num_indicator', 400, 200), two = put('num_indicator', 400, 300)
  d = E.connect(d, term(d, k, 'value'), term(d, one, 'value'), 'dbl')
  d = E.connect(d, term(d, k, 'value'), term(d, two, 'value'), 'dbl')
  const id = d.wires[0].id
  const way = (q: Doc, w = 0) => { const [a, b] = E.wireEnds(q, q.wires[w])!; return route(a, b, q.wires[w].bend) }
  const p = way(d)
  expect(p).toHaveLength(4)
  // The upright part: level parts stay, and the branch on top of it comes too.
  const up = E.movePart(d, id, 1, 30)
  expect(way(up)).toEqual([p[0], [p[1][0] + 30, p[1][1]], [p[2][0] + 30, p[2][1]], p[3]])
  expect(way(up, 1)[1][0]).toBe(p[1][0] + 30)
  expect(way(E.movePart(d, id, 1, -5000))[1][0]).toBe(p[0][0] + 6)
  // The first and the last level part, next to the nodes.
  const first = way(E.movePart(d, id, 0, 50))
  expect([first[0], first.at(-1)]).toEqual([p[0], p[3]])
  expect(first[2][1]).toBe(p[0][1] + 50)
  expect(way(E.movePart(d, id, 2, -40)).some((q, i, l) => q[1] === p[3][1] - 40 && l[i + 1]?.[1] === q[1])).toBe(true)
  // Moved back, the extra corners go again.
  expect(way(E.movePart(E.movePart(d, id, 0, 50), id, 2, -50))).toHaveLength(4)
  // All moved together, it keeps its shape.
  const moved = { ...up, nodes: up.nodes.map((n) => ({ ...n, x: n.x + 100, y: n.y + 7 })) }
  expect(way(E.follow(up, moved))).toEqual(way(up).map(([x, y]) => [x + 100, y + 7]))
})

test('what is dragged lands on the grid, wherever it was', () => {
  expect([[100, 4], [100, 6], [103, 4], [103, 0], [57, -20]].map(([at, by]) => at + E.toGrid(at, by))).toEqual([100, 110, 110, 100, 40])
})

test('event frames keep their terminals and controls', () => {
  let [d, c] = E.add(blank, 'num_control', 10, 300)
  let e, out
  ;[d, e] = E.addStructure(d, 'event', { x: 100, y: 0, w: 300, h: 200 })
  d = E.addFrame(E.addFrame(d, e.id), e.id)
  d = E.setProps(d, e.id, { frames: ['timeout', '', `change:${c.id}`] })
  ;[d, out] = E.add(d, 'num_indicator', 300, 80)
  expect(out).toMatchObject({ parent: e.id, frame: 2 })
  d = E.connect(d, term(d, e.id, 'new:2', 2), term(d, out.id, 'value'), 'dbl')
  // The frame before it goes: the wire now starts at the first of its new number.
  const less = E.removeFrame(d, e.id, 1)
  expect(less.wires.map((w) => [w.from.port, w.frame])).toEqual([['new:1', 1]])
  // Copied with its control, it waits for the copy.
  const [two, ids] = E.duplicate(d, new Set([c.id, e.id]))
  const [c2, e2] = [...ids].map((id) => two.nodes.find((n) => n.id === id)!)
  expect(e2.props.frames[2]).toBe(`change:${c2.id}`)
  expect(two.nodes.find((n) => n.id === e.id)!.props.frames[2]).toBe(`change:${c.id}`)
  // What leaves it need not be wired in every frame.
  const [three, far] = E.add(d, 'num_indicator', 600, 80)
  const t = E.connect(three, term(three, e.id, 'time', 0), term(three, far.id, 'value'), 'dbl')
  expect(t.nodes.find((n) => n.id === e.id)!.tunnels![0]).toMatchObject({ kind: 'out', default: true })
})

test('the arrow keys move what is selected', () => {
  const s = setup()
  let d = E.nudge(s.d, new Set([s.loop]), 10, -20)
  const at = (id: string) => { const n = d.nodes.find((q) => q.id === id)!; return [n.x, n.y] }
  expect([at(s.loop), at(s.add), at(s.k)]).toEqual([[210, -20], [310, 60], [40, 50]])
  // Far enough, a node leaves its loop.
  d = E.nudge(s.d, new Set([s.add]), 0, 300)
  expect(d.nodes.find((n) => n.id === s.add)!.parent).toBe(null)
  // On the panel it stops at the corner.
  const p = s.d.nodes.find((n) => n.id === s.out)!.panel!
  d = E.nudgePanel(s.d, new Set([s.out]), -500, 7)
  expect(d.nodes.find((n) => n.id === s.out)!.panel).toEqual({ ...p, x: 0, y: p.y + 7 })
})

test('tunnels move along their border, but not onto each other', () => {
  const s = setup()
  let d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  d = E.addShift(d, s.loop, 100)
  const loop = () => d.nodes.find((n) => n.id === s.loop)!, [t, r] = loop().tunnels!.map((q) => q.id), at = (id: string) => loop().tunnels!.find((q) => q.id === id)!.y
  d = E.slideTunnel(d, s.loop, t, 40)
  expect(at(t)).toBe(40)
  d = E.slideTunnel(d, s.loop, t, at(r) + 5)
  expect(at(t)).toBe(40)
  d = E.slideTunnel(d, s.loop, t, -500)
  expect(at(t)).toBe(14)
})
test('a shift register becomes two tunnels and keeps its wires', () => {
  const s = setup()
  let d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  const t = d.nodes.find((n) => n.id === s.loop)!.tunnels![0].id
  d = E.shiftToTunnels(E.tunnelToShift(d, s.loop, t), s.loop, t)
  expect(d.wires.map((w) => [w.from.port, w.to.port])).toEqual([['value', `${t}:a`], [`${t}:b`, 'x']])
  expect(d.nodes.find((n) => n.id === s.loop)!.tunnels).toHaveLength(1)
})

test('a selected tunnel goes with the arrow keys, and away with Delete', () => {
  const s = setup()
  let d = E.connect(s.d, term(s.d, s.k, 'value'), term(s.d, s.add, 'x'), 'dbl')
  const q = d.nodes.find((n) => n.id === s.loop)!.tunnels![0], one = new Set([E.tunnelKey(s.loop, q.id)])
  const moved = E.nudge(d, one, 0, 8).nodes.find((n) => n.id === s.loop)!
  expect([moved.tunnels![0].y, moved.x]).toEqual([q.y + 8, d.nodes.find((n) => n.id === s.loop)!.x])
  d = E.remove(d, one)
  expect([d.wires.length, d.nodes.find((n) => n.id === s.loop)!.tunnels!.length]).toEqual([0, 0])
})

test('blocks of all heights line up on the grid, and wires nearly straight become so', () => {
  let [d, loop] = E.addStructure(blank, 'while', { x: 0, y: 0, w: 300, h: 200 })
  let stop: typeof loop
  ;[d, stop] = E.add(d, 'bool_control', 100, 140)
  d = E.connect(d, term(d, stop.id, 'value'), term(d, loop.id, 'stop'), 'bool')
  const off = (q: Doc) => term(q, stop.id, 'value').y - term(q, loop.id, 'stop').y
  expect(off(d)).not.toBe(0)
  // On the grid by its line, a control is level with the loop's stop terminal.
  const y = 150 + E.lineOf(stop)
  expect(off(E.change(d, stop.id, { y: 150 + E.toGrid(y, 0) })) % 10).toBeCloseTo(0)
  // And from a few points away it is pulled there.
  const near = E.change(d, stop.id, { y: 180 - 13 + 4 }), by = E.pull(near, new Set([stop.id]))
  expect(off(E.change(near, stop.id, (n) => ({ y: n.y + by })))).toBe(0)
  expect(E.pull(E.change(d, stop.id, { y: 100 }), new Set([stop.id]))).toBe(0)
})
