import { expect, test } from 'vitest'
import { chosen, filling, rgb } from './images'

test('a wide camera fills a narrower picture without being squeezed', () => {
  expect(filling(1280, 720, 640, 480)).toEqual({ x: 160, y: 0, w: 960, h: 720 })
  expect(filling(640, 480, 320, 240)).toEqual({ x: 0, y: 0, w: 640, h: 480 })
})
test('three bytes for each pixel', () => expect([...rgb(new Uint8ClampedArray([1, 2, 3, 255, 4, 5, 6, 255]))]).toEqual([1, 2, 3, 4, 5, 6]))
test('a camera by a part of its name, the whole name first', () => {
  const all = [{ label: 'USB Camera 2', deviceId: 'a' }, { label: 'USB Camera', deviceId: 'b' }]
  expect(chosen('usb camera', all)?.deviceId).toBe('b')
  expect(chosen(' era 2', all)?.deviceId).toBe('a')
  expect(chosen('microscope', all)).toBeUndefined()
})
