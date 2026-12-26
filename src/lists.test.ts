import { expect, test } from 'vitest'
import { convert, fromLine, many, one, toLine } from './lists'

test('elements as they are typed', () => {
  expect([one('[dbl]', ' 1,5 '), one('[dbl]', '2e3'), one('[dbl]', ''), one('[dbl]', 'x'), one('[i32]', '2.6'), one('[bool]', 'F'), one('[str]', '')]).toEqual([1.5, 2000, undefined, undefined, 3, false, ''])
})
test('a column pasted from a spreadsheet', () => {
  expect(many('[dbl]', '1,5\r\n2\r\n3.25\r\n')).toEqual([1.5, 2, 3.25])
  expect(many('[dbl]', '1\t2\t3')).toEqual([1, 2, 3])
  expect(many('[str]', 'a b\nc')).toEqual(['a b', 'c'])
  expect(many('[dbl]', '7')).toBeNull()
  expect(many('[dbl]', 'Volts\n1')).toBeNull()
})
test('constants in one line, and other types', () => {
  expect(fromLine('[dbl]', '1, 2.5 3;4')).toEqual([1, 2.5, 3, 4])
  expect(fromLine('[dbl]', '')).toEqual([])
  expect(fromLine('[dbl]', '1, b')).toBeNull()
  expect(fromLine('[bool]', toLine([true, false]))).toEqual([true, false])
  expect(fromLine('[str]', 'a b, , c')).toEqual(['a b', '', 'c'])
  expect(convert('[i32]', [1.4, true])).toEqual([1, 1])
  expect(convert('[bool]', [2, 0])).toEqual([true, false])
  expect(convert('[dbl]', ['3', 'x'])).toEqual([3, 0])
})
