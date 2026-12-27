import { expect, test } from 'vitest'
import * as E from './edit'
import { asCode, drawn, insert, known, placeOf, read } from './equation'
import { ticks } from './ticks'

const flat = (s: string) => drawn(s)!.replace(/<mspace[^>]*>/g, '').replace(/<\/?(mrow|math|mi|mn|mo|mtext)[^>]*>/g, '')
test('formulas are drawn as one writes them', () => {
  expect(flat('a/b')).toBe('<mfrac>ab</mfrac>')
  expect(flat('(a+b)/(2*c)')).toBe('<mfrac>a+b2c</mfrac>')
  expect(flat('(a+b)*c')).toBe('(a+b)c')
  expect(flat('a-(b-c)')).toBe('a−(b−c)')
  expect(flat('a-b-c')).toBe('a−b−c')
  expect(flat('-x^2')).toBe('−<msup>x2</msup>')
  expect(flat('(-x)^2')).toBe('<msup>(−x)2</msup>')
  expect(flat('2**x')).toBe('<msup>2x</msup>')
  expect(flat('2*3')).toBe('2·3')
  expect(flat('sin(x)^2')).toBe('<msup>sin2</msup>(x)')
  expect(flat('sqrt(x0)*pi')).toBe('<msqrt><msub>x0</msub></msqrt>π')
  expect(flat('1.5e-3*x')).toBe('(1.5×<msup>10−3</msup>)x'.replace(/[()]/g, ''))
})
test('what cannot be read is not drawn, and nothing gets through as markup', () => {
  for (const s of ['', 'a+', '(a', 'a b', '2x', 'f(', '<b>', '"x"', ')']) expect(drawn(s)).toBe(null)
  expect(drawn('a<b&&c>d')).not.toMatch(/&&|<b&/)
  expect(() => read('('.repeat(5000) + 'x' + ')'.repeat(5000))).toThrow()
})
test('all the well-known ones can be read', () => { for (const [n, f] of known) expect(drawn(f), n).toBeTruthy() })

test('buttons put their piece around what is chosen', () => {
  expect(insert('', 0, 0, '($)/(#)')).toEqual(['()/()', 1, 1])
  expect(insert('a+b', 0, 3, '($)/(#)')).toEqual(['(a+b)/()', 7, 7])
  expect(insert('2*x', 2, 3, 'sin($)')).toEqual(['2*sin(x)', 8, 8])
  expect(insert('x', 1, 1, ' + ')).toEqual(['x + ', 4, 4])
  expect(insert('$', 0, 1, 'sin($)')).toEqual(['sin($)', 6, 6])
})

test('the formula goes back to where it came from', () => {
  let d = E.read(JSON.stringify({ format: 'vicraft', version: 1, name: 't', nodes: [], wires: [] }))
  let f, c, k
  ;[d, f] = E.add(d, 'formula', 200, 0); [d, c] = E.add(d, 'str_const', 0, 0); [d, k] = E.add(d, 'formula_node', 400, 0)
  expect(placeOf(d, f.id)!.text).toBe('a*sin(x)+b')
  d = placeOf(d, f.id)!.put(d, 'x^2')
  expect(placeOf(d, f.id)!.text).toBe('x^2')
  d = E.setProps(d, c.id, { value: 'cos(x)' })
  d = { ...d, wires: [{ id: 'w', parent: null, frame: 0, from: { node: c.id, port: 'value' }, to: { node: f.id, port: 'formula' } }] }
  expect(placeOf(d, f.id)!.text).toBe('cos(x)')
  d = placeOf(d, f.id)!.put(d, 'x')
  expect(d.nodes.find((n) => n.id === c.id)!.props.value).toBe('x')
  d = placeOf(d, k.id)!.put(d, asCode('y', 'x^2'))
  expect(d.nodes.find((n) => n.id === k.id)!.props.code.split('\n').pop()).toBe('y = x**2;')
})

test('the marks beside the curve are round numbers', () => {
  expect(ticks(-10, 10)).toEqual([-10, -5, 0, 5, 10])
  expect(ticks(0, 0.8).length).toBeLessThan(8)
})
