// Keeps diagrams neat: wires find their own way around nodes and each other,
// and Clean Up Diagram sets out the nodes in the order the data flows.
import { wireEnds } from './edit'
import { type Diagram, type Doc, type Node, type Term, type Wire, bendsOf, hasFrames, home, frames, isLoop, isStructure, route, same, size, terms, tunnelLow } from './model'

interface Box { id: string; x0: number; y0: number; x1: number; y1: number }
interface Line { source: string; level: boolean; at: number; from: number; to: number }

const caption = (n: Node) => (n.label && !isStructure(n) ? { w: Math.max(size(n).w, n.label.length * 6.4), h: 17 } : { w: size(n).w, h: 0 })
/** What a wire in this diagram should not run through. */
function boxes(d: Doc, at: Diagram): Box[] {
  const out = d.nodes.filter((n) => same(home(n), at)).map((n) => {
    const { w, h } = size(n)
    return { id: n.id, x0: n.x, y0: n.y, x1: n.x + w, y1: n.y + h }
  })
  for (const n of d.nodes) if (n.label && same(home(n), at) && !isStructure(n)) out.push({ id: '', x0: n.x, y0: n.y - caption(n).h, x1: n.x + caption(n).w, y1: n.y - 5 })
  const o = d.nodes.find((n) => n.id === at.parent)
  if (o) {
    const { w, h } = size(o)
    if (isLoop(o)) out.push({ id: '', x0: o.x + 9, y0: o.y + h - 31, x1: o.x + 30, y1: o.y + h - 9 })
    if (o.kind === 'while') out.push({ id: '', x0: o.x + w - 30, y0: o.y + h - 31, x1: o.x + w - 9, y1: o.y + h - 9 })
    if (o.kind === 'for') out.push({ id: '', x0: o.x + 9, y0: o.y + 9, x1: o.x + 30, y1: o.y + 31 })
  }
  return out
}
const lines = (source: string, p: [number, number][]): Line[] => p.slice(1).map((q, k) => {
  const x = k % 2, s = [p[k][x], q[x]].sort((m, n) => m - n)
  return { source, level: !x, at: p[k][1 - x], from: s[0], to: s[1] }
})

/** How bad a way is: through nodes, on top of other wires, long, crooked. */
function cost(way: Line[], w: Wire, all: Box[], taken: Line[], room: Box | null) {
  let c = way.length * 14
  way.forEach((l, k) => {
    c += l.to - l.from
    const x0 = l.level ? l.from : l.at, x1 = l.level ? l.to : l.at, y0 = l.level ? l.at : l.from, y1 = l.level ? l.at : l.to
    for (const b of all) {
      if ((k === 0 && b.id === w.from.node) || (k === way.length - 1 && b.id === w.to.node)) continue
      if (x1 > b.x0 - 4 && x0 < b.x1 + 4 && y1 > b.y0 - 4 && y0 < b.y1 + 4) c += b.id ? 1500 : 500
    }
    if (room && !l.level && (l.at < room.x0 + 12 || l.at > room.x1 - 12)) c += 1500
    if (room && l.level && (l.at < room.y0 + 16 || l.at > room.y1 - 10)) c += 1500
    for (const t of taken) {
      if (t.level === l.level) {
        const over = Math.min(t.to, l.to) - Math.max(t.from, l.from)
        if (t.source === l.source) { if (over > 0) c += t.at === l.at ? -over * 0.6 : Math.abs(t.at - l.at) < 9 ? 70 : 0 } else if (over > -8 && Math.abs(t.at - l.at) < 6) c += 250 + over // end to end they would look like one
      } else if (t.source !== l.source && t.at > l.from && t.at < l.to && l.at > t.from && l.at < t.to) c += 22
    }
  })
  return c
}

