// The right-click menu: things to do, settings to type or choose, menus in
// the menu, and little bars of icons to put down.
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { type MenuItem, set, use } from './store'
import { Sign, signOf } from './signs'
import { Face, Icons, among } from './Toolbars'
import { inApp } from './link'
import { fits, plain, popup } from './nativeMenu'

const close = () => set({ menu: null })
type Spot = { x: number; y: number; /** Where it ends instead, if there is no room to the right. */ left?: number }

function Field({ i }: { i: MenuItem }) {
  const f = i.field!
  const [text, setText] = useState(String(f.value ?? ''))
  const give = (s: string) => {
    setText(s)
    if (!f.number) return f.give(s)
    const v = Number(s.replace(',', '.'))
    if (s.trim() && !Number.isNaN(v)) f.give(f.whole ? Math.round(v) : v)
  }
  return (
    <label className="entry" data-tip={signOf(i) ? i.text : undefined} aria-label={i.text}>{signOf(i) ? <Sign sign={signOf(i)!} /> : i.text}
      <input value={text} inputMode={f.number ? 'decimal' : undefined} className={f.number ? 'short' : ''} onChange={(e) => give(e.target.value)} onFocus={(e) => e.target.select()}
        onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter' || e.key === 'Escape') close() }} />
    </label>
  )
}

function Colours({ c }: { c: NonNullable<MenuItem['colours']> }) {
  return (
    <div className="swatches">
      {c.list.map((v) => <button key={v} aria-label={v} aria-pressed={c.value === v} style={{ background: v }} onClick={() => c.give(v)} />)}
      <label title="Any other colour"><input type="color" value={/^#[0-9a-f]{6}$/i.test(c.value ?? '') ? c.value : '#888888'} onChange={(e) => c.give(e.target.value)} />Other…</label>
    </div>
  )
}

/** Type, and what has these words is listed: Enter takes the first, or the one the arrows went to. */
function Seek({ i, q, setQ }: { i: MenuItem; q: string; setQ: (q: string) => void }) {
  const [at, setAt] = useState(0)
  const hits = q.trim() ? among(i.find!, q).slice(0, 30) : []
  const take = (k: number) => { const e = hits[k]; if (e) { close(); i.pick!(e) } }
  return <>
    <input className="seek" autoFocus placeholder="Find" aria-label="Find something to put here" value={q} onChange={(e) => { setQ(e.target.value); setAt(0) }}
      onKeyDown={(e) => {
        e.stopPropagation()
        if (e.key === 'Escape') { if (q) setQ(''); else close() }
        if (e.key === 'Enter') take(at)
        if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setAt(Math.max(0, Math.min(hits.length - 1, at + (e.key === 'ArrowDown' ? 1 : -1)))) }
      }} />
    {q.trim() && <div className="hits">
      {hits.map((e, k) => <button key={e.title + (e.props?.sub ?? '')} role="menuitem" className={k === at ? 'first' : ''} ref={k === at ? (el) => el?.scrollIntoView({ block: 'nearest' }) : undefined} onPointerMove={() => k !== at && setAt(k)} onClick={() => take(k)}><i><Face e={e} /></i>{e.title}<em>{e.group}</em></button>)}
      {!hits.length && <p>Nothing of that name.</p>}
    </div>}
  </>
}

/** Entries with a sign stand two in a row; the others, and lines, take a row. */
function rows(items: (MenuItem | null)[]) {
  const out: { tiles: boolean; from: number; list: (MenuItem | null)[] }[] = []
  items.forEach((i, k) => {
    const tiles = !!i && !i.icons && !i.find && !i.field && !i.colours && !!signOf(i), last = out.at(-1)
    if (last?.tiles && tiles) last.list.push(i)
    else out.push({ tiles, from: k, list: [i] })
  })
  return out
}

