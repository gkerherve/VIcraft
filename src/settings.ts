// What can be set of a node, as entries for its right-click menu.
import { cut, eventKind, events, split, userEvents } from './events'
import * as E from './edit'
import { convert, listTypes } from './lists'
import { type Shape, itemsOf, listed, plain, shapesOf, skins, tones } from './faces'
import { worded } from './art'
import { formats } from './format'
import { type Node, inputs, spec, typeName } from './model'
import { type MenuItem, edit, findPorts, get } from './store'
import { isGraph, plotSettings } from './plotSettings'
import { rename } from './subvi'

const show = (s: string) => s.replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')
const read = (s: string) => s.replace(/\\n/g, '\n').replace(/\\r/g, '\r').replace(/\\t/g, '\t')
const carried = ['[dbl]', '[i32]', '[bool]', '[str]', '[[dbl]]', 'err', 'board', 'serial']
const portName = (p: string) => (p === 'Simulated' ? 'Simulated Arduino' : p === 'Loopback' ? 'Loopback (for testing)' : p.replace(/^\/dev\/(cu\.)?/, ''))

/** All of the front panel in one look. */
export const dress = (skin: string) => edit((d) => ({ ...d, nodes: d.nodes.map((q) => (q.panel ? { ...q, props: { ...q.props, skin } } : q)) }))
export const looksMenu = (): MenuItem => ({ text: 'Look of all controls', sign: '◩', sub: () => skins.map(([v, t]) => ({ text: t, do: () => dress(v) })) })

export function settings(n: Node): MenuItem[] {
  const s = spec(n.kind), now = () => get().doc.nodes.find((q) => q.id === n.id) ?? n
  const give = (p: Record<string, any>, name = '') => edit((d) => E.setProps(d, n.id, p), name && `prop${name}${n.id}`)
  const num = (name: string, text: string, whole = false): MenuItem => ({ text, field: { value: n.props[name], number: true, whole, give: (v) => give({ [name]: v }, name) } })
  const words = (name: string, text: string): MenuItem => ({ text, field: { value: n.props[name], give: (v) => give({ [name]: v }, name) } })
  const choice = (name: string, text: string, options: [string | number, string][], put = (v: any) => give({ [name]: v })): MenuItem =>
    ({ text, note: options.find((o) => o[0] === n.props[name])?.[1], sub: () => options.map(([v, t]) => ({ text: t, ticked: now().props[name] === v, do: () => put(v) })) })
  const group = (text: string, list: MenuItem[]): MenuItem => ({ text, sub: () => list })
  const numeric = n.kind === 'num_control' || n.kind === 'num_indicator'
  const out: MenuItem[] = []

  if (n.kind === 'subvi') out.push({ text: 'Name', field: { value: n.ports?.title, give: (v) => edit((d) => rename(d, n.props.sub, v), `sub${n.props.sub}`) } })
  if (n.kind === 'decor' && ['words', 'title', 'frame'].includes(n.props.style)) out.push(words('text', 'Text'), { text: 'Text size', field: { value: n.props.size ?? (n.props.style === 'title' ? 24 : 13), number: true, whole: true, give: (v) => give({ size: Math.max(6, Math.min(200, v)) }, 'size') } })
  if (s.panel && n.kind !== 'decor' || s.group === 'Sub-VIs' && n.kind !== 'subvi') out.push({ text: 'Label', field: { value: n.label, give: (v) => edit((d) => E.change(d, n.id, { label: v }), `label${n.id}`) } })
  if (n.kind === 'num_const') out.push(num('value', 'Value', n.props.rep === 'i32'))
  if (n.kind === 'array_control' || n.kind === 'array_const') out.push(choice('type', 'Elements', listTypes, (type) => give({ type, value: convert(type, now().props.value) })))
  if (n.kind === 'wire_in') out.push(choice('type', 'Carries', [...new Set([...carried, n.props.type as string])].map((t) => [t, typeName(t)])))
  const shapes = shapesOf(n.kind), style = n.props.style ?? 'shown'
  if (shapes) {
    const own = shapes.filter((q) => n.kind !== 'str_control' && n.kind !== 'str_indicator' || q.as === s.panel)
    const wear = (q: Shape) => edit((d) => {
      const next = E.setProps(d, n.id, { style: q.style, ...(q.props?.items && !n.props.items ? { items: q.props.items } : {}), ...(q.props?.text && !n.props.text ? { text: q.props.text } : {}) })
      // A shape that needs more room than it has gets it.
      return { ...next, nodes: next.nodes.map((m) => (m.id === n.id && m.panel ? { ...m, panel: { ...m.panel, w: q.w, h: q.h } } : m)) }
    })
    const item = (q: Shape): MenuItem => ({ text: q.title, ticked: (now().props.style ?? 'shown') === q.style, do: () => wear(q) })
    const [a, b] = [own.filter((q) => q.as === s.panel), own.filter((q) => q.as !== s.panel)]
    out.push({ text: 'Style', note: shapes.find((q) => q.style === style)?.title, sub: () => {
      const groups = [...new Set([...a, ...b].map((q) => q.group))]
      if (groups.length < 2) return [...a.map(item), ...(b.length ? [null, ...b.map(item)] : [])]
      return groups.map((g) => ({ text: g, note: own.find((q) => q.group === g && q.style === (now().props.style ?? 'shown'))?.title, sub: () => own.filter((q) => q.group === g).map(item) }))
    } })
  }
  if (n.kind === 'bool_control') out.push(choice('action', 'Mechanical action', [['switch', 'Switch when pressed'], ['latch', 'Latch when pressed']]))
  if (listed.has(style)) out.push({ text: 'Choices', sign: '☰', field: { value: itemsOf(n.props).join(', '), give: (v) => give({ items: v }, 'items') } })
  if (shapes && !isGraph(n.kind)) out.push({ text: 'Colour', sign: '🎨', note: n.props.tone || 'Automatic', sub: () => [{ text: 'Automatic', ticked: !now().props.tone, stay: true, do: () => give({ tone: '' }) }, { text: '', colours: { list: tones, value: now().props.tone, give: (v: string) => give({ tone: v }, 'tone') } }] })
  if (s.panel && n.kind !== 'decor') out.push({ text: 'Look', sign: '◩', note: skins.find((q) => q[0] === (n.props.skin ?? ''))?.[1], sub: () => [...skins.map(([v, t]) => ({ text: t, ticked: (now().props.skin ?? '') === v, stay: true, do: () => give({ skin: v }) })), null, { text: 'Use this look for all', do: () => dress(now().props.skin ?? '') }] })
  if (worded.has(style)) out.push(words('text', 'Text on it'))
  if (numeric || n.kind === 'num_const') out.push(choice('rep', 'Representation', [['dbl', 'DBL (real number)'], ['i32', 'I32 (integer)']]))
  if (numeric) {
    const whole = n.props.rep === 'i32', how = n.props.format ?? 'auto'
    out.push({ text: 'Display format', note: formats.find((f) => f[0] === how)![1].split(' (')[0], sub: () => [
      ...formats.filter(([f]) => whole || (f !== 'hex' && f !== 'bin')).map(([f, t]) => ({ text: t, ticked: (now().props.format ?? 'auto') === f, do: () => give({ format: f }) })), null,
      { text: 'Digits', field: { value: n.props.digits ?? 3, number: true, whole: true, give: (v: number) => give({ digits: Math.max(0, Math.min(15, v)), ...(now().props.format && now().props.format !== 'auto' ? {} : { format: 'fixed' }) }, 'digits') } }] })
  }
  if (numeric && !plain.has(style)) out.push(group('Range', [num('min', 'Minimum'), num('max', 'Maximum')]))
  if (isGraph(n.kind)) out.push(...plotSettings(n))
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
    if (p.choices) { out.push({ text: text[0].toUpperCase() + text.slice(1), note: p.choices[v], sub: () => p.choices!.map((t, k) => ({ text: t, stay: true, ticked: (now().inputs[p.name] ?? p.default) === k, do: () => put(k) })) }); continue }
    out.push(p.type === 'bool' ? { text, ticked: !!v, do: () => put(!v) } : p.type === 'str' ? { text, field: { value: show(v), give: (q) => put(read(q)) } } : { text, field: { value: v, number: true, whole: p.type === 'i32', give: put } })
  }
  return out
}

