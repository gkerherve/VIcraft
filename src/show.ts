// A pointer that moves by itself and shows how things are done. It opens
// LabCraft's own menus and goes from end to end of a wire; the change itself is the
// step's. A click or Escape stops it.
import { toPage } from './Diagram'
import { inApp, role, send } from './link'
import { type Doc, isStructure, size, spec } from './model'
import { type Step, blockOf, endOf, nodeOf, placeOf, reveal, told } from './steps'
import { get, quietly, set } from './store'

export class Stopped extends Error {}

let speed = 1, on = false, stopped = false, waiting: (() => void) | null = null
const pause = (ms: number) => new Promise<void>((done, fail) => {
  if (stopped) return fail(new Stopped())
  const t = setTimeout(() => { waiting = null; done() }, ms / speed)
  waiting = () => { clearTimeout(t); waiting = null; fail(new Stopped()) }
})
export function stopShow(quiet = false) {
  if (!on) return
  stopped = true
  waiting?.()
  if (role === 'panel' && !quiet) void send({ t: 'told', n: 0 })
}
const user = (e: Event) => {
  if (!on || !e.isTrusted || (e instanceof KeyboardEvent && e.key !== 'Escape')) return
  e.preventDefault()
  e.stopImmediatePropagation()
  stopShow()
}
addEventListener('pointerdown', user, true)
addEventListener('keydown', user, true)

