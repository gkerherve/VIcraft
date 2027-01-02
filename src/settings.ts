// What can be set of a node, as entries for its right-click menu.
import { cut, eventKind, events, split, userEvents } from './events'
import * as E from './edit'
import { type Part, blank, byName, chosen, clusterOf, fresh, isCluster, kinds, parts } from './clusters'
import { convert, fromLine, isList, listTypes, toLine } from './lists'
import { facesMenu } from './Toolbars'
import { type Scalar, asWhat, valueAs, replace, retype, scalarOf, turn } from './turn'
import { readComplex } from './complex'
import { type Shape, itemsOf, listed, plain, shapesOf, skins, tones, tabLooks } from './faces'
import { worded } from './art'
import { formats } from './format'
import { hasFormula } from './equation'
import { properties, propertiesOf } from './looks'
import { isCoded, isLocal, isProp, type Node, type Wire, inputs, spec, typeName } from './model'
import { type MenuItem, clusterAt, edit, findPorts, get, set } from './store'
import { isGraph, plotSettings } from './plotSettings'
import { rename } from './subvi'

const show = (s: string) => s.replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')
const read = (s: string) => s.replace(/\\n/g, '\n').replace(/\\r/g, '\r').replace(/\\t/g, '\t')
const carried = ['[dbl]', '[i32]', '[bool]', '[str]', '[[dbl]]', 'err', 'board', 'serial', 'task', 'img', 'cdb', '[cdb]', 'variant']
const portName = (p: string) => (p === 'Simulated' ? 'Simulated Arduino' : p === 'Simulated Pi' ? 'Simulated Raspberry Pi' : p === 'Raspberry Pi' ? 'This Raspberry Pi' : p === 'Loopback' ? 'Loopback (for testing)' : p.replace(/^\/dev\/(cu\.)?/, ''))

/** All of the front panel in one look. */
export const dress = (skin: string) => edit((d) => ({ ...d, nodes: d.nodes.map((q) => (q.panel ? { ...q, props: { ...q.props, skin } } : q)) }))
export const looksMenu = (): MenuItem => ({ text: 'Look of all controls', sign: '◩', sub: () => skins.map(([v, t]) => ({ text: t, do: () => dress(v) })) })

