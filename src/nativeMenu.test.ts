import { expect, test } from 'vitest'
import { fits, height, plain } from './nativeMenu'

const many = (n: number) => Array.from({ length: n }, (_, k) => ({ text: `Property ${k}` }))
const none = () => false
test('a menu of plain entries can be the system\'s own, one with a field cannot', () => {
  expect(plain([{ text: 'Delete' }, null, { text: 'Properties', sub: () => many(40) }])).toBe(true)
  expect(plain([{ text: 'Width', field: { value: 1, give: () => {} } }])).toBe(false)
  expect(plain([{ text: 'More', sub: () => [{ text: 'Colour', colours: { list: [], give: () => {} } }] }])).toBe(false)
})
test('it has no room when it, or a menu in it, is higher than the window', () => {
  expect(height([{ text: 'a' }, null, { text: 'b' }], none)).toBe(8 + 24 + 9 + 24)
  // Two with a sign stand in a row.
  expect(height(many(4), () => true)).toBe(8 + 64)
  expect(fits(many(5), none, 800, 600)).toBe(true)
  expect(fits(many(40), none, 800, 600)).toBe(false)
  expect(fits([{ text: 'Properties', sub: () => many(40) }], none, 800, 600)).toBe(false)
  // A menu in a menu needs the width of two.
  expect(fits([{ text: 'Properties', sub: () => many(3) }], none, 400, 600)).toBe(false)
})
