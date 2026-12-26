// What can be set of a node, as entries for its right-click menu.
import * as E from './edit'
import { convert, listTypes } from './lists'
import { formats } from './format'
import { type Node, inputs, spec, typeName } from './model'
import { type MenuItem, edit, findPorts, get } from './store'
import { rename } from './subvi'

const show = (s: string) => s.replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')
const read = (s: string) => s.replace(/\\n/g, '\n').replace(/\\r/g, '\r').replace(/\\t/g, '\t')
const carried = ['[dbl]', '[i32]', '[bool]', '[str]', '[[dbl]]', 'err', 'board', 'serial']
const portName = (p: string) => (p === 'Simulated' ? 'Simulated Arduino' : p === 'Loopback' ? 'Loopback (for testing)' : p.replace(/^\/dev\/(cu\.)?/, ''))

export function settings(n: Node): MenuItem[] {
  const s = spec(n.kind), now = () => get().doc.nodes.find((q) => q.id === n.id) ?? n
  const give = (p: Record<string, any>, name = '') => edit((d) => E.setProps(d, n.id, p), name && `prop${name}${n.id}`)
  const num = (name: string, text: string, whole = false): MenuItem => ({ text, field: { value: n.props[name], number: true, whole, give: (v) => give({ [name]: v }, name) } })
  const words = (name: string, text: string): MenuItem => ({ text, field: { value: n.props[name], give: (v) => give({ [name]: v }, name) } })
  const choice = (name: string, text: string, options: [string | number, string][], put = (v: any) => give({ [name]: v })): MenuItem =>
    ({ text, note: options.find((o) => o[0] === n.props[name])?.[1], sub: () => options.map(([v, t]) => ({ text: t, ticked: now().props[name] === v, do: () => put(v) })) })
  const group = (text: string, list: MenuItem[]): MenuItem => ({ text, sub: () => list })
  const plot = ['chart', 'graph', 'xy_graph'].includes(n.kind), numeric = n.kind === 'num_control' || n.kind === 'num_indicator'
  const out: MenuItem[] = []

  if (n.kind === 'subvi') out.push({ text: 'Name', field: { value: n.ports?.title, give: (v) => edit((d) => rename(d, n.props.sub, v), `sub${n.props.sub}`) } })
  if (s.panel || s.group === 'Sub-VIs' && n.kind !== 'subvi') out.push({ text: 'Label', field: { value: n.label, give: (v) => edit((d) => E.change(d, n.id, { label: v }), `label${n.id}`) } })
  if (n.kind === 'num_const') out.push(num('value', 'Value', n.props.rep === 'i32'))
  if (n.kind === 'array_control' || n.kind === 'array_const') out.push(choice('type', 'Elements', listTypes, (type) => give({ type, value: convert(type, now().props.value) })))
  if (n.kind === 'wire_in') out.push(choice('type', 'Carries', [...new Set([...carried, n.props.type as string])].map((t) => [t, typeName(t)])))
  if (n.kind === 'num_control') out.push(choice('style', 'Style', [['numeric', 'Numeric'], ['knob', 'Knob'], ['slider', 'Horizontal slider'], ['vslider', 'Vertical slider']]))
  if (n.kind === 'num_indicator') out.push(choice('style', 'Style', [['numeric', 'Numeric'], ['gauge', 'Gauge'], ['tank', 'Tank'], ['thermometer', 'Thermometer']]))
  if (n.kind === 'str_control') out.push(choice('style', 'Style', [['text', 'Text'], ['path', 'File path']]))
  if (n.kind === 'bool_control') out.push(choice('style', 'Style', [['switch', 'Switch'], ['button', 'Push button'], ['stop', 'Stop button']]), choice('action', 'Mechanical action', [['switch', 'Switch when pressed'], ['latch', 'Latch when pressed']]))
  if (n.kind === 'bool_control' && n.props.style === 'button') out.push(words('text', 'Text on it'))
  if (numeric || n.kind === 'num_const') out.push(choice('rep', 'Representation', [['dbl', 'DBL (real number)'], ['i32', 'I32 (integer)']]))
  if (numeric) {
    const whole = n.props.rep === 'i32', how = n.props.format ?? 'auto'
    out.push({ text: 'Display format', note: formats.find((f) => f[0] === how)![1].split(' (')[0], sub: () => [
      ...formats.filter(([f]) => whole || (f !== 'hex' && f !== 'bin')).map(([f, t]) => ({ text: t, ticked: (now().props.format ?? 'auto') === f, do: () => give({ format: f }) })), null,
      { text: 'Digits', field: { value: n.props.digits ?? 3, number: true, whole: true, give: (v: number) => give({ digits: Math.max(0, Math.min(15, v)), ...(now().props.format && now().props.format !== 'auto' ? {} : { format: 'fixed' }) }, 'digits') } }] })
  }
  if (numeric && n.props.style !== 'numeric') out.push(group('Range', [num('min', 'Minimum'), num('max', 'Maximum')]))
  if (n.kind === 'chart') out.push(num('history', 'History (samples)', true))
  if (plot) out.push(
    { text: 'Autoscale Y', ticked: !!n.props.auto, do: () => give({ auto: !n.props.auto }) },
    { ...group('Y range', [num('min', 'Minimum'), num('max', 'Maximum')]), off: !!n.props.auto },
    group('Axes', [words('xlabel', 'X axis'), words('ylabel', 'Y axis')]),
    group('Curves', [words('names', 'Names, comma between'), words('looks', 'line, points, both or bars')]))
  if (s.grow || n.kind === 'unbundle') out.push({ text: n.kind === 'unbundle' ? 'Outputs' : 'Inputs', field: { value: n.props.n, number: true, whole: true, give: (k) => { if (k >= 1 && k <= 64) edit((d) => E.tidy(E.setProps(d, n.id, { n: k })), `n${n.id}`) } } })
  if (n.kind.endsWith('_open')) {
    findPorts()
    out.push({ text: 'Port', note: portName(n.props.port), sub: () => {
      const all = get().ports[n.kind === 'arduino_open' ? 'board' : 'serial'], port = now().props.port
      return (all.includes(port) ? all : [...all, port]).map((p: string) => ({ text: portName(p) + (all.includes(p) ? '' : ' (not connected)'), ticked: p === port, do: () => give({ port: p }) }))
    } })
  }
  if (n.kind === 'serial_open') out.push(
    choice('data', 'Data bits', [[8, '8'], [7, '7'], [6, '6'], [5, '5']]), choice('parity', 'Parity', [['none', 'None'], ['even', 'Even'], ['odd', 'Odd']]),
    choice('stop', 'Stop bits', [[1, '1'], [2, '2']]), choice('flow', 'Flow control', [['none', 'None'], ['hardware', 'RTS/CTS'], ['software', 'XON/XOFF']]))

  // Inputs that nothing is wired to take a value from here.
  const open = inputs(n).filter((p) => p.default != null && !get().doc.wires.some((w) => w.to.node === n.id && w.to.port === p.name))
  for (const p of open) {
    const text = p.label ?? p.name, v = n.inputs[p.name] ?? p.default
    const put = (value: any) => edit((d) => E.change(d, n.id, (q) => ({ inputs: { ...q.inputs, [p.name]: value } })), `in${p.name}${n.id}`)
    out.push(p.type === 'bool' ? { text, ticked: !!v, do: () => put(!v) } : p.type === 'str' ? { text, field: { value: show(v), give: (q) => put(read(q)) } } : { text, field: { value: v, number: true, whole: p.type === 'i32', give: put } })
  }
  return out
}

/** Event structure: what the frame shown waits for. */
export function eventMenu(n: Node): MenuItem[] {
  const list: string[] = n.props.frames, f = n.show ?? 0, own = split(list[f])
  const others = new Set(list.flatMap((l, k) => (k === f ? [] : split(l))))
  const item = (word: string, text: string): MenuItem => ({ text, ticked: own.includes(word), off: others.has(word), do: () => {
    const next = own.includes(word) ? own.filter((w) => w !== word) : [...own, word]
    edit((d) => E.setProps(d, n.id, { frames: list.map((l, k) => (k === f ? next.join(',') : l)) }))
  } })
  const controls = get().doc.nodes.filter((q) => q.kind.endsWith('_control'))
  return [item('timeout', 'Timeout: nothing has happened for a while'), ...controls.map((c) => item(`change:${c.id}`, `“${c.label}”: value change`))]
}
const split = (l = '') => l.split(',').map((w) => w.trim()).filter(Boolean)
export function eventName(label: string, name: (id: string) => string | undefined): string {
  return split(label).map((w) => (w === 'timeout' ? 'Timeout' : `“${name(w.slice(7)) ?? 'gone'}”: value change`)).join(', ') || 'choose an event…'
}
