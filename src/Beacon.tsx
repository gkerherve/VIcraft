// The light that flashes around what a double-click in the other window went to.
import { useEffect, useState } from 'react'

export function useFound() {
  const [found, setFound] = useState({ id: '', turn: 0 })
  useEffect(() => {
    let t = 0
    const go = (e: Event) => {
      const id = (e as CustomEvent<string>).detail
      setFound((f) => ({ id, turn: f.turn + 1 }))
      clearTimeout(t)
      t = window.setTimeout(() => setFound((f) => ({ ...f, id: '' })), 3300)
    }
    addEventListener('klab-found', go)
    return () => { clearTimeout(t); removeEventListener('klab-found', go) }
  }, [])
  return found
}
/** `k` is the zoom: the light is as thick when all is small. */
export function Beacon({ x, y, w, h, k = 1 }: { x: number; y: number; w: number; h: number; k?: number }) {
  const out = 7 / k
  return <div className="beacon" style={{ left: x - out, top: y - out, width: w + 2 * out, height: h + 2 * out, '--u': `${1 / k}px` } as React.CSSProperties}><i /></div>
}
