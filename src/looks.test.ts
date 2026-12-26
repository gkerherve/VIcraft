import { expect, test } from 'vitest'
import { addOnPanel, duplicate, settle } from './edit'
import { byTitle, entries, inGroup } from './entries'
import { styled, undress } from './faces'
import { hasPicture } from './pictures'
import { sizes } from './windowSize'
import type { Doc } from './model'

const none: Doc = { name: 't', nodes: [], wires: [] }
test('the palette has every control again in each look', () => {
  expect(inGroup('Silver: Knobs and sliders').map((e) => undress(e.title)[0])).toEqual(inGroup('Knobs and sliders').map((e) => e.title))
  expect(byTitle('Knob (Silver)')?.props).toMatchObject({ style: 'knob', skin: 'silver' })
  expect(undress('Integer (whole)')).toEqual(['Integer (whole)', undefined])
  // None of the front panel's groups is without tools or a picture.
  expect(styled.filter((g) => !inGroup(g).length || !hasPicture(g))).toEqual([])
  expect(entries.map((e) => e.title).filter((t, k, all) => all.indexOf(t) !== k)).toEqual([])
})
test('decorations are on the front panel only', () => {
  const e = byTitle('Raised Box')!, [d, n] = addOnPanel(none, e.kind, e.props, 10, 20)
  expect(n.panel).toMatchObject({ x: 10, y: 20, w: 240, h: 160 })
  const [two, ids] = duplicate(d, new Set([n.id]))
  expect(two.nodes.map((q) => q.parent)).toEqual(['#panel', '#panel'])
  expect(settle(two, ids)).toBe(two)
  expect(sizes(two, false).diagram).toEqual(sizes(none, false).diagram)
})
