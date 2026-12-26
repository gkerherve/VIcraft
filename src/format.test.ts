import { expect, test } from 'vitest'
import { format, parse } from './format'

test('numbers are written as asked', () => {
  const v = 0.000123456
  expect(['auto', 'fixed', 'sig', 'sci', 'eng', 'si'].map((f) => format(v, f, 3))).toEqual(['0.000123456', '0.000', '0.000123', '1.235E-4', '123.456E-6', '123.456 µ'])
  expect([format(1 / 3), format(2.5, 'fixed', 0), format(-255, 'hex'), format(5, 'bin'), format(0, 'si', 1), format(999.9996, 'si', 2), format(NaN), format(1e-15, 'si', 3)]).toEqual(['0.3333333', '3', '-0xFF', '0b101', '0.0', '1.00 k', 'NaN', '0.001 p'])
})
test('and read back', () => {
  expect(['1,5', '2.2k', '10 µ', '3m', '0xff', '-0b11', '1e3', '-0.5'].map(parse)).toEqual([1.5, 2200, 1e-5, 0.003, 255, -3, 1000, -0.5])
  expect(['', 'k', 'abc', '0xzz'].map(parse)).toEqual([undefined, undefined, undefined, undefined])
})
