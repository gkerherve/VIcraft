import { expect, test } from 'vitest'
import * as E from './edit'
import { entries } from './entries'
import { type Doc, terms } from './model'
import { replace, retype, turn } from './turn'

const blank: Doc = { name: 't', nodes: [], wires: [] }
/** A control wired to an indicator. */
export function wired(from = 'num_control', to = 'num_indicator', type = 'dbl') {
  let d = blank, a, b
  ;[d, a] = E.add(d, from, 40, 80, { label: 'In' })
  ;[d, b] = E.add(d, to, 340, 80, { label: 'Out' })
  const t = (id: string) => terms(d.nodes.find((n) => n.id === id)!)[0]
  d = E.connect(d, t(a.id), t(b.id), type)
  return { d, a: a.id, b: b.id, types: { [`${a.id}:value`]: type } }
}
const node = (d: Doc, id: string) => d.nodes.find((n) => n.id === id)!
const path = (d: Doc) => d.wires.map((w) => `${node(d, w.from.node).kind}>${node(d, w.to.node).kind}`)

test('a control becomes an indicator and back, in its place and with its name', () => {
  const s = wired(), i = turn(s.d, s.a, 'indicator')
  expect(node(i, s.a)).toMatchObject({ kind: 'num_indicator', label: 'In', x: 40, y: 80, panel: node(s.d, s.a).panel })
  expect(i.wires).toEqual([])
  expect(node(turn(i, s.a, 'control'), s.a).kind).toBe('num_control')
})

test('a control becomes a constant with its value, and keeps its wire', () => {
  const s = wired(), d = E.setProps(s.d, s.a, { value: 7 }), c = turn(d, s.a, 'const')
  expect(node(c, s.a)).toMatchObject({ kind: 'num_const', props: { value: 7 } })
  expect(node(c, s.a).panel).toBeUndefined()
  expect(path(c)).toEqual(['num_const>num_indicator'])
  const back = turn(c, s.a, 'control')
  expect(node(back, s.a).panel).toBeDefined()
  expect(node(back, s.a).label).not.toBe('')
  expect(node(back, s.a).props.value).toBe(7)
})

test('a number indicator becomes a string one, with the block that converts', () => {
  const s = wired(), d = retype(s.d, s.b, 'str', s.types)
  expect(node(d, s.b)).toMatchObject({ kind: 'str_indicator', label: 'Out' })
  expect(path(d)).toEqual(['num_control>num_to_str', 'num_to_str>str_indicator'])
  const c = retype(E.setProps(s.d, s.a, { value: 2.5 }), s.a, 'str', s.types)
  expect(node(c, s.a).props.value).toBe('2.5')
  expect(path(c)).toEqual(['str_control>str_to_num', 'str_to_num>num_indicator'])
  // Numbers need none.
  expect(path(retype(s.d, s.b, 'i32', s.types))).toEqual(['num_control>num_indicator'])
})

test('a chart takes the place of an indicator', () => {
  const s = wired(), d = replace(s.d, s.b, entries.find((e) => e.kind === 'chart')!, s.types)
  expect(node(d, s.b)).toMatchObject({ kind: 'chart', label: 'Out' })
  expect(path(d)).toEqual(['num_control>chart'])
})
