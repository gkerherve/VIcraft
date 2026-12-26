// The page of a palette's own window.
import { useEffect, useLayoutEffect, useState } from 'react'
import { role } from './link'
import { Palette } from './Toolbars'
import { keptDark, keptDeep, wear } from './theme'
import { type Shown, type Tell, hearTools, only, tellTools, toolsWindow } from './toolsLink'

const placeKey = `klab-palette-window-${role}`

export function PaletteWindow() {
  const [shown, setShown] = useState<Shown>({ dark: keptDark(), deep: keptDeep(), some: false, running: false, held: '', subs: [] })
  const [over, setOver] = useState('')
  useEffect(() => {
    hearTools<Tell>((m) => {
      if (m.t === 'shown') { wear(m.shown.dark, m.shown.deep); setShown(m.shown) }
      else if (m.t === 'find') dispatchEvent(new Event('klab-find'))
      else if (m.t === 'moved') localStorage.setItem(placeKey, JSON.stringify([m.x, m.y]))
      else {
        // The pointer, also while another window has the keyboard: a page is not told of it then.
        const tile = document.elementFromPoint(m.x, m.y)?.closest('.tile')
        setOver(tile?.getAttribute('aria-label') ?? '')
        const kind = tile?.getAttribute('data-kind')
        if (kind) tellTools({ do: 'over', kind, sub: tile!.getAttribute('data-sub') ?? undefined })
      }
    }).then(() => tellTools({ do: 'hello' }))
    // A group opens beside its palette.
    if (!only) try { const [x, y] = JSON.parse(localStorage.getItem(placeKey)!); toolsWindow('move', x, y) } catch { /* Not moved yet. */ }
    // The keyboard goes back to the program after a click, but not while searching.
    const back = (e: Event) => { if (!(e.target as Element).closest('input, .top')) toolsWindow('front') }
    addEventListener('click', back)
    return () => removeEventListener('click', back)
  }, [])
  useLayoutEffect(() => {
    const el = document.querySelector<HTMLElement>('.palette')!, fit = () => toolsWindow('size', 0, el.offsetHeight)
    const seen = new ResizeObserver(fit)
    seen.observe(el)
    return () => seen.disconnect()
  }, [])
  return <Palette out={shown} pointed={over} only={only ?? undefined} />
}
