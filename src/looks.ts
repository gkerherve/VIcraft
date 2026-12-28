// Property Nodes: what a running program changes of the look of its panel.
import table from '../engine/looks.json'
import type { Node, Props } from './model'

/** Name, type, title. */
export const properties = table as [string, string, string][]
export const propTitle = (name: string) => properties.find((q) => q[0] === name)?.[2].replace(/ \(.*/, '') ?? 'choose…'
export type Looks = Record<string, any>

const plots = /^chart$|graph$/
/** Which properties something on the panel has. */
export function propertiesOf(n: Node): [string, string, string][] {
  const plot = plots.test(n.kind), number = /^num_/.test(n.kind)
  return properties.filter(([p]) => {
    if (['xmin', 'xmax', 'xlabel', 'ylabel', 'names'].includes(p)) return plot
    if (p === 'min' || p === 'max') return plot || number
    if (p === 'items') return number
    if (p === 'texts') return /^bool_/.test(n.kind)
    if (p === 'region') return n.kind === 'img_view'
    if (p.startsWith('cursor')) return /^(xy_)?graph$/.test(n.kind)
    if (p === 'colour') return !plot && n.kind !== 'img_view'
    return true
  })
}
/** The control as it looks now. */
export function dressed(n: Node, l?: Looks): Node {
  if (!l) return n
  const p: Props = { ...n.props }, list = (v: any) => (Array.isArray(v) ? v.map((t) => String(t).replaceAll(',', '‚')).join(', ') : '')
  for (const [k, v] of Object.entries(l)) {
    if (k === 'min' || k === 'max') { if (Number.isFinite(v)) { p[k] = v; if (plots.test(n.kind)) p.auto = false } }
    else if (k === 'xmin' || k === 'xmax') { if (Number.isFinite(v)) { p[k] = v; p.xauto = false } }
    else if (k === 'items' || k === 'names') p[k] = list(v)
    else if (k === 'colour') p.tone = `#${(v & 0xffffff).toString(16).padStart(6, '0')}`
    else if (k === 'cursors') p.cursorsNow = v
    else if (k === 'xlabel' || k === 'ylabel' || k === 'texts' || k === 'region') p[k] = v
  }
  return { ...n, label: typeof l.label === 'string' ? l.label : n.label, props: p }
}
