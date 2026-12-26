import { expect, test } from 'vitest'
import { curve, draw, marks, part, shades, value } from './draw'
import { catalogue } from './model'
import { looks } from './draw'

test('axes: there and back, also logarithmic and reversed', () => {
  for (const s of [{ lo: 2, hi: 12 }, { lo: 0.1, hi: 1000, log: true }, { lo: 5, hi: 9, rev: true }, { lo: 1, hi: 100, log: true, rev: true }]) {
    for (const v of [s.lo, s.lo * 1.5, s.hi]) expect(value(s, part(s, v))).toBeCloseTo(v)
  }
  expect(marks({ lo: 0.5, hi: 2000, log: true }, 5)).toEqual([1, 10, 100, 1000])
  expect(marks({ lo: 1, hi: 100, log: true }, 8)).toEqual([1, 2, 5, 10, 20, 50, 100])
  expect(marks({ lo: 0, hi: 1 }, 5)).toEqual([0, 0.2, 0.4, 0.6, 0.8, 1])
})
test('curves: older programs keep their names and looks', () => {
  const p = { names: 'A, B', looks: 'points, bars' }
  expect([0, 1, 2].map((k) => [curve(p, k).name, curve(p, k).look])).toEqual([['A', 'points'], ['B', 'bars'], ['', 'bars']])
  expect(curve({ ...p, curves: [{ name: 'New', look: 'area' }] }, 0)).toMatchObject({ name: 'New', look: 'area' })
  expect(shades('grey')[255]).toEqual([244, 244, 244])
})
// Every graph, in every form, with nothing, with little and with odd numbers.
test('nothing makes a picture fail', () => {
  const calls: any = new Proxy({}, { get: (_, k) => (k === 'measureText' ? (s: string) => ({ width: s.length * 6 }) : k === 'createImageData' ? (w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4) }) : () => {}), set: () => true })
  ;(globalThis as any).document ??= { createElement: () => ({ getContext: () => calls }) }
  const trace = (lo: any[], hi: any[] = []) => ({ first: 0, count: lo.length, step: 1, lo, hi })
  const group = (n: number, v: any) => ({ n, mean: v, sd: v, q: [v, v, v, v, v], reach: [v, v], out: [v], bins: [n, 0], fine: [n, 0, 0], data: [v, -1, null] })
  const values: Record<string, any[]> = {
    chart: [undefined], graph: [undefined, { x0: 0, dx: 1, plots: [] }, { x0: 0, dx: 1, plots: [trace([]), trace([1]), trace([null, 2, -3], [null, 3, 1])] }],
    xy_graph: [undefined, { xy: [] }, { xy: [[[], []], [[1], [2]], [[0, null, -5], [0, 1, null], [1, null, 2]]] }],
    intensity_graph: [undefined, { z: [], nx: 0, ny: 0, lo: null, hi: null }, { z: [[]], nx: 0, ny: 1, lo: null, hi: null }, { z: [[1]], nx: 1, ny: 1, lo: 1, hi: 1 }, { z: [[1, null, 2], [3, 4, 5]], nx: 3, ny: 2, lo: 1, hi: 5 }],
    stat_graph: [undefined, { groups: [], lo: null, hi: null }, { groups: [group(0, null)], lo: null, hi: null }, { groups: [group(3, 2), group(1, -4)], lo: -4, hi: 2 }],
  }
  const views: Record<string, string[]> = { xy_graph: ['xy', 'polar'], intensity_graph: ['heat', 'contour', 'surface', 'waterfall'], stat_graph: ['histogram', 'box', 'violin', 'columns', 'rows', 'radar', 'pie', 'donut'] }
  const more = [{}, { xlog: true, ylog: true, rlog: true }, { auto: false, xauto: false, min: 5, max: 5, xmin: 3, xmax: 1 }, { stacked: true, normal: true, numbers: true, contours: true, xrev: true, yrev: true, theme: 'light', legend: 'br', curves: [{ right: true }, { hide: true }], xlabel: 'x', ylabel: 'y', rlabel: 'r' }]
  let done = 0
  for (const kind of Object.keys(values)) for (const v of values[kind]) for (const view of views[kind] ?? ['']) for (const look of kind === 'graph' || kind === 'xy_graph' || kind === 'chart' ? looks.map((l) => l[0]) : ['line']) for (const m of more) for (const w of [320, 4]) {
    const props = { ...catalogue.find((s) => s.kind === kind)!.props, view, look, ...m }
    draw(calls, w, 200, { kind, props } as any, kind === 'chart' ? [trace([1, null, 3])] : undefined, v, { zoom: null, mouse: { x: w / 2, y: 100 }, from: null, spin: { a: 1, b: 0.5 } })
    done++
  }
  expect(done).toBeGreaterThan(1000)
})
