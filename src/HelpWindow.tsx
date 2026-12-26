// The page of the help's own window, one for the diagram and the front panel.
// It knows no program: the window that is pointed at sends what to tell.
import { useEffect, useLayoutEffect, useState } from 'react'
import { keptDark, wear } from './theme'
import { type Tell, type Told, hearTold, hearTools, tellTools, toolsWindow } from './toolsLink'

const placeKey = 'klab-help-window'

export function HelpWindow() {
  const [told, setTold] = useState<Told>({ from: '', fresh: true, title: 'Help', html: '<p>Point at a block, a wire or a tool.</p>' })
  useEffect(() => {
    wear(keptDark())
    // Values that change come only from where the pointer was last.
    hearTold((m) => setTold((now) => (m.fresh || m.from === now.from ? m : now)))
    hearTools<Tell>((m) => {
      if (m.t === 'shown') wear(m.shown.dark, m.shown.deep)
      else if (m.t === 'moved') localStorage.setItem(placeKey, JSON.stringify([m.x, m.y]))
    }).then(() => tellTools({ do: 'hello' }))
    try { const [x, y] = JSON.parse(localStorage.getItem(placeKey)!); toolsWindow('move', x, y) } catch { /* Not moved yet. */ }
    const back = (e: Event) => { if (!(e.target as Element).closest('.top')) toolsWindow('front') }
    addEventListener('click', back)
    return () => removeEventListener('click', back)
  }, [])
  useLayoutEffect(() => {
    const el = document.querySelector<HTMLElement>('.palette')!, fit = () => toolsWindow('size', 0, el.offsetHeight)
    const seen = new ResizeObserver(fit)
    seen.observe(el)
    return () => seen.disconnect()
  }, [])
  return (
    <aside className="palette helper out" aria-label="Help">
      <div className="top" onPointerDown={(e) => { if (e.button === 0 && !(e.target as Element).closest('button')) toolsWindow('grab') }}><b>{told.title}</b><button aria-label="Close the help" onClick={() => tellTools({ do: 'close-help' })}>✕</button></div>
      {/* Made by React in the other window, so any text of the user's is already made safe. */}
      <div className="told" dangerouslySetInnerHTML={{ __html: told.html }} />
    </aside>
  )
}