/** Finds a way for the wires that the user has not laid by hand. */
export function layWires(d: Doc): Doc {
  const layers = new Map<string, Wire[]>()
  for (const w of d.wires) {
    const k = `${w.parent}/${w.frame}`
    layers.set(k, [...(layers.get(k) ?? []), w])
  }
  const done = new Map<string, number[] | undefined>()
  for (const wires of layers.values()) {
    const at = home(wires[0]), all = boxes(d, at), taken: Line[] = []
    const o = d.nodes.find((n) => n.id === at.parent)
    const room = o ? { id: '', x0: o.x, y0: o.y, x1: o.x + size(o).w, y1: o.y + size(o).h } : null
    const source = (w: Wire) => `${w.from.node}:${w.from.port}`
    const free: [Wire, Term, Term][] = []
    for (const w of wires) {
      const e = wireEnds(d, w)
      if (!e) continue
      if (w.bend && !w.auto) taken.push(...lines(source(w), route(e[0], e[1], w.bend)))
      else free.push([w, e[0], e[1]])
    }
    const far = ([, a, b]: [Wire, Term, Term]) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y)
    const fixed = [...taken], mine = new Map<string, Line[]>(), short = free.sort((p, q) => far(p) - far(q)), again: typeof free = []
    const find = ([w, a, b]: [Wire, Term, Term], hard = false) => {
      let best = Infinity, bend: number[] = []
      const see = (v: number[], less = 0) => {
        const p = lines(source(w), route(a, b, v)), c = cost(p, w, all, taken, room) - less
        if (c < best) { best = c; bend = v }
      }
      see(bendsOf(a, b), 6)
      // The way it has now is kept unless another is clearly better.
      if (w.bend) see(bendsOf(a, b, w.bend), 30)
      if (a.y !== b.y && b.x > a.x + 12) for (let x = a.x + 6; x <= b.x - 6; x += 6) see([x])
      // Where a branch of the same wire already turns.
      if (a.y !== b.y) for (const t of taken) if (!t.level && t.source === source(w) && t.at > a.x + 4 && t.at < b.x - 4) see([t.at])
      if (hard || best > far([w, a, b]) + 120) {
        const ys = new Set<number>()
        for (const q of all) for (const g of [9, 16, 23]) { ys.add(Math.round(q.y0 - g)); ys.add(Math.round(q.y1 + g)) }
        // Beside the lines that are there already.
        if (hard) for (const t of taken) if (t.level) for (const g of [8, 16]) { ys.add(Math.round(t.at - g)); ys.add(Math.round(t.at + g)) }
        for (const y of ys) for (const p of [8, 14, 20, 26, 32, 38]) for (const q of [8, 14, 20, 26, 32]) see([a.x + p, y, b.x - q])
      }
      mine.set(w.id, lines(source(w), route(a, b, bend)))
      taken.push(...mine.get(w.id)!)
      if (best > far([w, a, b]) + 240) again.push([w, a, b])
      const own = bendsOf(a, b)
      done.set(w.id, bend.length === own.length && bend.every((v, k) => v === own[k]) ? undefined : bend)
    }
    short.forEach((f) => find(f))
    // Those that found no good way try once more, now that all the others lie.
    for (const f of again.splice(0)) {
      taken.length = 0
      taken.push(...fixed)
      for (const [id, l] of mine) if (id !== f[0].id) taken.push(...l)
      find(f)
    }
    // Two that lie in one line look like one wire: the one of them that finds a better way moves.
    const joined = (id: string) => { const own = mine.get(id)!, rest = [...fixed, ...[...mine].flatMap(([k, l]) => (k === id ? [] : l))]; return own.some((l) => rest.some((t) => t.level === l.level && t.source !== l.source && Math.abs(t.at - l.at) < 4 && Math.min(t.to, l.to) - Math.max(t.from, l.from) > -4)) }
    for (let k = 0; k < 2; k++) for (const f of short) if (joined(f[0].id)) {
      taken.length = 0
      taken.push(...fixed)
      for (const [id, l] of mine) if (id !== f[0].id) taken.push(...l)
      find(f, true)
    }
  }
  return { ...d, wires: d.wires.map((w) => {
    if (!done.has(w.id)) return w
    const bend = done.get(w.id)
    return String(bend) === String(w.bend) ? w : { ...w, bend, auto: bend && true }
  }) }
}

