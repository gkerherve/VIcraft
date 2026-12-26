import { expect, test } from 'vitest'
import * as E from './edit'
import type { Doc } from './model'
import { insideKey, keyNow, partAt, putAt } from './subPlace'
import * as S from './subvi'

function setup() {
  let d: Doc = { name: 'Main', nodes: [], wires: [] }
  let n
  ;[d, n] = E.add(d, 'inc', 100, 0)
  const [e, block] = S.create(d, new Set([n.id]), {})
  return { d: e, block, key: e.nodes.find((q) => q.id === block)!.props.sub as string }
}

test('a change in a sub-VI’s window comes into the program, and its block changes', () => {
  const { d, block, key } = setup(), p = partAt(d, key)!
  const [q] = E.add(p, 'num_control', 0, 200, { label: 'More' })
  const e = putAt(d, key, q)
  expect(e.name).toBe('Main')
  expect(e.nodes.find((n) => n.id === block)!.ports!.in.map((x) => x.label)).toContain('More')
  expect(partAt(e, key)!.nodes).toHaveLength(p.nodes.length + 1)
})
test('a sub-VI that is gone has nothing to show and changes nothing', () => {
  const { d } = setup()
  expect(partAt(d, 'gone')).toBeNull()
  expect(putAt(d, 'gone', { name: 'x', nodes: [], wires: [] })).toBe(d)
})
test('a ready-made block becomes a sub-VI only once it is changed, also inside another', () => {
  const kind = Object.keys(S.insides)[0]
  for (const deep of [false, true]) {
    const s = setup(), holder = deep ? s.key : ''
    let [at, n] = E.add(deep ? partAt(s.d, s.key)! : s.d, kind, 300, 300)
    const d = deep ? putAt(s.d, s.key, at) : at, key = insideKey(holder, n.id)
    expect(keyNow(d, key)).toBe(key)
    const e = putAt(d, key, { ...partAt(d, key)!, name: 'Mine' }), k = keyNow(e, key)
    expect(k).not.toBe(key)
    expect(e.subs![k].name).toBe('Mine')
    expect(putAt(e, key, { ...partAt(e, key)!, name: 'Again' }).subs![k].name).toBe('Again')
  }
})
test('an icon stays with its sub-VI: on its blocks, in the file and in another program', () => {
  const { d, block, key } = setup(), icon = 'f'.repeat(1023) + '1'
  const e = S.withIcon(d, key, icon), read = E.read(E.write(e))
  for (const x of [e, read, putAt(e, key, partAt(e, key)!)]) expect(x.nodes.find((n) => n.id === block)!.ports!.icon).toBe(icon)
  const [f, k] = S.take({ name: 'o', nodes: [], wires: [] }, { ...partAt(e, key)! })
  expect(f.subs![k].icon).toBe(icon)
  expect(S.withIcon(e, key, undefined).nodes.find((n) => n.id === block)!.ports!.icon).toBeUndefined()
})
