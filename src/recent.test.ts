import { expect, test, vi } from 'vitest'
const kept = new Map<string, string>()
vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) })
vi.stubGlobal('dispatchEvent', () => true)
vi.stubGlobal('Event', class { constructor(public type: string) {} })
import { after, closedSections, keepSections, most, recent, use } from './recent'

test('the newest is first and stands once', () => {
  let l = after([], { title: 'Add' })
  l = after(l, { title: 'Sine' })
  l = after(l, { title: 'Add' })
  expect(l.map((q) => q.title)).toEqual(['Add', 'Sine'])
})
test('no more than a dozen', () => {
  let l: { title: string }[] = []
  for (let k = 0; k < 30; k++) l = after(l, { title: `T${k}` })
  expect(l.length).toBe(most)
  expect(l[0].title).toBe('T29')
})
test('two sub-VIs of one name are two', () => {
  expect(after([{ title: 'Mine', sub: 'a' }], { title: 'Mine', sub: 'b' }).length).toBe(2)
})
test('each window has its own, and a broken list is none', () => {
  use(false, { title: 'Add' }); use(true, { title: 'Knob' })
  expect(recent(false).map((q) => q.title)).toEqual(['Add'])
  expect(recent(true).map((q) => q.title)).toEqual(['Knob'])
  kept.set('klab-used-diagram', 'broken')
  expect(recent(false)).toEqual([])
})
test('sections stay as they were left', () => {
  expect(closedSections(false, ['Mathematics'])).toEqual(['Mathematics'])
  keepSections(false, [])
  expect(closedSections(false, ['Mathematics'])).toEqual([])
  expect(closedSections(true, ['Silver'])).toEqual(['Silver'])
})
