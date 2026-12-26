// Sends the engine what happens on the front panel.
import { call } from './api'
import { split } from './events'
import type { Doc } from './model'

const listeners = (d: Doc) => new Set(d.nodes.filter((n) => n.kind === 'event').flatMap((n) => (n.props.frames as string[]).flatMap(split)))
/** The running program itself wants this of the mouse on a graph, so the graph leaves it alone. */
export const heard = (s: { running: boolean; doc: Doc }, id: string, ...what: string[]) => s.running && [...listeners(s.doc)].some((w) => what.some((q) => w === `${q}:*` || w === `${q}:${id}`))
let waiting: object[] = [], busy = false
/** One request at a time, so that all arrive in order. */
async function send(e: object) {
  waiting.push(e)
  if (busy) return
  busy = true
  while (waiting.length) { const list = waiting; waiting = []; await call('events', { list }).catch(() => {}) }
  busy = false
}

/** Sends what happens on the front panel while a program runs that waits for it. Returns how to end it. */
export function listen(box: HTMLElement, now: () => { running: boolean; doc: Doc }): () => void {
  let of: Doc | null = null, wanted = new Set<string>()
  const off = new AbortController(), how = { signal: off.signal, capture: true, passive: true }
  const want = () => { const { doc } = now(); if (doc !== of) wanted = listeners(of = doc); return wanted }
  const tell = (event: string, on: string, d: object) => {
    if (!now().running || !want().has(`${event}:${on}`)) return false
    void send({ event, on, data: { ...d, source: now().doc.nodes.find((n) => n.id === on)?.label ?? '' } })
    return true
  }
  const widget = (t: EventTarget | null) => (t instanceof Element ? t.closest<HTMLElement>('[data-widget]')?.dataset.widget : undefined)
  const mods = (e: MouseEvent | KeyboardEvent) => [e.shiftKey && 'shift', e.ctrlKey && 'ctrl', e.altKey && 'alt', e.metaKey && 'cmd'].filter(Boolean).join('+')
  const mouse = (e: MouseEvent) => {
    const r = box.getBoundingClientRect()
    return { x: Math.round(e.clientX - r.left + box.scrollLeft), y: Math.round(e.clientY - r.top + box.scrollTop), button: [1, 3, 2][e.button] ?? e.button + 1, mods: mods(e) }
  }
  const both = (event: string, e: Event, d: object) => { const w = widget(e.target); return [tell(event, '*', d), !!w && tell(event, w, d)].some(Boolean) }
  let last = 0
  box.addEventListener('pointerdown', (e) => { both('mouse_down', e, { ...mouse(e), clicks: performance.now() - last < 400 ? 2 : 1 }); last = performance.now() }, how)
  box.addEventListener('dblclick', (e) => both('double_click', e, mouse(e)), how)
  // The button may be let go outside.
  let down = false
  box.addEventListener('pointerdown', () => { down = true }, how)
  addEventListener('pointerup', (e) => { if (down || box.contains(e.target as Element)) both('mouse_up', e, mouse(e)); down = false }, how)
  box.addEventListener('pointermove', (e) => both('mouse_move', e, mouse(e)), how)
  box.addEventListener('wheel', (e) => both('mouse_wheel', e, { ...mouse(e), wheel: Math.round(e.deltaY) }), how)
  let over: string | undefined
  const cross = (to: string | undefined, e: MouseEvent) => { if (to === over) return; if (over) tell('mouse_leave', over, mouse(e)); if (to) tell('mouse_enter', to, mouse(e)); over = to }
  box.addEventListener('pointerover', (e) => cross(widget(e.target), e), how)
  box.addEventListener('pointerenter', (e) => { if (e.target === box) tell('mouse_enter', '*', mouse(e)) }, how)
  box.addEventListener('pointerleave', (e) => { if (e.target === box) { cross(undefined, e); tell('mouse_leave', '*', mouse(e)) } }, how)
  const key = (event: string) => (e: KeyboardEvent) => {
    const at = document.activeElement
    if (at && at !== document.body && !box.contains(at)) return
    const what = event === 'key_down' && e.repeat ? 'key_repeat' : event, d = { key: e.key, code: e.keyCode, mods: mods(e) }, w = widget(at)
    const told = [tell(what, '*', d), !!w && tell(what, w, d)].some(Boolean)
    // Arrows and the space bar would scroll the panel.
    if (told && !w && /^(Arrow|Page|Home|End| )/.test(e.key)) e.preventDefault()
  }
  addEventListener('keydown', key('key_down'), { signal: off.signal, capture: true })
  addEventListener('keyup', key('key_up'), { signal: off.signal, capture: true })
  box.addEventListener('focusin', (e) => { const w = widget(e.target); if (w && w !== widget(e.relatedTarget)) tell('focus', w, {}) }, how)
  box.addEventListener('focusout', (e) => { const w = widget(e.target); if (w && w !== widget(e.relatedTarget)) tell('blur', w, {}) }, how)
  addEventListener('focus', (e) => { if (e.target === window) tell('activate', '*', {}) }, how)
  addEventListener('blur', (e) => { if (e.target === window) tell('deactivate', '*', {}) }, how)
  let first = true
  const size = new ResizeObserver(() => { if (!first) tell('resize', '*', { width: box.clientWidth, height: box.clientHeight }); first = false })
  size.observe(box)
  return () => { off.abort(); size.disconnect() }
}