const gapY = 20
/** Sets out all nodes in columns, from where data starts to where it ends,
 *  each level with what it is wired to; structures fit around their contents. */
export function cleanUp(doc: Doc): Doc {
  const d: Doc = { ...doc, nodes: doc.nodes.map((n) => ({ ...n, tunnels: n.tunnels?.map((t) => ({ ...t })) })), wires: doc.wires.map((w) => ({ ...w, bend: undefined, auto: undefined })) }
  const kids = (at: Diagram) => d.nodes.filter((n) => same(home(n), at))
  const move = (n: Node, dx: number, dy: number) => {
    n.x += dx
    n.y += dy
    if (isStructure(n)) for (const q of d.nodes) if (q.parent === n.id) move(q, dx, dy)
  }
  const portY = (n: Node, port: string, at: Diagram) => (terms(n, at.parent === n.id ? at.frame : undefined).find((t) => t.port === port && same(t.at, at))?.y ?? n.y) - n.y

  function lay(at: Diagram, x0: number, y0: number): { x: number; y: number } {
    const own = kids(at)
    for (const n of own) if (isStructure(n)) fit(n)
    const wires = d.wires.filter((w) => same(home(w), at))
    const by = new Map(own.map((n) => [n.id, n]))
    const inner = wires.filter((w) => by.has(w.from.node) && by.has(w.to.node))
    // The column: after everything it needs; what needs nothing goes next to
    // the first that needs it.
    const col = new Map(own.map((n) => [n.id, 0]))
    for (let k = 0; k < own.length; k++) for (const w of inner) if (col.get(w.to.node)! <= col.get(w.from.node)!) col.set(w.to.node, col.get(w.from.node)! + 1)
    const last = Math.max(0, ...col.values())
    for (const n of own) {
      const next = inner.filter((w) => w.from.node === n.id)
      if (inner.some((w) => w.to.node === n.id)) continue
      if (next.length) col.set(n.id, Math.min(...next.map((w) => col.get(w.to.node)!)) - 1)
      else if (wires.some((w) => w.from.node === n.id)) col.set(n.id, last)
    }
    const loose = own.filter((n) => !wires.some((w) => w.from.node === n.id || w.to.node === n.id))
    const stops = own.filter((n) => wires.some((w) => w.from.node === n.id && w.to.port === 'stop') && !inner.some((w) => w.from.node === n.id || w.to.node === n.id))
    const low = [...loose, ...stops]
    const cols = Array.from({ length: last + 1 }, (_, c) => own.filter((n) => col.get(n.id) === c && !low.includes(n)).sort((a, b) => a.y - b.y)).filter((c) => c.length)
    const heightOf = (n: Node) => size(n).h, above = (n: Node) => caption(n).h
    let x = x0, x1 = x0
    for (const c of cols) {
      const w = Math.max(...c.map((n) => size(n).w))
      let y = y0
      for (const n of c) {
        move(n, Math.round(x + (w - size(n).w) / 2) - n.x, y + above(n) - n.y)
        y = n.y + heightOf(n) + gapY
      }
      const labels = Math.max(...c.map((n) => size(n).w / 2 + caption(n).w - size(n).w / 2 - w))
      x1 = x + w + Math.max(0, labels)
      // The more wires go on from here, the more room for them.
      const ways = new Set(inner.filter((q) => c.some((n) => n.id === q.from.node)).map((q) => `${q.from.node}:${q.from.port}`)).size
      x += w + 34 + Math.min(8, ways) * 9 + Math.max(0, labels - 10)
    }
    // Each to the level of what it is wired to, in turns from both sides.
    const settle = (c: Node[], side: 'from' | 'to' | 'both') => {
      const want = new Map(c.map((n) => {
        const pulls = inner.flatMap((w) => {
          const mine = w.from.node === n.id && side !== 'from' ? w.from : w.to.node === n.id && side !== 'to' ? w.to : null
          if (!mine) return []
          const their = mine === w.from ? w.to : w.from, m = by.get(their.node)!
          return [m.y + portY(m, their.port, at) - portY(n, mine.port, at)]
        }).sort((a, b) => a - b)
        return [n.id, pulls.length ? pulls[Math.floor((pulls.length - 1) / 2)] : n.y]
      }))
      c.sort((a, b) => want.get(a.id)! - want.get(b.id)!)
      // Each where it wants to be. Only those that would touch share the room
      // between them, as a block; the others stay out of it, or they drift away.
      const down: number[] = [], blocks: { sum: number; n: number }[] = []
      c.forEach((n, k) => {
        down.push(k ? down[k - 1] + heightOf(c[k - 1]) + gapY + above(n) : 0)
        blocks.push({ sum: want.get(n.id)! - down[k], n: 1 })
        for (let b = blocks.length - 1; b > 0 && blocks[b - 1].sum / blocks[b - 1].n > blocks[b].sum / blocks[b].n; b--) {
          const q = blocks.pop()!
          blocks[b - 1].sum += q.sum
          blocks[b - 1].n += q.n
        }
      })
      let k = 0
      for (const b of blocks) for (let m = 0; m < b.n; m++, k++) move(c[k], 0, Math.round(b.sum / b.n) + down[k] - c[k].y)
    }
    for (let k = 0; k < 6; k++) {
      cols.forEach((c, i) => i && settle(c, 'from'))
      ;[...cols].reverse().forEach((c, i) => i && settle(c, 'to'))
    }
    cols.forEach((c, i) => i && settle(c, 'from'))
    const placed = cols.flat()
    // Parts that have nothing to do with each other come together: no wide empty level.
    let end = -Infinity, up = 0
    for (const n of [...placed].sort((a, b) => a.y - above(a) - (b.y - above(b)))) {
      const from = n.y - above(n)
      if (from - end > 45 && end > -Infinity) up += from - end - 45
      end = Math.max(end, n.y + heightOf(n))
      if (up) move(n, 0, -up)
    }
    const top = Math.min(...placed.map((n) => n.y - above(n)))
    if (placed.length) for (const n of placed) move(n, 0, y0 - top)
    let bottom = Math.max(y0, ...placed.map((n) => n.y + heightOf(n)))
    // Waits and the like in a row below, a stop button at its right.
    if (low.length) {
      const line = bottom + (placed.length ? gapY + Math.max(...low.map(above)) : Math.max(...low.map(above)))
      let q = x0
      for (const n of loose) { move(n, q - n.x, line - n.y); q += Math.max(size(n).w, caption(n).w) + 24 }
      let r = Math.max(x1 - 50, q + stops.reduce((s, n) => s + size(n).w + 24, 0) - 24)
      for (const n of stops) { move(n, r - size(n).w - n.x, line - n.y); r -= size(n).w + 24 }
      bottom = line + Math.max(...low.map(heightOf))
      return { x: Math.max(x1, q - 24, ...stops.map((n) => n.x + size(n).w)), y: bottom }
    }
    return { x: Math.max(x1, x0), y: bottom }
  }
  function fit(n: Node) {
    let w = 0, h = 0
    for (let f = 0; f < frames(n).length; f++) {
      const e = lay({ parent: n.id, frame: hasFrames(n) ? f : 0 }, n.x + (n.kind === 'event' ? 84 : 50), n.y + 30)
      w = Math.max(w, e.x - n.x + 50)
      h = Math.max(h, e.y - n.y + (isLoop(n) ? 36 : 26))
    }
    n.w = Math.max(120, w)
    n.h = Math.max(90, h)
    // Each tunnel level with what it feeds or takes inside.
    const list = (n.tunnels ?? []).map((t) => {
      const ys = d.wires.filter((q) => q.parent === n.id).flatMap((q) => {
        const e = q.from.node === n.id && q.from.port.startsWith(`${t.id}:`) ? q.to : q.to.node === n.id && q.to.port.startsWith(`${t.id}:`) ? q.from : null
        const m = e && e.node !== n.id ? d.nodes.find((p) => p.id === e.node) : undefined
        return m ? [m.y - n.y + portY(m, e!.port, home(q))] : []
      })
      return { t, y: ys.length ? Math.min(...ys) : t.y }
    })
    // A shift register needs room on both sides, the others on their own.
    let left = 0, right = 0
    for (const { t, y: want } of list.sort((a, b) => a.y - b.y)) {
      const y = Math.max(t.kind === 'out' ? 0 : left, t.kind === 'in' ? 0 : right)
      t.y = Math.round(Math.max(want, y))
      // (A case's selector is halfway down.)
      if (t.kind !== 'out' && n.kind === 'case' && Math.abs(t.y - n.h / 2) < 18) t.y = Math.round(n.h / 2) + (t.y < n.h / 2 && n.h / 2 - 18 >= y ? -18 : 18)
      const next = t.y + 16 + tunnelLow(t)
      if (t.kind !== 'out') left = next
      if (t.kind !== 'in') right = next
      n.h = Math.max(n.h, next + 12)
    }
  }
  lay({ parent: null, frame: 0 }, 40, 40)
  return layWires(d)
}

