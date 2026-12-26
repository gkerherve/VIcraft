import { expect, test } from 'vitest'
import * as E from './edit'
import { size } from './model'
import { sizes } from './windowSize'

const texts = import.meta.glob('../examples/*.labcraft', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>
test.each(Object.keys(texts))('the windows hold all of %s', (f) => {
  const d = E.read(texts[f]), s = sizes(d, true)
  for (const n of d.nodes) if (n.panel) expect(n.panel.x + n.panel.w <= s.panel.w && n.panel.y + n.panel.h + 58 <= s.panel.h).toBe(true)
  const x = Math.min(...d.nodes.map((n) => n.x)), right = Math.max(...d.nodes.map((n) => n.x + size(n).w))
  expect(s.diagram.w).toBeGreaterThanOrEqual((right - x) * 0.8 + 40 + 212)
})
test('an empty program gets small windows', () => expect(sizes({ name: 'e', nodes: [], wires: [] }, true)).toEqual({ panel: { w: 380, h: 218 }, diagram: { w: 700, h: 438 } }))