// The pointer, and the words beside it.
let hand: HTMLElement | null = null, words: HTMLElement | null = null
let at = { x: 0, y: 0 }
function body() {
  if (hand) return
  hand = Object.assign(document.createElement('div'), { className: 'hand', innerHTML: '<i></i><svg viewBox="0 0 24 32" width="27" height="36" aria-hidden="true"><path d="M2 2v23l6-5 4 9.500 4.500-2-4-9.200h8z" fill="#fff" stroke="#111" stroke-width="1.800" stroke-linejoin="round"/></svg>' })
  words = Object.assign(document.createElement('div'), { className: 'hand-words' })
  words.setAttribute('role', 'status')
  at = { x: innerWidth / 2, y: innerHeight / 2 }
  document.body.append(words, hand)
  document.body.classList.add('showing')
  put()
}
let seat = -1
function put() {
  hand!.style.transform = `translate(${at.x}px,${at.y}px)`
  const w = words!.offsetWidth, h = words!.offsetHeight, right = innerWidth - w - 10, low = innerHeight - h - 34
  // Near it, but never over a menu or what it points at; and it stays where it is as long as it can.
  const seats = [[at.x + 26, at.y + 40], [at.x - w - 20, at.y + 40], [at.x + 26, at.y - h - 18], [at.x - w - 20, at.y - h - 18], [right, low], [10, low], [right, 46], [10, 46]]
  const full = [...document.querySelectorAll('.menu')].map((m) => m.getBoundingClientRect())
  const covered = ([x, y]: number[], k: number) => {
    const away = k < 4 && (x < 8 || y < 8 || x > right + 2 || y > low + 26) ? 1e9 : 0
    const on = full.reduce((sum, r) => sum + Math.max(0, Math.min(x + w, r.right) - Math.max(x, r.left)) * Math.max(0, Math.min(y + h, r.bottom) - Math.max(y, r.top)), 0)
    return away + on + (at.x > x - 12 && at.x < x + w + 12 && at.y > y - 12 && at.y < y + h + 12 ? 1e6 : 0)
  }
  const cost = seats.map(covered)
  if (seat < 0 || cost[seat] > 0) seat = cost.indexOf(Math.min(...cost))
  words!.style.transform = `translate(${seats[seat][0]}px,${seats[seat][1]}px)`
}
export function hide() {
  if (hand) document.body.dispatchEvent(new PointerEvent('pointerover', { bubbles: true }))
  hand?.remove()
  words?.remove()
  hand = words = null
  document.body.classList.remove('showing')
}
const over = (p: { x: number; y: number }, type: string, el = document.elementFromPoint(p.x, p.y)) => {
  el?.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, clientX: p.x, clientY: p.y, pointerType: 'mouse', view: window }))
  return el
}
let under: Element | null = null
async function glide(to: { x: number; y: number }, also?: (p: { x: number; y: number }) => void) {
  body()
  const from = { ...at }, far = Math.hypot(to.x - from.x, to.y - from.y), time = Math.min(1100, 250 + far * 1.300), start = performance.now()
  for (let t = 0; t < 1; ) {
    await pause(12)
    t = Math.min(1, ((performance.now() - start) * speed) / time)
    const k = t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2
    at = { x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k }
    put()
    const el = document.elementFromPoint(at.x, at.y)
    if (el !== under) { over(at, 'pointerover', el); under = el }
    over(at, 'pointermove', el)
    also?.(at)
  }
}
async function press(right = false) {
  hand!.classList.remove('press', 'right')
  void hand!.offsetWidth
  hand!.classList.add('press', ...(right ? ['right'] : []))
  await pause(260)
}
/** Says it, and gives the time to read it, less what is done meanwhile. */
function talk(text: string, small = '') {
  body()
  seat = -1
  words!.replaceChildren(Object.assign(document.createElement('p'), { textContent: text }), ...(small && small !== text ? [Object.assign(document.createElement('small'), { textContent: small })] : []))
  put()
  const end = performance.now() + Math.max(1000, 500 + (text.length + small.length * 0.6) * 42) / speed
  return () => pause(Math.max(0, end - performance.now()) * speed)
}
const middle = (el: Element) => { const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } }
const one = (q: string) => document.querySelector(q)
const settled = async () => { await pause(60); if (hand) put(); await pause(60) }
/** By what it says to those who cannot see it. */
const button = (name: string) => {
  const low = ({ run: 'start' } as Record<string, string>)[name.toLowerCase()] ?? name.toLowerCase()
  return [...document.querySelectorAll('header button, .status button, .zoom button, .menu button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent ?? '').toLowerCase().startsWith(low))
}
const term = (node: string, port: string, dir: string) => one(`.term.${dir}[data-node="${CSS.escape(node)}"][data-term="${CSS.escape(port)}"]`)

/** Through the right-click menu to a block, as a person goes. */
async function throughMenu(where: { x: number; y: number }, group: string, title: string) {
  await glide(where)
  await press(true)
  one('.diagram')!.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: where.x, clientY: where.y }))
  await settled()
  const g = one(`.menu [aria-label="${CSS.escape(group)}"]`)
  if (g) {
    await glide(middle(g))
    ;(g as HTMLElement).click()
    await settled()
    const b = one(`.menu .items [aria-label="${CSS.escape(title)}"]`)
    if (b) {
      b.scrollIntoView({ block: 'nearest' })
      await glide(middle(b))
      await press()
    }
  }
  set({ menu: null })
}
/** Its own menu, for a look. */
async function menuOf(el: Element, item?: string) {
  const p = middle(el)
  await glide(p)
  await press(true)
  el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: p.x, clientY: p.y }))
  await settled()
  const i = item && [...document.querySelectorAll('.menu button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent ?? '').includes(item))
  if (i) { await glide(middle(i)); await press() } else await pause(700)
  set({ menu: null })
}
const block = (id: string) => one(`.node[data-node="${CSS.escape(id)}"]`) ?? one(`.edge[data-node="${CSS.escape(id)}"]`)

/** What the diagram's window asks of the panel's, and its answer. */
let asked = 0
export function askPanel(m: { what: 'point' | 'use' | 'look' | 'hide'; id?: string; value?: any; text?: string }): Promise<any> {
  const n = ++asked
  return new Promise((done, fail) => {
    const end = () => { clearTimeout(t); waiting = null; removeEventListener('klab-told', hear) }
    const hear = (e: Event) => {
      const r = (e as CustomEvent).detail
      // Zero: stopped by a click there.
      if (r.n === 0) { stopped = true; end(); return fail(new Stopped()) }
      if (r.n !== n) return
      end()
      if (r.error) fail(new Error(r.error)); else done(r.ok)
    }
    const t = setTimeout(() => { end(); fail(new Error('The front panel’s window does not answer.')) }, 45000)
    if (on && m.what !== 'hide') waiting = () => { end(); void send({ t: 'ask', n: 0, what: 'hide' }); fail(new Stopped()) }
    addEventListener('klab-told', hear)
    void send({ t: 'ask', n, speed, ...m })
  })
}
/** In the panel's window: to a control, and what is said about it. */
export async function onPanel(m: { id?: string; text?: string; speed?: number }, act?: () => void) {
  on = true
  stopped = false
  speed = m.speed ?? 1
  try {
    const el = one(`[data-widget="${CSS.escape(m.id ?? '')}"]`)
    if (!el) throw new Error(`“${m.id}” is not on the front panel.`)
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    const read = talk(m.text ?? '')
    await glide(middle(el.querySelector('.face') ?? el))
    if (act) { await press(); act() }
    await read()
    if (act) await pause(900)
  } finally {
    on = false
  }
}

/** One step before the eyes of the user. `commit` makes the change. */
export async function showStep(s: Step, plan: Doc | undefined, commit: () => Promise<void>) {
  const small = told(get().doc, s), read = (t = s.say) => (t ? talk(t, small) : talk(small))
  const doc = () => get().doc
  const front = (s.do === 'say' && s.at?.startsWith('panel:')) || s.do === 'use'
  if (front) {
    hide()
    const id = nodeOf(doc(), s.do === 'use' ? s.id : s.at!.slice(6)).id
    // The last in the other window stays until something is done here.
    return askPanel({ what: s.do === 'use' ? 'use' : 'point', id, value: s.value, text: s.do === 'use' ? s.say ?? small : s.text ?? s.say ?? '' })
  }
  void send({ t: 'ask', n: 0, what: 'hide' })
  switch (s.do) {
    case 'say': {
      const done = talk(s.text ?? s.say ?? '')
      if (s.at) {
        const [id, port] = s.at.split('.')
        const el = s.at.startsWith('button:') ? button(s.at.slice(7)) : port ? one(`.term[data-node="${CSS.escape(nodeOf(doc(), id).id)}"][data-term="${CSS.escape(port)}"]`) : block(nodeOf(doc(), id).id)
        if (el) await glide(middle(el))
      }
      return done()
    }
    case 'add': {
      const { kind, entry } = blockOf(doc(), s.block), title = entry?.title ?? spec(kind).title, group = entry?.group ?? spec(kind).group
      if (s.in) quietly((d) => reveal(d, placeOf(d, s.in)))
      const n = plan?.nodes.find((q) => q.id === s.id)
      const box = n && { x: n.x, y: n.y, ...size(n) }, to = box ? toPage(box.x, box.y) : toPage(120, 120), far = box ? toPage(box.x + box.w, box.y + box.h) : to
      const done = read()
      if (isStructure({ kind })) {
        await throughMenu({ x: to.x + 30, y: to.y + 30 }, group, title)
        set({ drawing: kind })
        await glide(to)
        await press()
        const frame = Object.assign(document.createElement('div'), { className: 'hand-box' })
        document.body.append(frame)
        try {
          await glide(far, (p) => Object.assign(frame.style, { left: `${to.x}px`, top: `${to.y}px`, width: `${Math.max(0, p.x - to.x)}px`, height: `${Math.max(0, p.y - to.y)}px` }))
        } finally {
          frame.remove()
          set({ drawing: null })
        }
      } else await throughMenu({ x: (to.x + far.x) / 2, y: (to.y + far.y) / 2 }, group, title)
      await commit()
      return done()
    }
    case 'wire': {
      const node = (t?: string) => nodeOf(doc(), t?.split('.')[0])
      const a = endOf(doc(), s.from, 'out', node(s.to)), b = endOf(doc(), s.to, 'in', node(s.from)), done = read()
      quietly((d) => reveal(reveal(d, b.at), a.at))
      await settled()
      const from = term(a.node, a.port, 'out'), to = term(b.node, b.port, 'in')
      if (from) {
        await glide(middle(from))
        await press()
        set({ wiring: a })
      }
      if (to) {
        await glide(middle(to))
        await press()
      }
      set({ wiring: null })
      await commit()
      return done()
    }
    case 'set': case 'move': case 'delete': case 'tunnel': {
      const id = s.id ?? s.ids?.[0], n = id && doc().nodes.find((q) => q.id === id.split('.')[0]), el = n && block(n.id), done = read()
      if (el && s.do === 'set') await menuOf(el)
      else if (el) { await glide(middle(el)); await press(); set({ selected: new Set([n!.id]) }) }
      await commit()
      return done()
    }
    case 'shift_register': {
      const el = [...document.querySelectorAll(`.edge[data-node="${CSS.escape(nodeOf(doc(), s.loop ?? s.in).id)}"]`)].at(-1), done = read()
      if (el) await menuOf(el, 'Add ')
      await commit()
      return done()
    }
    case 'frames': case 'show_frame': {
      const n = nodeOf(doc(), s.id), p = toPage(n.x + size(n).w / 2, n.y - 3), done = read()
      await glide(p)
      await press()
      await commit()
      return done()
    }
    case 'run': case 'stop': case 'clean_up': {
      const el = button({ run: 'Start', stop: 'Stop', clean_up: 'Clean up' }[s.do]), done = read()
      if (el) { await glide(middle(el)); await press() }
      await commit()
      return done()
    }
  }
  await commit()
}

/** Gets everything ready, and in the end puts it all back. */
export async function showing(at: number, plan: Doc, go: () => Promise<void>, fit: (d: Doc) => Promise<void>) {
  if (on) throw new Error('Something is being shown already.')
  speed = Math.max(0.25, Math.min(6, at || 1))
  on = true
  stopped = false
  const tip = get().tool
  set({ menu: null, wiring: null, placing: null, drawing: null, selected: new Set(), tool: 'auto' })
  try {
    if (inApp) { await fit(plan); await pause(900 * speed) }
    dispatchEvent(new CustomEvent('klab-see', { detail: plan.nodes }))
    await settled()
    await go()
  } finally {
    on = false
    waiting = null
    set({ menu: null, wiring: null, placing: null, drawing: null, tool: tip })
    hide()
    void send({ t: 'ask', n: 0, what: 'hide' })
  }
}
