import { expect, test } from 'vitest'
import { catalogue } from './model'
import { allShapes } from './faces'
import { hasPicture } from './pictures'

test('every tool has a picture', () => {
  expect(catalogue.filter((s) => !hasPicture(s.kind)).map((s) => s.kind)).toEqual([])
})
test('every shape of a control has its own picture', () => {
  expect(allShapes.filter((q) => !hasPicture(q.title)).map((q) => q.title)).toEqual([])
})
