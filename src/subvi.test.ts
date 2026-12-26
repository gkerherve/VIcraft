import { expect, test } from 'vitest'
import * as E from './edit'
import { type Doc, inputs, outputs, spec, terms } from './model'
import * as S from './subvi'

const t = (d: Doc, id: string, port: string) => terms(d.nodes.find((n) => n.id === id)!).find((q) => q.port === port)!
/** x + 1 times y, shown twice. */
function setup() {
  let d: Doc = { name: 't', nodes: [], wires: [] }
  const put = (kind: string, x: number, y: number, more = {}) => { const [next, n] = E.add(d, kind, x, y, more); d = next; return n.id }
  const x = put('num_control', 0, 0, { label: 'X', props: { value: 3 } }), y = put('num_const', 0, 60), inc = put('inc', 120, 0), mul = put('mul', 220, 20)
  const a = put('num_indicator', 340, 0, { label: 'A' }), b = put('num_indicator', 340, 60, { label: 'B' })
  for (const [p, q, r, s] of [[x, 'value', inc, 'x'], [inc, 'x+1', mul, 'x'], [y, 'value', mul, 'y'], [mul, 'x×y', a, 'value'], [mul, 'x×y', b, 'value']]) d = E.connect(d, t(d, p, q), t(d, r, s), 'dbl')
  return { d, x, y, inc, mul, a, b, types: { [`${x}:value`]: 'dbl', [`${y}:value`]: 'dbl', [`${mul}:x×y`]: 'dbl' } }
}

test('the selection becomes one block, wired as before', () => {
  const s = setup()
  // A control that is selected as well stays on the panel.
  const [d, id] = S.create(s.d, new Set([s.x, s.inc, s.mul]), s.types)
  const n = d.nodes.find((q) => q.id === id)!
  expect(d.nodes).toHaveLength(5)
  expect(inputs(n).map((p) => p.label)).toEqual(['X', 'y'])
  expect(outputs(n).map((p) => p.label)).toEqual(['x×y'])
  expect(d.wires.map((w) => [w.from.node, w.to.node])).toEqual(expect.arrayContaining([[s.x, id], [s.y, id], [id, s.a], [id, s.b]]))
  expect(d.wires).toHaveLength(4)
  const part = d.subs![n.props.sub]
  expect(part.nodes.map((q) => q.kind).sort()).toEqual(['inc', 'mul', 'num_control', 'num_control', 'num_indicator'])
  expect(part.wires).toHaveLength(4)
  expect(E.tidy({ ...part }).wires).toHaveLength(4)
  expect(E.read(E.write(d))).toEqual(E.read(E.write(E.read(E.write(d)))))
  // Without the block the program inside is not saved.
  expect(JSON.parse(E.write(E.remove(d, new Set([id])))).subs).toBeUndefined()
})

test('a selection that cannot be one block says why', () => {
  const s = setup()
  expect(() => S.create(s.d, new Set([s.x]), {})).toThrow('First select')
  const [d, loop] = E.addStructure(s.d, 'while', { x: 100, y: -40, w: 200, h: 200 })
  expect(() => S.create(d, new Set([s.inc, s.a, s.y]), {})).toThrow('same structure')
  const [e] = E.add(d, 'bool_control', 130, 80, { label: 'Halt' })
  expect(() => S.create(e, new Set([loop.id]), {})).toThrow('“Halt”')
})

test('a changed sub-VI changes its blocks, and lost terminals lose their wires', () => {
  const s = setup()
  const [d, id] = S.create(s.d, new Set([s.inc, s.mul]), s.types)
  const key = d.nodes.find((q) => q.id === id)!.props.sub, part = d.subs![key], gone = part.nodes.find((n) => n.label === 'y')!.id
  const e = S.refresh({ ...d, subs: { [key]: { ...part, name: 'New', nodes: part.nodes.filter((n) => n.id !== gone) } } })
  expect(e.nodes.find((q) => q.id === id)!.ports).toMatchObject({ title: 'New', in: [{ label: 'X' }] })
  expect(e.wires).toHaveLength(3)
  // Taken into another program, with what it uses itself.
  const [f, k] = S.take({ name: 'o', nodes: [], wires: [] }, e)
  expect([...S.used(f, f.subs![k].nodes)]).toHaveLength(1)
  expect(Object.keys(f.subs!)).toHaveLength(2)
  expect(f.subs![key]).toBeUndefined()
})

test('a ready-made block that is changed inside becomes a sub-VI, wired as before', () => {
  let d: Doc = { name: 't', nodes: [], wires: [] }
  const put = (kind: string, x: number, more = {}) => { const [next, n] = E.add(d, kind, x, 0, more); d = next; return n.id }
  const o = put('arduino_open', 0), b = put('arduino_digital_write', 100, { inputs: { pin: 7 } }), c = put('arduino_close', 200), l = put('bool_const', 0)
  for (const [p, q, r, s] of [[o, 'board', b, 'board'], [l, 'value', b, 'level'], [o, 'error out', b, 'error in'], [b, 'board', c, 'board'], [b, 'error out', c, 'error in']]) d = E.connect(d, t(d, p, q), t(d, r, s), 'any')
  const e = S.own(d, b, S.insides.arduino_digital_write), n = e.nodes.find((q) => q.id === b)!
  expect(n.kind).toBe('subvi')
  expect(inputs(n).map((p) => p.label)).toEqual(['board', 'pin', 'level', 'error in'])
  expect(outputs(n).map((p) => p.label)).toEqual(['board', 'error out'])
  expect(n.inputs).toEqual({ pin: 7 })
  expect(e.wires).toHaveLength(5)
})
test('the insides have the terminals of their blocks, in the same order', () => {
  for (const [k, p] of Object.entries(S.insides)) {
    const s = spec(k), q = S.portsOf(p)
    expect(q.in.map((x) => x.label)).toEqual(s.in.map((x) => x.name))
    expect(q.out.map((x) => x.label)).toEqual(s.out.map((x) => x.name))
  }
})
