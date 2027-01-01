// Everything there is to put down, by the names people know. A numeric control
// has many faces.
import { allShapes, booleans, decorations, lists, lookName, numbers, skins, texts, undress } from './faces'
import { type Props, type Spec, catalogue, colours } from './model'

export interface Entry { kind: string; title: string; group: string; symbol: string; props?: Props; panel: boolean; colour?: string; /** A sub-VI's own. */ icon?: string }

const faces: Record<string, [string, Props, string][]> = {
  array_control: [['Numeric Array Control', { type: '[dbl]' }, '[1.2]'], ['Integer Array Control', { type: '[i32]' }, '[12]'], ['Boolean Array Control', { type: '[bool]' }, '[TF]'], ['String Array Control', { type: '[str]' }, '[abc]']],
  cluster_control: [['Cluster Control', {}, '{ }']], cluster_indicator: [['Cluster Indicator', {}, '{ }']],
  graph: [['Waveform Graph', {}, '∿'], ['Area Graph', { look: 'area' }, '◢'], ['Stairs Graph', { look: 'stairs' }, '▟'], ['Stem Graph', { look: 'stem' }, '⫯⫯']],
  xy_graph: [['XY Graph', {}, 'xy'], ['Scatter Graph', { look: 'points' }, '∴'], ['Bar Graph', { look: 'bars' }, '▂▅▃'], ['Polar Graph', { view: 'polar' }, '◎']],
  intensity_graph: [['Intensity Graph', { view: 'heat' }, '▦'], ['Contour Graph', { view: 'contour' }, '◍'], ['3D Surface Graph', { view: 'surface' }, '3D'], ['Waterfall Graph', { view: 'waterfall' }, '≋']],
  stat_graph: [['Histogram Graph', { view: 'histogram', normal: true }, '▁▆▂'], ['Box Plot', { view: 'box' }, '⊟'], ['Violin Plot', { view: 'violin' }, '⧫'], ['Column Chart', { view: 'columns' }, '▃▇'], ['Horizontal Bar Chart', { view: 'rows' }, '☰'], ['Radar Chart', { view: 'radar' }, '⬠'], ['Pie Chart', { view: 'pie' }, '◔'], ['Ring Chart', { view: 'donut' }, '◯']],
}
// Numbers, Booleans and texts: each shape once, as what it mostly is.
for (const [kind, list] of [['num', numbers], ['bool', booleans], ['str', texts]] as const) for (const as of ['control', 'indicator'] as const)
  faces[`${kind}_${as}`] = list.filter((q) => q.as === as).map((q) => [q.title, { style: q.style, ...q.props }, ''])
for (const [kind, list] of [['array_indicator', lists], ['decor', decorations]] as const) faces[kind] = list.map((q) => [q.title, { style: q.style, ...q.props }, ''])
faces.num_control.splice(1, 0, ['Integer Control', { style: 'numeric', rep: 'i32' }, ''])
faces.num_indicator.unshift(['Numeric Indicator', { style: 'numeric' }, ''])
const symbols: Record<string, string> = { str_control: 'abc', str_indicator: 'abc', array_indicator: '[ ]', chart: '∿→', graph: '∿', xy_graph: 'xy', while: '↻', for: 'N', case: '?', sequence: '▭▭', event: '⚡', num_const: '1.2', bool_const: 'T', str_const: '"a"', array_const: '[1,2]' }

const entry = (s: Spec): Entry => ({ kind: s.kind, title: s.title, group: s.group, symbol: s.symbol ?? symbols[s.kind] ?? '', panel: !!s.panel, colour: tint(s) })
function tint(s: Spec) {
  const t = (s.out[0]?.type ?? s.in[0]?.type ?? '').replace(/[[\]]/g, '')
  return colours[t === 'rep' || t === 'N' || t === 'D' || t === 'plot' || t === 'curve' || t === 'xy' || t === 'grid' || t === 'groups' ? 'dbl' : t === 'L' || t === 'B' ? 'bool' : t === 'C' ? 'cdb' : t === 'R' ? 'dbl' : t] ?? '#4a5160'
}
export const entries: Entry[] = catalogue.filter((s) => s.group).flatMap((s) => (faces[s.kind] ? faces[s.kind].map(([title, props, symbol]) => ({ ...entry(s), title, props, symbol, group: allShapes.find((q) => q.title === title)?.group ?? s.group, ...(props.type ? { colour: colours[props.type.slice(1, -1)] } : {}) })) : [entry(s)]))
  .concat([{ kind: 'num_const', title: 'Integer constant', group: 'Numeric', symbol: '12', props: { rep: 'i32' }, panel: false, colour: colours.i32 }])

/** The same tool in one of the looks. */
const worn = (e: Entry, skin: string): Entry => ({ ...e, title: `${e.title} (${lookName(skin)})`, props: { ...e.props, skin } })
/** "Silver: Paths" are the paths, in Silver. */
const made = new Map<string, Entry[]>()
export const inGroup = (group: string): Entry[] => {
  if (!made.has(group)) made.set(group, listOf(group))
  return made.get(group)!
}
const listOf = (group: string): Entry[] => {
  const [look, name] = group.split(': '), skin = name && skins.find((q) => q[0] && lookName(q[0]) === look)?.[0]
  return skin ? entries.filter((e) => e.group === name).map((e) => worn(e, skin)) : entries.filter((e) => e.group === group)
}
export const byTitle = (title: string): Entry | undefined => {
  const [plain, skin] = undress(title), e = entries.find((q) => q.title === plain)
  return e && skin ? worn(e, skin) : e
}

/** Those of `list` with these words in their name or group, best first. */
export const among = (list: Entry[], q: string) => {
  const text = q.toLowerCase().trim(), w = text.split(/\s+/)
  // What starts with the words comes first, then what has them in its name.
  const rank = (e: Entry) => { const t = e.title.toLowerCase(); return t.startsWith(text) ? 0 : w.every((s) => t.includes(s)) ? 1 : 2 }
  return list.filter((e) => w.every((s) => `${e.title} ${e.group} ${e.symbol}`.toLowerCase().includes(s))).sort((a, b) => rank(a) - rank(b))
}
