import { expect, test } from 'vitest'
import { fitted, have, kept, regionOf, toPicture, unpack } from './images'

test('a box on the screen is the same box in the picture', () => {
  const v = fitted(400, 300, 200, 200)
  expect(v).toEqual({ k: 0.5, x: 0, y: 25 })
  expect(regionOf(toPicture(v, { x: 110, y: 75 }), toPicture(v, { x: 60, y: 125 }), 400, 300)).toEqual([120, 100, 100, 100])
  // Not beyond the picture.
  expect(regionOf(toPicture(v, { x: -50, y: 0 }), toPicture(v, { x: 500, y: 500 }), 400, 300)).toEqual([0, 0, 400, 300])
})
test('grey and coloured pixels', () => {
  expect([...unpack(btoa('\x01\xff'), 2, 1, 1)]).toEqual([1, 1, 1, 255, 255, 255, 255, 255])
  expect([...unpack(btoa('\x01\x02\x03'), 1, 1, 3)]).toEqual([1, 2, 3, 255])
})
test('a picture that has not changed is not sent again, and stays', () => {
  const old = { a: { id: 5, w: 1, px: 'AA==' }, b: 3, c: { id: 6, w: 1, px: 'AA==' } }
  expect(have(old)).toEqual({ a: 5, c: 6 })
  expect(have(old, new Set(['c']))).toEqual({ a: 5 })
  const now = kept(old, { a: { id: 5 }, b: 4, c: { id: 7, w: 1, px: 'AQ==' } })
  expect(now.a).toBe(old.a)
  expect(now.c.id).toBe(7)
})
