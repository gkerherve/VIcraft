import { beforeEach, expect, test, vi } from 'vitest'
import { news } from './news'

const kept = new Map<string, string>()
vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) })
vi.stubGlobal('location', { search: '' })
vi.stubGlobal('window', { __TAURI_INTERNALS__: {} })
const { forget, recents, remember, seeNews, seenNews, want, wanted } = await import('./startLink')

beforeEach(() => kept.clear())
test('news go from the newest version down', () => {
  expect(news.map((n) => n.version)).toEqual([...news].sort((a, b) => b.version - a.version).map((n) => n.version))
  expect(news.every((n) => n.title && n.points.length)).toBe(true)
  expect(seenNews()).toBe(0)
  seeNews()
  expect(seenNews()).toBe(news[0].version)
})
test('recent programs: newest first, each once, twenty at most', () => {
  for (let k = 0; k < 25; k++) remember(`/a/${k}.labcraft`, `${k}`)
  remember('/a/20.labcraft', '20')
  expect(recents().length).toBe(20)
  expect(recents()[0].path).toBe('/a/20.labcraft')
  expect(recents().filter((r) => r.path === '/a/20.labcraft').length).toBe(1)
  forget('/a/20.labcraft')
  expect(recents()[0].path).toBe('/a/24.labcraft')
  localStorage.setItem('klab-recent', 'broken')
  expect(recents()).toEqual([])
})
test('Getting Started comes unless it is switched off', () => {
  expect(wanted()).toBe(true)
  want(false)
  expect(wanted()).toBe(false)
})
