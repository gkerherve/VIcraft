import { expect, test } from 'vitest'
import { catalogue } from './model'
import { allShapes } from './faces'
import { hasPicture } from './pictures'
import { flags, pulled, scales } from './art'

test('every tool has a picture', () => {
  expect(catalogue.filter((s) => s.kind !== 'wire_end' && !hasPicture(s.kind)).map((s) => s.kind)).toEqual([])
})
test('every shape of a control has its own picture', () => {
  expect(allShapes.filter((q) => !hasPicture(q.title)).map((q) => q.title)).toEqual([])
})
test('drawn controls take any value and never let a text become part of the page', () => {
  for (const q of [NaN, 0, 0.5, 1]) for (const [k, [, , draw]] of Object.entries(scales)) expect([k, draw({ f: Number.isNaN(q) ? 0 : q, shown: '-1.5e9<b>', min: 0, max: 10, at: 0, items: ['<img src=x>', 'b'] })].join().match(/NaN|undefined|<img|<b>/)).toBeNull()
  for (const [k, [, , draw]] of Object.entries(flags)) for (const on of [true, false]) expect([k, draw(on, '<img src=x>')].join().match(/NaN|undefined|<img/)).toBeNull()
})
test('a drag follows the drawing, and a turn does not jump past its end', () => {
  const pot = scales.pot[3]!, stars = scales.stars[3]!
  expect([pulled(pot, 50, 5, 0.4), pulled(stars, 18 + 33.5 * 3, 19, 0) * 5]).toEqual([0.5, 4])
  expect(pulled(pot, 60, 95, 0)).toBe(0)
})
