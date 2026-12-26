// The right-click menu: things to do, settings to type or choose, menus in
// the menu, and little bars of icons to put down.
import { useLayoutEffect, useRef, useState } from 'react'
import { type MenuItem, set, use } from './store'
import { Icons } from './Toolbars'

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
    <label className="entry"><span />{i.text}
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

function List({ items, at }: { items: (MenuItem | null)[]; at: Spot }) {
  const box = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useState<{ k: number; at: Spot } | null>(null)
  use((s) => s.ports) // they may turn up while the menu is open
  use((s) => s.doc) // ticks change while it stays open
  useLayoutEffect(() => {
    const b = box.current!, w = b.offsetWidth, h = b.offsetHeight
    b.style.left = `${Math.max(4, at.x + w + 4 < innerWidth ? at.x : at.left !== undefined ? at.left - w : innerWidth - w - 4)}px`
    b.style.top = `${Math.max(4, Math.min(at.y, innerHeight - h - 4))}px`
  }, [at.x, at.y])
  const show = (k: number, el: Element) => {
    const r = el.getBoundingClientRect()
    setOpen({ k, at: { x: r.right + 2, y: r.top - 5, left: r.left - 2 } })
  }
  const sub = open && items[open.k]
  return (
    <>
      <div className={`menu ${items.some((i) => i?.icons) ? 'icons' : ''}`} role="menu" ref={box} onPointerDown={(e) => e.stopPropagation()}>
        {items.map((i, k) => {
          if (!i) return <hr key={k} />
          if (i.icons) return <Icons key={k} list={i.icons} pick={(e) => { close(); i.pick!(e) }} />
          if (i.field) return <Field key={`${k}${i.text}`} i={i} />
          if (i.colours) return <Colours key={k} c={i.colours} />
          const more = !!i.sub
          return (
            <button key={k} role="menuitem" disabled={i.off} aria-haspopup={more} aria-expanded={more ? open?.k === k : undefined} className={open?.k === k ? 'on' : ''}
              onPointerEnter={(e) => (more ? show(k, e.currentTarget) : setOpen(null))}
              onClick={(e) => { if (more) return show(k, e.currentTarget); if (!i.stay) close(); i.do?.() }}>
              <span>{i.ticked ? '✓' : ''}</span>{i.text}{i.dot && <u style={{ background: i.dot }} />}{i.note && <em>{i.note}</em>}{more && <b>▸</b>}
            </button>
          )
        })}
      </div>
      {sub?.sub && <List key={open!.k} items={sub.sub()} at={open!.at} />}
    </>
  )
}

export function MenuView() {
  const m = use((s) => s.menu)
  if (!m) return null
  return <div className="shade" onPointerDown={close} onContextMenu={(e) => (e.preventDefault(), close())}><List key={`${m.x},${m.y}`} items={m.items} at={m} /></div>
}