/** Event structure: what the frame shown waits for. */
export function eventMenu(n: Node): (MenuItem | null)[] {
  const list: string[] = n.props.frames, f = n.show ?? 0, own = split(list[f])
  const others = new Set(list.flatMap((l, k) => (k === f ? [] : split(l))))
  const item = (word: string, text: string): MenuItem => ({ text, ticked: own.includes(word), off: others.has(word), do: () => {
    const next = own.includes(word) ? own.filter((w) => w !== word) : [...own, word]
    edit((d) => E.setProps(d, n.id, { frames: list.map((l, k) => (k === f ? next.join(',') : l)) }))
  } })
  const doc = get().doc, own_ = (id: string) => own.some((w) => cut(w)[1] === id)
  const parts = doc.nodes.filter((q) => q.panel && q.kind !== 'decor' && spec(q.kind).panel)
  const kinds = (on: string, id: string) => events.filter((e) => e.on.includes(on)).map((e) => item(`${e.id}:${id}`, e.title))
  const named = [...new Set([...userEvents(doc), ...list.flatMap(split).filter((w) => w.startsWith('user:')).map((w) => w.slice(5))])]
  return [item('timeout', 'Timeout: nothing has happened for a while'), null,
    ...parts.map((c): MenuItem => ({ text: `“${c.label}”`, ticked: own_(c.id), sub: () => [...(c.kind.endsWith('_control') ? [item(`change:${c.id}`, 'Value Change')] : []), ...kinds('control', c.id)] })), null,
    { text: 'Front Panel', ticked: own_('*'), sub: () => kinds('pane', '*') },
    { text: 'User events', ticked: own.some((w) => w.startsWith('user:')), sub: () => (named.length ? named.map((u) => item(`user:${u.replace(/,/g, ' ')}`, `“${u}”`)) : [{ text: 'Put “Generate User Event” on the diagram first', off: true, do: () => {} }]) }]
}
export function eventName(label: string, name: (id: string) => string | undefined): string {
  return split(label).map((w) => {
    const [what, id] = cut(w), title = eventKind(what)?.title ?? 'Value Change'
    return what === 'timeout' ? 'Timeout' : what === 'user' ? `User event “${id}”` : `${id === '*' ? 'Front Panel' : `“${name(id) ?? 'gone'}”`}: ${title}`
  }).join(', ') || 'choose an event…'
}