function List({ items, at, title, enter }: { items: (MenuItem | null)[]; at: Spot; title?: string; enter?: () => void }) {
  const box = useRef<HTMLDivElement>(null)
  const [q, setQ] = useState('')
  const [open, setOpen] = useState<{ k: number; at: Spot } | null>(null)
  use((s) => s.ports) // they may turn up while the menu is open
  use((s) => s.doc) // ticks change while it stays open
  useLayoutEffect(() => {
    const b = box.current!, w = b.offsetWidth, h = b.offsetHeight
    b.style.left = `${Math.max(4, at.x + w + 4 < innerWidth ? at.x : at.left !== undefined ? at.left - w : innerWidth - w - 4)}px`
    b.style.top = `${Math.max(4, Math.min(at.y, innerHeight - h - 4))}px`
  }, [at.x, at.y, q])
  const show = (k: number, el: Element) => {
    const r = el.getBoundingClientRect(), b = box.current!.getBoundingClientRect()
    setOpen({ k, at: { x: b.right + 1, y: r.top - 5, left: b.left - 1 } })
  }
  // On the way to an open menu the pointer may cross its neighbours.
  const timer = useRef(0)
  const soon = (go: () => void) => { clearTimeout(timer.current); if (open) timer.current = window.setTimeout(go, 180); else go() }
  useEffect(() => () => clearTimeout(timer.current), [])
  const sub = open && items[open.k]
  const seek = items.find((i) => i?.find)
  const entry = (i: MenuItem | null, k: number, tile: boolean) => {
    if (!i) return <hr key={k} />
    if (i.find) return null
    if (i.icons) return <Icons key={k} list={i.icons} pick={(e) => { close(); i.pick!(e) }} />
    if (i.field) return <Field key={`${k}${i.text}`} i={i} />
    if (i.colours) return <Colours key={k} c={i.colours} />
    const more = !!i.sub
    return (
      <button key={k} role="menuitem" aria-label={tile ? i.text : undefined} aria-checked={tile ? !!i.ticked : undefined} data-tip={tile && !more ? i.text : undefined} disabled={i.off} aria-haspopup={more} aria-expanded={more ? open?.k === k : undefined} className={`${open?.k === k ? 'on' : ''} ${tile ? 'tiled' : ''} ${tile && i.ticked ? 'ticked' : ''} ${tile && more ? 'more' : ''}`}
         onPointerEnter={(e) => { const el = e.currentTarget; soon(() => (more ? show(k, el) : setOpen(null))) }}
         onClick={(e) => { if (more) return show(k, e.currentTarget); if (!i.stay) close(); i.do?.() }}>
         {tile ? <Sign sign={signOf(i)!} colour={i.tint} text={i.text} note={i.note} /> : <><span>{i.ticked ? '✓' : ''}</span>{i.text}</>}{i.dot && <u style={{ background: i.dot }} />}{!tile && i.note && <em>{i.note}</em>}{!tile && more && <b>▸</b>}
      </button>
    )
  }
  return (
    <>
      <div className={`menu ${items.some((i) => i?.icons) ? 'icons' : ''}`} role="menu" ref={box} onPointerEnter={enter} onPointerDown={(e) => e.stopPropagation()}>
        {title && <small className="cap">{title}</small>}
        {seek && <Seek i={seek} q={q} setQ={(v) => { setQ(v); setOpen(null) }} />}
        {!q.trim() && rows(items).map((r) => (r.tiles ? <div className={r.list.length > 8 ? 'pair four' : 'pair'} key={r.from}>{r.list.map((i, j) => entry(i!, r.from + j, true))}</div> : entry(r.list[0], r.from, false)))}
      </div>
      {sub?.sub && <List key={open!.k} enter={() => clearTimeout(timer.current)} items={sub.sub()} at={open!.at} title={sub.note ? `${sub.text}: ${sub.note}` : sub.text} />}
    </>
  )
}

export function MenuView() {
  const m = use((s) => s.menu)
  // With no room in the window it is the system's own menu, which may reach beyond it.
  const out = !!m && inApp && !m.inside && plain(m.items) && !fits(m.items, (i) => !!signOf(i), innerWidth, innerHeight)
  useEffect(() => {
    if (!out || !m) return
    close()
    popup(m.items).catch(() => set({ menu: { ...m, inside: true } }))
  }, [out, m])
  if (!m || out) return null
  return <div className="shade" onPointerDown={close} onContextMenu={(e) => (e.preventDefault(), close())}><List key={`${m.x},${m.y}`} items={m.items} at={m} /></div>
}