export function settings(n: Node): (MenuItem | null)[] {
  const s = spec(n.kind), now = () => get().doc.nodes.find((q) => q.id === n.id) ?? n
  const give = (p: Record<string, any>, name = '') => edit((d) => E.setProps(d, n.id, p), name && `prop${name}${n.id}`)
  const num = (name: string, text: string, whole = false): MenuItem => ({ text, field: { value: n.props[name], number: true, whole, give: (v) => give({ [name]: v }, name) } })
  const words = (name: string, text: string): MenuItem => ({ text, field: { value: n.props[name], give: (v) => give({ [name]: v }, name) } })
  const choice = (name: string, text: string, options: [string | number, string][], put = (v: any) => give({ [name]: v })): MenuItem =>
    ({ text, note: options.find((o) => o[0] === n.props[name])?.[1], sub: () => options.map(([v, t]) => ({ text: t, ticked: now().props[name] === v, do: () => put(v) })) })
  const group = (text: string, list: MenuItem[]): MenuItem => ({ text, sub: () => list })
  const numeric = n.kind === 'num_control' || n.kind === 'num_indicator'
  const out: (MenuItem | null)[] = []

  if (n.kind === 'subvi') out.push({ text: 'Name', field: { value: n.ports?.title, give: (v) => edit((d) => rename(d, n.props.sub, v), `sub${n.props.sub}`) } })
  if (n.kind === 'decor' && ['words', 'title', 'frame'].includes(n.props.style)) out.push(words('text', 'Text'), { text: 'Text size', field: { value: n.props.size ?? (n.props.style === 'title' ? 24 : 13), number: true, whole: true, give: (v) => give({ size: Math.max(6, Math.min(200, v)) }, 'size') } })
  if (n.kind !== 'decor' && n.kind !== 'subvi' && n.kind !== 'wire_end' && !/^(local|prop)_/.test(n.kind)) out.push({ text: 'Label', field: { value: n.label, give: (v) => edit((d) => E.change(d, n.id, { label: v }), `label${n.id}`) } })
  if (isLocal(n)) {
    out.push({ text: 'Stands for', note: n.label || 'nothing yet', sub: () => get().doc.nodes.filter((q) => spec(q.kind).panel && q.kind !== 'decor').map((q) => ({ text: q.label, ticked: now().props.of === q.id, do: () => give({ of: q.id }) })) },
      ...(isProp(n) ? [{ text: 'Property', note: properties.find((q) => q[0] === n.props.prop)?.[2], sub: () => { const of = get().doc.nodes.find((q) => q.id === now().props.of); return (of ? propertiesOf(of) : properties).map(([prop, , text]) => ({ text, ticked: now().props.prop === prop, do: () => give({ prop }) })) } }] : []),
      ...(isProp(n) && /^cursor_/.test(n.props.prop) ? [{ text: 'Which cursor', note: n.props.cursor >= 0 ? String(n.props.cursor) : 'the active one', sub: () => [-1, 0, 1, 2, 3].map((k) => ({ text: k < 0 ? 'The active one' : String(k), ticked: (now().props.cursor ?? -1) === k, do: () => give({ cursor: k }) })) }] : []),
      { text: /_(read|get)$/.test(n.kind) ? 'Change to write' : 'Change to read', do: () => edit((d) => { const free = E.remove(d, new Set(d.wires.filter((w) => w.from.node === n.id || w.to.node === n.id).map((w) => w.id))); return E.change(free, n.id, { kind: ({ local_read: 'local_write', local_write: 'local_read', prop_get: 'prop_set', prop_set: 'prop_get' } as Record<string, string>)[n.kind] }) }) })
  }
  if (hasFormula(n.kind)) out.push({ text: 'Equation builder…', do: () => set({ equation: n.id }) })
  if (isCoded(n) && n.kind !== 'dll_node') {
    const types = [...carried.filter((t) => !['err', 'board', 'serial', 'task', 'img'].includes(t)), 'dbl', 'i32', 'bool', 'str'].sort((a, b) => a.length - b.length)
    out.push({ text: 'Add input', do: () => edit((d) => E.addName(d, n.id, 'ins')) }, { text: 'Add output', do: () => edit((d) => E.addName(d, n.id, 'outs')) })
    for (const [side, word] of [['ins', 'Input'], ['outs', 'Output']] as const) (n.props[side] as string[]).forEach((name, k) => out.push({ text: `${word} “${name}”`, note: side === 'outs' && n.props.types ? typeName(n.props.types[k] ?? 'dbl') : undefined, sub: () => [
      ...(side === 'outs' && n.props.types ? [...types.map((t): MenuItem => ({ text: typeName(t), ticked: (now().props.types[k] ?? 'dbl') === t, do: () => give({ types: now().props.outs.map((_: string, j: number) => (j === k ? t : now().props.types[j] ?? 'dbl')) }) })), null] : []),
      { text: `Remove “${name}”`, do: () => edit((d) => E.dropName(d, n.id, side, k)) }] }))
    if (n.kind === 'python_node') {
      const found = get().ports.python ?? []
      out.push(null, { text: 'Python to use', note: n.props.python ? '' : 'the first one found', sub: () => [{ text: 'The first one found', ticked: !now().props.python, do: () => give({ python: '' }) }, ...found.map((p): MenuItem => ({ text: p, ticked: now().props.python === p, do: () => give({ python: p }) })), null, { text: 'Another', field: { value: now().props.python, give: (v) => give({ python: v }, 'python') } }] },
        { text: 'Folder of my own modules', field: { value: n.props.folder, give: (v) => give({ folder: v }, 'folder') } })
      findPorts()
    }
  }
  if (n.kind === 'feedback') out.push(num('delay', 'Delay, in turns', true))
  if (n.kind === 'num_const') out.push(n.props.rep === 'cdb' ? { text: 'Value', field: { value: n.props.value, give: (v) => { const q = readComplex(String(v)); if (q) give({ value: q }, 'value') } } } : num('value', 'Value', n.props.rep === 'i32'))
  if (n.kind === 'array_control' || n.kind === 'array_const') out.push(choice('type', 'Elements', listTypes, (type) => give({ type, value: convert(type, now().props.value) })))
  if (n.kind === 'cluster_control' || n.kind === 'cluster_const') out.push(...clusterMenu(n, give, now))
  if (byName(n.kind)) {
    const all = parts(clusterAt(get(), n.id)), names = () => chosen(now())
    const set = (list: string[]) => edit((d) => E.tidy(E.setProps(d, n.id, { names: list })))
    // Taking a row out moves the wires of those below it up.
    const drop = (k: number) => edit((d) => {
      const at = (w: Wire) => (n.kind === 'bundle_name' ? w.to : w.from), row = (w: Wire) => (at(w).node === n.id && at(w).port.startsWith('element ') ? +at(w).port.slice(8) : -1)
      const wires = d.wires.filter((w) => row(w) !== k).map((w) => (row(w) > k ? { ...w, [n.kind === 'bundle_name' ? 'to' : 'from']: { node: n.id, port: `element ${row(w) - 1}` } } : w))
      return E.tidy(E.setProps({ ...d, wires }, n.id, { names: names().filter((_, i) => i !== k) }))
    })
    chosen(n).forEach((name, k) => out.push({ text: `Row ${k + 1}`, note: name || 'choose…', sub: () => [...(all.length ? all.map((p): MenuItem => ({ text: p.name, note: typeName(p.type), ticked: names()[k] === p.name, do: () => set(names().map((q, i) => (i === k ? p.name : q))) })) : [{ text: 'Wire a cluster to it first', off: true, do: () => {} }]), null, { text: 'Remove this row', off: names().length < 2, do: () => drop(k) }] }))
    out.push({ text: 'Add a row', do: () => set([...names(), all.find((p) => !names().includes(p.name))?.name ?? '']) }, { text: 'All elements', off: !all.length, do: () => set(all.map((p) => p.name)) })
  }
  if (n.kind === 'array_to_cluster') out.push({ text: 'Cluster size', field: { value: n.props.n, number: true, whole: true, give: (k) => { if (k >= 1 && k <= 256) give({ n: k }, 'n') } } })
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
  if (style === 'pages') out.push({ text: 'Tabs', note: tabLooks.find((q) => q[0] === (n.props.tabs ?? ''))?.[1], sub: () => tabLooks.map(([v, t]) => ({ text: t, ticked: (now().props.tabs ?? '') === v, stay: true, do: () => give({ tabs: v }) })) })
  if (listed.has(style)) out.push({ text: 'Choices', sign: '☰', field: { value: itemsOf(n.props).join(', '), give: (v) => give({ items: v }, 'items') } })
  if (shapes && !isGraph(n.kind)) out.push({ text: 'Colour', sign: '🎨', note: n.props.tone || 'Automatic', sub: () => [{ text: 'Automatic', ticked: !now().props.tone, stay: true, do: () => give({ tone: '' }) }, { text: '', colours: { list: tones, value: now().props.tone, give: (v: string) => give({ tone: v }, 'tone') } }] })
  if (s.panel && n.kind !== 'decor') out.push({ text: 'Look', sign: '◩', note: skins.find((q) => q[0] === (n.props.skin ?? ''))?.[1], sub: () => [...skins.map(([v, t]) => ({ text: t, ticked: (now().props.skin ?? '') === v, stay: true, do: () => give({ skin: v }) })), null, { text: 'Use this look for all', do: () => dress(now().props.skin ?? '') }] })
  if (worded.has(style)) out.push(words('text', 'Text on it'))
  if (numeric || n.kind === 'num_const') out.push(choice('rep', 'Representation', [['dbl', 'DBL (real number)'], ['i32', 'I32 (integer)'], ['cdb', 'CDB (complex number)']], (rep: Scalar) => give({ rep, ...(now().props.value !== undefined ? { value: valueAs(now().props.value, rep) } : {}), ...(rep === 'cdb' && numeric ? { style: 'numeric' } : {}) })))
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
      const all = get().ports[n.kind === 'pi_open' ? 'pi' : n.kind === 'arduino_open' ? 'board' : 'serial'], port = now().props.port
      return (all.includes(port) ? all : [...all, port]).map((p: string) => ({ text: portName(p) + (all.includes(p) ? '' : ' (not connected)'), ticked: p === port, do: () => give({ port: p }) }))
    } })
  }
  if (n.kind === 'serial_open') out.push(
    choice('data', 'Data bits', [[8, '8'], [7, '7'], [6, '6'], [5, '5']]), choice('parity', 'Parity', [['none', 'None'], ['even', 'Even'], ['odd', 'Odd']]),
    choice('stop', 'Stop bits', [[1, '1'], [2, '2']]), choice('flow', 'Flow control', [['none', 'None'], ['hardware', 'RTS/CTS'], ['software', 'XON/XOFF']]))

  // Inputs that nothing is wired to take a value from here.
  const open = inputs(n).filter((p) => p.default != null && typeof p.default !== 'object' && !get().doc.wires.some((w) => w.to.node === n.id && w.to.port === p.name))
  for (const p of open) {
    const text = p.label ?? p.name, v = n.inputs[p.name] ?? p.default
    const put = (value: any) => edit((d) => E.change(d, n.id, (q) => ({ inputs: { ...q.inputs, [p.name]: value } })), `in${p.name}${n.id}`)
    if (p.choices) { out.push({ text: text[0].toUpperCase() + text.slice(1), note: p.choices[v], sub: () => p.choices!.map((t, k) => ({ text: t, stay: true, ticked: (now().inputs[p.name] ?? p.default) === k, do: () => put(k) })) }); continue }
    out.push(p.type === 'bool' ? { text, ticked: !!v, do: () => put(!v) } : p.type === 'str' ? { text, field: { value: show(v), give: (q) => put(read(q)) } } : { text, field: { value: v, number: true, whole: p.type === 'i32', give: put } })
  }
  return out
}