/** Align: each block goes up or down, a little, to where one of its wires comes in level.
 *  Nothing changes column, and nothing lands on another block, a name or a level wire. */
export function align(doc: Doc): Doc {
  const d: Doc = { ...doc, nodes: doc.nodes.map((n) => ({ ...n })), wires: doc.wires.map((w) => ({ ...w, bend: undefined, auto: undefined })) }
  const by = new Map(d.nodes.map((n) => [n.id, n]))
  const end = (w: Wire, e: Wire['from']) => {
    const n = by.get(e.node)
    return n && terms(n, n.id === w.parent ? w.frame : undefined).find((t) => t.port === e.port && same(t.at, home(w)))
  }
  const box = (n: Node, y = n.y) => ({ x0: n.x - 4, y0: y - caption(n).h - 4, x1: n.x + Math.max(size(n).w, caption(n).w) + 4, y1: y + size(n).h + 4 })
  const free = (n: Node, y: number) => {
    const b = box(n, y)
    if (d.nodes.some((m) => { const o = box(m); return m !== n && same(home(m), home(n)) && !isStructure(m) && o.x0 < b.x1 && o.x1 > b.x0 && o.y0 < b.y1 && o.y1 > b.y0 })) return false
    const o = by.get(n.parent ?? '')
    if (o && (b.y0 < o.y + 12 || b.y1 > o.y + size(o).h - 8)) return false
    return !d.wires.some((w) => {
      if (!same(home(w), home(n)) || w.from.node === n.id || w.to.node === n.id) return false
      const a = end(w, w.from), z = end(w, w.to)
      return !!a && !!z && a.y === z.y && a.y > b.y0 && a.y < b.y1 && a.x < b.x1 && z.x > b.x0
    })
  }
  const level = (n: Node, wires: Wire[]) => {
    const off = wires.flatMap((w) => { const a = end(w, w.from), z = end(w, w.to); return a && z ? [w.to.node === n.id ? a.y - z.y : z.y - a.y] : [] }).sort((a, b) => Math.abs(a) - Math.abs(b))
    if (off[0] === 0) return
    const dy = off.find((v) => Math.abs(v) <= 60 && free(n, n.y + v))
    if (dy) n.y += dy
  }
  const own = d.nodes.filter((n) => !isStructure(n) && n.kind !== 'wire_end').sort((a, b) => a.x - b.x)
  for (let turn = 0; turn < 2; turn++) {
    for (const n of own) { const into = d.wires.filter((w) => w.to.node === n.id); if (into.length) level(n, into) }
    for (const n of own) if (!d.wires.some((w) => w.to.node === n.id)) level(n, d.wires.filter((w) => w.from.node === n.id))
  }
  return layWires(d)
}
