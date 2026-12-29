import { expect, test } from 'vitest'
import type { Node } from './model'
import { hidden, isTab, onTab, pageOf, settle, withPages } from './pages'

const at = (id: string, x: number, y: number, props: Record<string, unknown> = {}, w = 100, h = 60): Node =>
  ({ id, kind: 'num_indicator', label: id, x: 0, y: 0, props, panel: { x, y, w, h } }) as unknown as Node
const tab = (id: string, value: number, x = 0, y = 0): Node =>
  ({ id, kind: 'num_control', label: id, x: 0, y: 0, props: { style: 'pages', value, items: 'A, B' }, panel: { x, y, w: 400, h: 300 } }) as unknown as Node

test('a page is read from its text', () => {
  expect(pageOf(at('a', 0, 0, { page: 't#2' }))).toEqual(['t', 2])
  expect(pageOf(at('a', 0, 0, { page: 'a#b#0' }))).toEqual(['a#b', 0])
  expect(pageOf(at('a', 0, 0))).toBeNull()
  expect(pageOf(at('a', 0, 0, { page: 't#x' }))).toBeNull()
  expect(isTab(tab('t', 0))).toBe(true)
  expect(isTab(at('a', 0, 0))).toBe(false)
})

test('only the page in front shows, stopped or running', () => {
  const nodes = [tab('t', 1), at('a', 10, 50, { page: 't#0' }), at('b', 10, 50, { page: 't#1' }), at('free', 500, 0)]
  expect(nodes.map((n) => hidden(n, nodes))).toEqual([false, true, false, false])
  // While it runs the tab's value of that moment counts.
  expect(hidden(nodes[1], nodes, 0)).toBe(false)
  expect(hidden(nodes[2], nodes, 0)).toBe(true)
})

test('what lived on a tab that is gone shows again', () => {
  const nodes = [at('a', 10, 50, { page: 't#3' })]
  expect(hidden(nodes[0], nodes)).toBe(false)
})

test('dropped on a tab it lives on the page in front, dragged off it on none', () => {
  const nodes = [tab('t', 1), at('a', 100, 100), at('b', 900, 100, { page: 't#0' })]
  const after = settle(nodes, new Set(['a', 'b']))
  expect(after[1].props.page).toBe('t#1')
  expect(after[2].props.page).toBeUndefined()
  // What was not moved is left alone.
  expect(settle(nodes, new Set(['a']))[2].props.page).toBe('t#0')
})

test('a tab takes along what lives on it', () => {
  const nodes = [tab('t', 0), at('a', 10, 50, { page: 't#0' }), at('b', 10, 50, { page: 't#1' }), at('c', 900, 0)]
  expect(onTab(nodes, 't')).toEqual(['a', 'b'])
  expect([...withPages(nodes, new Set(['t']))].sort()).toEqual(['a', 'b', 't'])
  // Moved with their tab, those of the page behind keep their page.
  expect(settle(nodes, new Set(['t', 'a', 'b']))[2].props.page).toBe('t#1')
})