/** The elements of a cluster control or constant. */
function clusterMenu(n: Node, give: (p: Record<string, any>, name?: string) => void, now: () => Node): (MenuItem | null)[] {
  const list = () => parts(now().props.type), values = (): any[] => list().map((p, k) => now().props.value?.[k] ?? blank(p.type))
  const put = (l: Part[], v: any[], join = '') => { give({ type: clusterOf(l), value: v }, join); const m = now(); if (m.panel) { const h = E.panelSize(m).h; if (m.panel.h < h) edit((d) => E.change(d, n.id, { panel: { ...m.panel!, h } })) } }
  const at = <T,>(l: T[], k: number, v: T) => l.map((q, i) => (i === k ? v : q))
  const one = (p: Part, k: number): MenuItem => ({ text: p.name, note: kinds.find((q) => q[0] === p.type)?.[1] ?? typeName(p.type), sub: (): (MenuItem | null)[] => {
    const v = values()[k], set = (x: any) => put(list(), at(values(), k, x), `value${k}`)
    const swap = (l: any[], j: number) => at(at(l, k, l[j]), j, l[k])
    return [
      { text: 'Name', field: { value: p.name, give: (name) => put(at(list(), k, { ...list()[k], name: fresh(list(), String(name), k) }), values(), `name${k}`) } },
      { text: 'Type', note: kinds.find((q) => q[0] === p.type)?.[1], sub: () => kinds.map(([type, text]) => ({ text, ticked: list()[k]?.type === type, do: () => put(at(list(), k, { ...list()[k], type }), at(values(), k, isList(type) ? convert(type, v) : blank(type))) })) },
      ...(n.kind === 'cluster_const' ? [p.type === 'bool' ? { text: 'Value: true', ticked: !!v, do: () => set(!v) } : isList(p.type) ? { text: 'Value', field: { value: toLine(v), give: (t: string) => { const q = fromLine(p.type, t); if (q) set(q) } } } : isCluster(p.type) ? { text: 'Its values come from the wire', off: true, do: () => {} } : { text: 'Value', field: { value: v, number: p.type !== 'str', whole: p.type === 'i32', give: set } }] : []),
      null, { text: 'Move up', off: !k, do: () => put(swap(list(), k - 1), swap(values(), k - 1)) }, { text: 'Move down', off: k > list().length - 2, do: () => put(swap(list(), k + 1), swap(values(), k + 1)) },
      { text: 'Remove', off: list().length < 2, do: () => put(list().filter((_, i) => i !== k), values().filter((_, i) => i !== k)) },
    ]
  } })
  return [{ text: 'Elements', note: String(list().length), sub: () => list().map(one) },
    { text: 'Add an element', sub: () => kinds.map(([type, text]) => ({ text, do: () => put([...list(), { name: fresh(list(), text.split(' (')[0]), type }], [...values(), blank(type)]) })) }, null]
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

const scalars: [Scalar, string][] = [['dbl', 'Number (DBL)'], ['i32', 'Whole number (I32)'], ['cdb', 'Complex number (CDB)'], ['bool', 'Boolean'], ['str', 'String']]
/** Control, indicator or constant, its type, or something else in its place. Not while it runs. */
export function turnMenu(n: Node): (MenuItem | null)[] {
  const as = asWhat(n), now = scalarOf(n), off = get().running, types = () => get().types
  if (n.kind === 'decor' || (!spec(n.kind).panel && !as)) return []
  return [
    ...(as ? (['control', 'indicator', 'const'] as const).filter((q) => q !== as).map((q): MenuItem => ({ text: `Change to ${q === 'const' ? 'constant' : q}`, off, do: () => edit((d) => turn(d, n.id, q, types())) })) : []),
    ...(now ? [{ text: 'Change type', note: scalars.find((q) => q[0] === now)![1], off, sub: () => scalars.map(([t, text]) => ({ text, ticked: t === now, do: () => edit((d) => retype(d, n.id, t, types())) })) }] : []),
    ...(spec(n.kind).panel ? [{ text: 'Replace with', off, sub: () => facesMenu((e) => edit((d) => replace(d, n.id, e, types()))) }] : []), null,
  ]
}

/** For a control or an indicator: a local variable that stands for it. */
export const localMenu = (n: Node): MenuItem[] => (n.kind === 'decor' ? [] : [{ text: 'Create a local variable', sub: () => ([['local_read', 'That reads it'], ['local_write', 'That writes it']] as const).map(([kind, text]) => ({ text, off: kind === 'local_read' && /^chart$|graph$/.test(n.kind), do: () => edit((d) => { const [next, q] = E.addLocal(d, n.id, kind); set({ selected: new Set([q.id]) }); return next }) })) },
  { text: 'Create a property node', sub: () => propertiesOf(n).map(([prop, , text]) => ({ text, sub: () => ([['prop_set', 'That changes it'], ['prop_get', 'That reads it']] as const).map(([kind, text]) => ({ text, do: () => edit((d) => { const [next, q] = E.addLocal(d, n.id, kind, { prop }); set({ selected: new Set([q.id]) }); return next }) })) })) }])
