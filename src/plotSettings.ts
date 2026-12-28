// Everything that can be set of a graph, for its right-click menu.
import * as E from './edit'
import { type Curve, curve, dashes, legends, looks, maps, markers, swatches } from './draw'
import { formats } from './format'
import type { Node, Props } from './model'
import { type MenuItem, edit, get, getLive } from './store'

export const isGraph = (kind: string) => kind === 'chart' || kind.endsWith('graph')
const views: Record<string, [string, string][]> = {
  xy_graph: [['xy', 'Straight axes'], ['polar', 'Polar: X is an angle']],
  intensity_graph: [['heat', 'Intensity map'], ['contour', 'Contour lines'], ['surface', '3D surface'], ['waterfall', 'Waterfall']],
  stat_graph: [['histogram', 'Histogram'], ['box', 'Box plot'], ['violin', 'Violin plot'], ['columns', 'Columns'], ['rows', 'Horizontal bars'], ['radar', 'Radar'], ['pie', 'Pie'], ['donut', 'Ring']],
}

export function plotSettings(n: Node): MenuItem[] {
  const p = (): Props => get().doc.nodes.find((q) => q.id === n.id)?.props ?? n.props
  const give = (v: Props, name = '') => edit((d) => E.setProps(d, n.id, v), name && `prop${name}${n.id}`)
  const num = (name: string, text: string, or: number, whole = false): MenuItem => ({ text, field: { value: p()[name] ?? or, number: true, whole, give: (v) => give({ [name]: v }, name) } })
  const words = (name: string, text: string): MenuItem => ({ text, field: { value: p()[name] ?? '', give: (v) => give({ [name]: v }, name) } })
  const tick = (name: string, text: string, or = false): MenuItem => ({ text, ticked: p()[name] ?? or, stay: true, do: () => give({ [name]: !(p()[name] ?? or) }) })
  const choice = (name: string, text: string, list: [string, string][], or = list[0][0]): MenuItem =>
    ({ text, note: list.find((o) => o[0] === (p()[name] ?? or))?.[1], sub: () => list.map(([v, t]) => ({ text: t, ticked: (p()[name] ?? or) === v, stay: true, do: () => give({ [name]: v }) })) })
  const colour = (name: string, text: string): MenuItem => ({ text, note: p()[name] || 'Automatic', sub: () => [{ text: 'Automatic', ticked: !p()[name], stay: true, do: () => give({ [name]: '' }) }, { text: '', colours: { list: ['#10151c', '#000000', '#2b2f36', '#5c6570', '#a3b2c3', '#e4e7ea', '#ffffff', ...swatches(p())], value: p()[name], give: (v) => give({ [name]: v }, name) } }] })
  const group = (text: string, sub: () => (MenuItem | null)[], note?: string): MenuItem => ({ text, sub, note })
  const all = n.kind, now = p(), view = now.view ?? views[all]?.[0][0]
  const curves = ['chart', 'graph', 'xy_graph'].includes(all), stat = all === 'stat_graph', map = all === 'intensity_graph'
  const axis = (a: 'x' | 'y' | 'r', auto: string, lo: string, hi: string, logs = true): (MenuItem | null)[] => [
    words(`${a}label`, 'Title'), null,
    tick(auto, 'Autoscale', true), num(lo, 'Minimum', 0), num(hi, 'Maximum', 10), null,
    ...(logs ? [tick(`${a}log`, 'Logarithmic')] : []), ...(a !== 'r' ? [tick(`${a}rev`, 'Reversed'), tick(`${a}grid`, 'Grid lines', true)] : []),
    choice(`${a}format`, 'Numbers', formats.filter((f) => !['hex', 'bin'].includes(f[0]))), num(`${a}digits`, 'Digits', 2, true)]

  const out: MenuItem[] = []
  if (views[all]) out.push(choice('view', all === 'xy_graph' ? 'Axes' : 'Type of plot', views[all]))
  if (curves) out.push(group('Type of plot', () => looks.map(([v, t]) => ({ text: t, stay: true, ticked: curve(p(), 0).look === v, do: () => give({ look: v, looks: '', curves: (p().curves ?? []).map((c: Curve) => ({ ...c, look: undefined })) }) })), looks.find((l) => l[0] === curve(now, 0).look)?.[1]))
  // One menu for each curve, as many as there are now or have been set.
  if (curves || (stat && !['pie', 'donut'].includes(view))) out.push(group(stat ? 'Groups' : 'Curves', () => {
    const v = getLive().values[n.id], seen = v?.groups?.length ?? v?.xy?.length ?? v?.plots?.length ?? getLive().charts[n.id]?.length ?? 0
    const count = Math.min(24, Math.max(1, seen, p().curves?.length ?? 0, String(p().names ?? '').split(',').length))
    return Array.from({ length: count }, (_, k): MenuItem => {
      const c = () => curve(p(), k)
      const put = (v: Curve, name = '') => give({ curves: Array.from({ length: Math.max(k + 1, p().curves?.length ?? 0) }, (_, j) => ({ ...p().curves?.[j], ...(j === k ? v : {}) })) }, name && `${name}${k}`)
      const of = (text: string, list: [string, string][], key: 'look' | 'dash' | 'marker'): MenuItem => ({ text, note: list.find((o) => o[0] === c()[key])?.[1], sub: () => list.map(([v, t]) => ({ text: t, stay: true, ticked: c()[key] === v, do: () => put({ [key]: v }) })) })
      return { dot: c().colour, ...group(c().name || `${stat ? 'Group' : 'Curve'} ${k}`, () => [
        { text: 'Name', field: { value: c().name, give: (v) => put({ name: v }, 'name') } },
        ...(stat ? [] : [of('Look', looks, 'look')]),
        { text: 'Colour', dot: c().colour, sub: () => [{ text: '', colours: { list: swatches(p()), value: c().colour, give: (v) => put({ colour: v }, 'colour') } }] },
        ...(stat ? [] : [
          { text: 'Line width', field: { value: c().width, number: true, give: (v: number) => put({ width: Math.max(0.3, Math.min(20, v)) }, 'width') } } as MenuItem,
          of('Line style', dashes, 'dash'), of('Point', markers, 'marker'),
          { text: 'Point size', field: { value: c().size, number: true, give: (v: number) => put({ size: Math.max(1, Math.min(40, v)) }, 'size') } } as MenuItem,
          { text: 'On an axis at the right', stay: true, ticked: c().right, do: () => put({ right: !c().right }) } as MenuItem,
          { text: 'Hidden', stay: true, ticked: c().hide, do: () => put({ hide: !c().hide }) } as MenuItem])]) }
    })
  }))
  if (stat && !['histogram', 'box', 'violin'].includes(view)) out.push(words('cats', 'Names, comma between'))
  if (view === 'histogram') out.push(num('bins', 'Bins', 20, true), tick('stats', 'Show the statistics', true), tick('normal', 'Draw the normal curve'))
  if (['columns', 'rows'].includes(view)) out.push(tick('numbers', 'Values on the bars'))
  if (curves) out.push(tick('stacked', 'Stack the bars'))
  if (view === 'polar') out.push(tick('radians', 'Angles in radians'))
  if (map) out.push(choice('map', 'Colours', maps), group('Colour range', () => [tick('auto', 'Autoscale', true), num('min', 'Minimum', 0), num('max', 'Maximum', 10)]))
  if (view === 'heat') out.push(tick('contours', 'Contour lines too'), tick('blend', 'Smooth between the cells'))
  if (view === 'contour' || view === 'heat') out.push(num('levels', 'Contour lines', 10, true), tick('scale', 'Colour scale', true))

  const straight = curves && view !== 'polar'
  if (/^(xy_)?graph$/.test(n.kind) && straight) out.push(group('Cursors', () => [0, 1, 2, 3, 4].map((k) => ({ text: k ? String(k) : 'None', ticked: (p().cursors ?? 0) === k, do: () => give({ cursors: k }) })), p().cursors ? String(p().cursors) : 'none'))
  if (straight) out.push(group('X axis', () => axis('x', 'xauto', 'xmin', 'xmax')), group('Y axis', () => axis('y', 'auto', 'min', 'max')), group('Right axis', () => axis('r', 'rauto', 'rmin', 'rmax')))
  else if (map) out.push(
    group('X axis', () => [words('xlabel', 'Title'), null, tick('xauto', 'Count the columns', true), num('xmin', 'First', 0), num('xmax', 'Last', 10), null, tick('xrev', 'Reversed')]),
    group('Y axis', () => [words('ylabel', 'Title'), null, tick('yspan', 'Own range'), num('ymin', 'First', 0), num('ymax', 'Last', 10), null, tick('yrev', 'Reversed')]))
  else if (!['pie', 'donut'].includes(view)) out.push(group(view === 'polar' || view === 'radar' ? 'Range' : 'Axes', () => [...(view === 'polar' || view === 'radar' ? [] : [words('xlabel', 'X title'), words('ylabel', 'Y title'), null]), tick('auto', 'Autoscale', true), num('min', 'Minimum', 0), num('max', 'Maximum', 10)]))
  if (n.kind === 'chart') out.push(num('history', 'History (samples)', 1024, true))
  if (!map) out.push(choice('legend', 'Legend', ['chart', 'graph', 'xy_graph'].includes(all) && straight ? legends : legends.filter((l) => l[0] === 'top' || l[0] === 'none')))
  out.push(group('Colours and text', () => [
    { ...choice('theme', 'Theme', [['auto', 'As the program'], ['dark', 'Dark'], ['light', 'Light']], 'auto') }, colour('back', 'Background'), colour('gridink', 'Grid'), colour('ink', 'Text'), num('text', 'Text size', 11, true), tick('reading', 'Values under the pointer', true)]))
  return out
}
