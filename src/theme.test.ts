import { beforeEach, expect, test, vi } from 'vitest'
import css from './style.css?raw'

const kept = new Map<string, string>()
vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) })
vi.stubGlobal('location', { search: '' })
vi.stubGlobal('window', { __TAURI_INTERNALS__: {} })
vi.stubGlobal('document', { documentElement: { classList: { toggle: () => {} } } })
const { keepTheme, keptTheme, themes } = await import('./theme')
beforeEach(() => kept.clear())

test('the theme chosen before there were many is kept', () => {
  // Who has never chosen sees LabVIEW's look.
  expect(keptTheme()).toBe('labview')
  kept.set('klab-theme', 'light')
  expect(keptTheme()).toBe('light')
  kept.set('klab-theme', 'dark')
  expect(keptTheme()).toBe('dark')
  kept.set('klab-3d', 'on')
  expect(keptTheme()).toBe('dark3d')
  keepTheme('paper')
  expect(keptTheme()).toBe('paper')
  keepTheme('gone')
  expect(keptTheme()).toBe('labview')
})
test('each theme has its colours, and can be read', () => {
  const light = (h: string) => { const [r, g, b] = [1, 3, 5].map((k) => parseInt(h.slice(k, k + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b }
  const long = (h: string) => (h.length === 4 ? '#' + [...h.slice(1)].map((c) => c + c).join('') : h.slice(0, 7))
  for (const t of [themes[0], ...themes.slice(themes.findIndex((t) => t.id === 'night3d'))]) {
    const names = Object.fromEntries([...(css.match(new RegExp(`^\\.t-${t.id} \\{([^}]*)`, 'm'))?.[1] ?? '').matchAll(/--(\w+): (#\w+)/g)].map((m) => [m[1], long(m[2])]))
    for (const ink of ['ink', 'dim', 'main']) for (const under of ['paper', 'soft']) {
      const [a, b] = [light(names[ink]), light(names[under])].sort((x, y) => y - x)
      expect((a + 0.05) / (b + 0.05), `${t.id}: ${ink} on ${under}`).toBeGreaterThan(4.5)
    }
  }
})
