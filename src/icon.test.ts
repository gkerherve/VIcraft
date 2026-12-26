import { expect, test } from 'vitest'
import { area, box, dots, isIcon, letters, line, plain, starter, strips } from './icon'

const count = (i: string, c: string) => [...i].filter((q) => q === c).length
test('lines, boxes, filling and letters', () => {
  expect(line([0, 0], [3, 3])).toEqual([[0, 0], [1, 1], [2, 2], [3, 3]])
  expect(line([5, 5], [5, 5])).toEqual([[5, 5], [5, 5]])
  const i = dots(plain, box([2, 2], [6, 6], false), 0)
  expect(count(i, '0')).toBe(16)
  expect(area(i, [4, 4])).toHaveLength(9)
  expect(area(i, [0, 0])).toHaveLength(1024 - 25)
  expect(letters('L', [0, 0])).toHaveLength(7)
  expect(letters('L', [0, 0], 2)).toHaveLength(28)
})
test('nothing is drawn outside, and an icon stays one', () => {
  const i = dots(plain, [[-1, 0], [32, 0], [0, 32], [31, 31]], 4)
  expect(isIcon(i)).toBe(true)
  expect(count(i, '4')).toBe(1)
  for (const n of ['Mean', 'Sub-VI 1', 'A very long name of a block', '', 'été ∑']) expect(isIcon(starter(n)), n).toBe(true)
  expect(isIcon('zz')).toBe(false)
  expect(strips(i).reduce((s, q) => s + q.w, 0)).toBe(1024)
})
