import { expect, test } from 'vitest'
import list from '../engine/tests/signatures.json'
import * as E from './edit'
import { readComplex, realOf } from './complex'
import { entries } from './entries'
import { takes, way } from './insert'
import { heldBy, inputs, outputs, typeName } from './model'
import { reach } from './steps'
import { retype, turn } from './turn'

const blank = () => E.read(JSON.stringify({ format: 'vicraft', version: 1, name: 't', nodes: [], wires: [] }))
test('a function has the inputs and outputs the engine gives it', () => {
  const [d, n] = E.add(blank(), 'dll_node', 0, 0)
  expect(list.length).toBeGreaterThan(15)
  for (const [code, ins, outs] of list as [string, string[], string[]][]) {
    const at = { ...n, props: { ...n.props, code } }
    expect([code, inputs(at).map((p) => `${p.name}:${p.type}`), outputs(at).map((p) => `${p.name}:${p.type}`)]).toEqual([code, ins, outs])
  }
  expect(reach(d).join()).toContain('calls a library')
})
test('complex numbers are read as the engine reads them', () => {
  for (const [s, v] of [['3+4i', '3 + 4i'], ['-2.5 - i', '-2.5 - 1i'], ['4j', '0 + 4i'], ['i', '0 + 1i'], ['-i', '0 - 1i'], ['1e-3', '0.001 + 0i'], ['1e-3-2E+2i', '0.001 - 200i'], ['2', '2 + 0i']]) expect(readComplex(s)).toBe(v)
  for (const s of ['', 'x', '3+', '3+4', 'infinity', 'e5i', '1+2+3i', '3 4i']) expect(readComplex(s)).toBe(undefined)
  expect([realOf('3 - 4i'), realOf('4i'), realOf(2)]).toEqual([3, 0, 2])
})
test('a number becomes complex and back', () => {
  let [d, n] = E.add(blank(), 'num_const', 0, 0, { props: { value: 2.5, rep: 'dbl' } })
  const p = () => d.nodes.find((q) => q.id === n.id)!
  d = retype(d, n.id, 'cdb'); expect(p().props).toMatchObject({ rep: 'cdb', value: '2.5 + 0i' })
  d = turn(d, n.id, 'control'); expect(p().props).toMatchObject({ rep: 'cdb', value: '2.5 + 0i' })
  d = retype(d, n.id, 'dbl'); expect(p().props).toMatchObject({ rep: 'dbl', value: 2.5 })
})
test('wires of the new types find their blocks', () => {
  expect(heldBy('map[{"a,b":str},[dbl]]')).toEqual({ key: '{"a,b":str}', value: '[dbl]' })
  expect(typeName('map[str,i32]')).toBe('map from string to I32 integer')
  const w = (title: string, type: string) => way(entries.find((e) => e.title === title)!, type, blank())
  expect(w('Insert Into Map', 'map[str,dbl]')).toEqual({ in: 'map', out: 'map' })
  expect(w('Insert Into Set', 'map[str,dbl]')?.in).not.toBe('set')
  expect(w('Add', 'cdb')).toEqual({ in: 'x', out: 'x+y' })
  expect(w('Complex Conjugate', 'cdb')?.out).toBeTruthy()
  expect(takes('N', 'cdb')).toBe(false)
  expect(w('Map, Set Or Variant Indicator', 'variant')).toBeTruthy()
})
