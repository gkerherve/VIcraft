// The icon editor: the picture a program has as a block in another one.
import { memo, useEffect, useRef, useState } from 'react'
import { type Icon, SIDE, area, box, colours, dots, isIcon, letters, line, plain, starter, strips } from './icon'
import { subKey } from './link'
import { edit, get, set, use } from './store'
import { withIcon } from './subvi'

export const IconPicture = memo(function IconPicture({ icon, size }: { icon: Icon; size: number }) {
  return <svg className="own-icon" viewBox="0 0 32 32" width={size} height={size} shapeRendering="crispEdges" aria-hidden="true">{strips(icon).map((s) => <rect key={`${s.x},${s.y}`} x={s.x} y={s.y} width={s.w} height="1" fill={s.c} />)}</svg>
})

/** In the bar at the top: this program's icon, to be changed with a click. */
export function IconButton() {
  const icon = use((s) => s.doc.icon), name = use((s) => s.doc.name)
  return <button onClick={() => set({ iconOf: '' })} data-tip="Icon|What this program looks like as a block in another one. Click to draw it." aria-label="Edit the icon"><IconPicture icon={isIcon(icon) ? icon : starter(name)} size={20} /></button>
}

const tools = { pencil: 'Pencil', line: 'Line', box: 'Rectangle', full: 'Filled rectangle', fill: 'Fill', text: 'Text', pick: 'Take a colour' } as const
type Tool = keyof typeof tools
const signs: Record<Tool, React.ReactNode> = {
  pencil: <path d="M3 13l1-3.500L11.500 2 14 4.500 6.500 12z" />, line: <path d="M3 13L13 3" />, box: <path d="M3 4h10v8H3z" />, full: <path d="M3 4h10v8H3z" fill="currentColor" />,
  fill: <><path d="M7 2l6 6-5 5-6-6z" /><path d="M14 10v3" /></>, text: <path d="M3 3h10M8 3v10" />, pick: <path d="M3 13l6-6M8 4l4 4M10 6l2.500-2.500" />,
}

/** `iconOf` is the sub-VI whose icon it is; "" for the program in this window. */
export function IconEditor() {
  const of = use((s) => s.iconOf)
  return of === null ? null : <Editor key={of} of={of} />
}
function Editor({ of }: { of: string }) {
  const [start] = useState(() => (of ? get().doc.subs?.[of] : get().doc)), own = !!of || !!subKey
  const [name, setName] = useState(start?.name ?? '')
  const [i, setI] = useState<Icon>(() => (isIcon(start?.icon) ? start.icon : starter(name)))
  const [past, setPast] = useState<Icon[]>([])
  const [tool, setTool] = useState<Tool>('pencil'), [colour, setColour] = useState(0)
  const [text, setText] = useState('ABC'), [big, setBig] = useState(false)
  const [draft, setDraft] = useState<Icon | null>(null)
  const from = useRef<{ at: [number, number]; was: Icon; last: [number, number]; c: number } | null>(null), grid = useRef<HTMLDivElement>(null)
  useEffect(() => { grid.current?.focus() }, [])
  const close = () => set({ iconOf: null })
  const keep = (next: Icon) => { if (next !== i) { setPast((p) => [...p.slice(-99), i]); setI(next) } }
  const undo = () => { const p = past.at(-1); if (p) { setI(p); setPast(past.slice(0, -1)) } }
  const save = (icon: Icon | undefined) => { edit((d) => withIcon(d, of, icon, own ? name.trim() : undefined)); close() }
  const spot = (e: React.PointerEvent): [number, number] => { const r = grid.current!.getBoundingClientRect(); return [Math.floor(((e.clientX - r.left) / r.width) * SIDE), Math.floor(((e.clientY - r.top) / r.height) * SIDE)] }
  const down = (e: React.PointerEvent) => {
    if (e.button !== 0 && e.button !== 2) return
    const at = spot(e), c = e.button === 2 ? 1 : colour
    if (tool === 'pick') return setColour(parseInt(i[at[1] * SIDE + at[0]] ?? '0', 16))
    if (tool === 'fill') return keep(dots(i, area(i, at), c))
    if (tool === 'text') return keep(dots(i, letters(text, at, big ? 2 : 1), c))
    grid.current!.setPointerCapture(e.pointerId)
    from.current = { at, was: i, last: at, c }
    setDraft(dots(i, [at], c))
  }
  const move = (e: React.PointerEvent) => {
    const f = from.current, at = spot(e)
    if (!f) return void (tool === 'text' && setDraft(dots(i, letters(text, at, big ? 2 : 1), colour)))
    if (tool === 'pencil') { f.was = dots(f.was, line(f.last, at), f.c); f.last = at; setDraft(f.was) } else setDraft(dots(f.was, tool === 'line' ? line(f.at, at) : box(f.at, at, tool === 'full'), f.c))
  }
  const up = () => { if (from.current && draft) keep(draft); from.current = null; setDraft(null) }
  const shown = draft ?? i
  return (
    <div className="veil" onPointerDown={(e) => e.stopPropagation()} onContextMenu={(e) => e.preventDefault()} onKeyDown={(e) => {
      e.stopPropagation()
      if (e.key === 'Escape') close()
      if ((e.metaKey || e.ctrlKey) && e.key === 'z' && !(e.target as Element).matches('input')) { e.preventDefault(); undo() }
    }}>
      <section className="icon-editor" role="dialog" aria-modal="true" aria-label="Icon editor">
        <h4>Icon{own ? <label>Name<input value={name} maxLength={60} onChange={(e) => setName(e.target.value)} /></label> : ` of “${name}”`}</h4>
        <div className="work">
          <div className="kit">{(Object.keys(tools) as Tool[]).map((t) => <button key={t} className={tool === t ? 'on' : ''} aria-pressed={tool === t} aria-label={tools[t]} title={tools[t]} onClick={() => setTool(t)}><svg viewBox="0 0 16 16" width="17" height="17" fill="none" stroke="currentColor" strokeWidth="1.500" strokeLinejoin="round" strokeLinecap="round">{signs[t]}</svg></button>)}</div>
          <div className="sheet" ref={grid} tabIndex={-1} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onPointerLeave={() => { if (!from.current) setDraft(null) }}><IconPicture icon={shown} size={352} /></div>
          <div className="side">
            <div className="colours">{colours.map((c, k) => <button key={c} style={{ background: c }} className={colour === k ? 'on' : ''} aria-pressed={colour === k} aria-label={`Colour ${k + 1}`} onClick={() => setColour(k)} />)}</div>
            <label>Text<input value={text} maxLength={10} onFocus={() => setTool('text')} onChange={(e) => { setText(e.target.value); setTool('text') }} /></label>
            <label className="tick"><input type="checkbox" checked={big} onChange={(e) => { setBig(e.target.checked); setTool('text') }} />Large text</label>
            <span>On the diagram</span><div className="real"><IconPicture icon={shown} size={46} /></div>
          </div>
        </div>
        <footer>
          <button onClick={undo} disabled={!past.length}>Undo</button><button onClick={() => keep(plain)}>Clear</button><button onClick={() => keep(starter(name))}>Border and name</button>
          <button onClick={() => save(undefined)} title="The block shows its name, as before">No icon</button><i /><button onClick={close}>Cancel</button><button className="main" onClick={() => save(i)}>OK</button>
        </footer>
        <small>The right mouse button draws in white.</small>
      </section>
    </div>
  )
}
