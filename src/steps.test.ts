import { expect, test } from 'vitest'
import { type Step, rehearse } from './steps'
import { lessons } from './lessons'
import { spec, type Doc } from './model'
import guide from '../docs/MCP_GUIDE.md?raw'

const none: Doc = { name: 't', nodes: [], wires: [] }
const types = async () => ({ 'a:value': '[dbl]' })
const make = (...s: Step[]) => rehearse(none, s, types)
const wires = (d: Doc) => d.wires.map((w) => `${w.from.node}.${w.from.port.replace(/^t\w+:/, ':')}>${w.to.node}.${w.to.port.replace(/^t\w+:/, ':')}`)

test.each(lessons)('$name can be done', async (l) => {
  const d = await rehearse(none, l.steps, types)
  // Every input that must be wired is.
  for (const n of d.nodes) for (const p of spec(n.kind).in) if (p.default === undefined) expect(d.wires.some((w) => w.to.node === n.id && w.to.port === p.name), `${n.id}.${p.name}`).toBe(true)
})
test('the example in the guide can be done', async () => {
  const d = await make(...JSON.parse(guide.match(/```json\n([^]*?)```/)![1]).steps)
  expect(d.nodes).toHaveLength(7)
  expect(d.wires).toHaveLength(4)
  expect(d.nodes.every((n) => n.id === 'loop' || n.parent === 'loop')).toBe(true)
})
test('frames of a case share a tunnel', async () => {
  const d = await make({ do: 'add', block: 'case', id: 'c' }, { do: 'add', block: 'num_indicator', id: 'out' }, { do: 'add', block: 'num_const', id: 'x', in: 'c#False' }, { do: 'add', block: 'num_const', id: 'y', in: 'c#True' },
    { do: 'wire', from: 'x', to: 'out' }, { do: 'wire', from: 'y', to: 'out' })
  expect(d.nodes[0].tunnels).toHaveLength(1)
  expect(wires(d).sort()).toEqual(['c.:b>out.value', 'x.value>c.:a', 'y.value>c.:a'])
})
test('tunnels are as asked', async () => {
  const start: Step[] = [{ do: 'add', block: 'array_const', id: 'a' }, { do: 'add', block: 'for', id: 'f' }, { do: 'add', block: 'array_size', id: 's', in: 'f' }, { do: 'add', block: 'num_indicator', id: 'o' }]
  let d = await make(...start, { do: 'wire', from: 'a', to: 's', tunnel: 'whole' }, { do: 'wire', from: 's', to: 'o', tunnel: 'last' })
  expect(d.nodes[1].tunnels!.map((t) => !!t.index)).toEqual([false, false])
  d = await make(...start, { do: 'wire', from: 'a', to: 's' }, { do: 'wire', from: 's', to: 'o' })
  expect(d.nodes[1].tunnels!.map((t) => !!t.index)).toEqual([true, true])
})
test('a loop grows with what goes in', async () => {
  const d = await make({ do: 'add', block: 'while', id: 'l' }, { do: 'add', block: 'num_const', id: 'beside' }, ...Array.from({ length: 40 }, (_, k): Step => ({ do: 'add', block: 'add', id: `b${k}`, in: 'l' })))
  const l = d.nodes[0], last = d.nodes.at(-1)!
  expect(last.x + 36 < l.x + l.w! && last.y + 34 < l.y + l.h!).toBe(true)
  const b = d.nodes[1]
  expect(b.x >= l.x + l.w! || b.y >= l.y + l.h!).toBe(true)
})
test('mistakes are explained', async () => {
  const fails = (...s: Step[]) => make(...s).then(() => '', (e) => e.message)
  expect(await fails({ do: 'add', block: 'ad' })).toMatch(/no block “ad”.*Add/)
  expect(await fails({ do: 'add', block: 'add', id: 'a' }, { do: 'add', block: 'add', id: 'a' })).toMatch(/already/)
  expect(await fails({ do: 'add', block: 'add', id: 'a' }, { do: 'wire', from: 'a', to: 'a.z' })).toMatch(/no input “z”. Its inputs: x, y/)
  expect(await fails({ do: 'add', block: 'wait', id: 'a', inputs: { time: 3 } })).toMatch(/milliseconds/)
  expect(await fails({ do: 'add', block: 'add', in: 'q' })).toMatch(/no block “q”/)
  expect(await fails({ do: 'add', block: 'num_control', props: { style: 'nob' } })).toMatch(/knob/)
  expect(await fails({ do: 'add', block: 'case', id: 'c' }, { do: 'add', block: 'add', id: 'a', in: 'c#True' }, { do: 'add', block: 'add', id: 'b', in: 'c#False' }, { do: 'wire', from: 'a', to: 'b.x' })).toMatch(/different frames/)
})
