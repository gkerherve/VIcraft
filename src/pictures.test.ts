import { expect, test } from 'vitest'
import { catalogue } from './model'
import { hasPicture } from './pictures'

test('every tool has a picture', () => {
  expect(catalogue.filter((s) => !hasPicture(s.kind)).map((s) => s.kind)).toEqual([])
})
