import { expect, test } from 'vitest'
import * as E from './edit'
import { pieces, typed } from './codeText'
import { inputs, outputs, size, terms } from './model'
import { reach } from './steps'

const blank = () => E.read(JSON.stringify({ format: 'vicraft', version: 1, name: 't', nodes: [], wires: [] }))
const put = (kind: string) => { const [d, n] = E.add(blank(), kind, 100, 100); return { d, id: n.id } }

test('inputs and outputs are added with names of their own, and removed with their wires', () => {
  let { d, id } = put('formula_node')
  const n = () => d.nodes.find((q: any) => q.id === id)!
  expect(inputs(n()).map((p) => p.label)).toEqual(['x', 'a', 'b'])
  d = E.addName(d, id, 'ins')
  expect(new Set(inputs(n()).map((p) => p.label)).size).toBe(4)
  const w = (k: number) => ({ id: `w${k}`, parent: null, frame: 0, from: { node: `c${k}`, port: 'value' }, to: { node: id, port: `in ${k}` } })
  const consts = [0, 1, 2].map((k) => ({ ...n(), id: `c${k}`, kind: 'num_const', props: { value: k, rep: 'dbl' }, x: 0, y: k * 50 }))
  d = { ...d, nodes: [...d.nodes, ...consts], wires: [0, 1, 2].map(w) }
  d = E.dropName(d, id, 'ins', 1)
  expect(d.wires.map((q: any) => [q.from.node, q.to.port])).toEqual([['c0', 'in 0'], ['c2', 'in 1']])
  expect(inputs(n()).map((p) => p.label).slice(0, 2)).toEqual(['x', 'b'])
})

test('the types of Python’s outputs go with their names', () => {
  let { d, id } = put('python_node')
  const n = () => d.nodes.find((q: any) => q.id === id)!
  d = E.addName(d, id, 'outs'); d = E.setProps(d, id, { types: ['dbl', 'str'] }); d = E.dropName(d, id, 'outs', 0)
  expect(outputs(n())[0].type).toBe('str')
  expect(outputs(n()).map((p) => p.name)).toEqual(['out 0', 'printed', 'error out'])
})

test('each name has its wire’s end beside it, inside the block', () => {
  const { d, id } = put('python_node'), n = d.nodes.find((q: any) => q.id === id)!, all = terms(n)
  for (const t of all) { expect(t.y).toBeGreaterThan(n.y); expect(t.y).toBeLessThan(n.y + size(n).h) }
})

test('Enter keeps the indent, and goes further in after a colon or a brace', () => {
  expect(typed('Enter', 'python_node', 'a\n    b')).toBe('\n    ')
  expect(typed('Enter', 'python_node', 'for k in x:')).toBe('\n    ')
  expect(typed('Enter', 'formula_node', '  if (a) {')).toBe('\n    ')
  expect(typed('a', 'formula_node', '')).toBe(null)
})

test('colours lose nothing of the text', () => {
  for (const kind of ['formula_node', 'python_node']) for (const text of ['', '# a "b', "x = '''a\nb''' # c", '/* open', 'for (i=0;i<1e3;i++) y=sin(é); // z', '"a\\"b" + \'c', '\u0000\t'])
    expect(pieces(kind, text).map((p) => p[1]).join('')).toBe(text)
  expect(pieces('python_node', 'x = 1 # no')).toContainEqual(['note', '# no'])
})

test('an AI is told that these act on the computer', () => {
  expect(reach(put('python_node').d).join()).toContain('runs Python')
  expect(reach(put('sys_exec').d).join()).toContain('runs commands')
  expect(reach(put('formula_node').d)).toEqual([])
})
