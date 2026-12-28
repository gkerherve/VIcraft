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
  const d = await make(...JSON.parse(guide.split('## A complete example')[1].match(/```json\n([^]*?)```/)![1]).steps)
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

// The neat way to build: a small main program, and a driver sub-VI that remembers.
const driver: Step = JSON.parse(guide.split('## Small programs: driver sub-VIs')[1].match(/```json\n([^]*?)```/)![1])
const neat: Step[] = [driver,
  { do: 'add', block: 'while', id: 'loop', label: 'Every 300 ms, until Stop' },
  { do: 'add', block: 'Knob', id: 'step', label: 'Add each turn', in: 'loop', props: { min: 0, max: 10, value: 1 } },
  { do: 'add', block: 'Counter driver', id: 'count', in: 'loop', label: 'Remembers the total by itself' },
  { do: 'add', block: 'num_indicator', id: 'total', label: 'Total', in: 'loop' },
  { do: 'add', block: 'wait', id: 'wait', in: 'loop', inputs: { milliseconds: 300 } },
  { do: 'add', block: 'Stop Button', id: 'stop', in: 'loop' },
  { do: 'wire', from: 'step', to: 'count.add' }, { do: 'wire', from: 'count.total', to: 'total' }, { do: 'wire', from: 'stop', to: 'loop.stop' }]
test('a driver sub-VI is drawn by steps of its own, and placed by its name', async () => {
  const d = await make(...neat)
  const part = Object.values(d.subs!)[0]
  expect(part.name).toBe('Counter driver')
  // Its shift register is left open on purpose: that is what remembers.
  expect(part.wires.some((w) => w.to.port.endsWith(':init'))).toBe(false)
  expect(part.wires.some((w) => w.to.port.endsWith(':put'))).toBe(true)
  const call = d.nodes.find((n) => n.id === 'count')!
  expect(call.kind).toBe('subvi')
  expect([call.ports!.in.map((p) => p.label), call.ports!.out.map((p) => p.label)]).toEqual([['add'], ['total']])
  // The main program stays small: no shift register, one loop, three wires.
  expect(d.nodes.filter((n) => !n.parent)).toHaveLength(1)
  expect(d.wires).toHaveLength(3)
  // Drawn again under the same name, it changes everywhere and stays one sub-VI.
  const again = await rehearse(d, [driver], types)
  expect(Object.keys(again.subs!)).toHaveLength(1)
  await expect(make({ do: 'sub_vi', name: 'x', steps: [{ do: 'run' }] })).rejects.toThrow(/belongs to the main list/)
})
