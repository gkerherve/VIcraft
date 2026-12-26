// Highlight execution: a value on its way along a wire, a dot with a bright line
// behind it and the value beside it.
import { useEffect, useRef } from 'react'
import { WAY, useShot } from './store'

export function Film({ from, d, colour, text }: { from: string; d: string; colour: string; text: (v: any) => string }) {
  const shot = useShot(from)
  return shot ? <Dot key={shot.n} d={d} colour={colour} text={text(shot.value)} /> : null
}
function Dot({ d, colour, text }: { d: string; colour: string; text: string }) {
  const all = useRef<SVGGElement>(null), way = useRef<SVGPathElement>(null), dot = useRef<SVGGElement>(null)
  useEffect(() => {
    const path = way.current!, long = path.getTotalLength(), begun = performance.now()
    let next = 0
    const draw = () => {
      const t = Math.min(1, (performance.now() - begun) / (WAY * 0.92)), at = t * (2 - t) * long, p = path.getPointAtLength(at)
      path.style.strokeDasharray = `${at} ${long + 1}`
      dot.current!.setAttribute('transform', `translate(${p.x} ${p.y})`)
      all.current!.style.visibility = 'visible'
      // There: it stays a moment, then fades.
      const past = performance.now() - begun - WAY
      if (past > 0) all.current!.style.opacity = String(Math.max(0, 1 - past / 250))
      if (past < 250) next = requestAnimationFrame(draw)
      else all.current!.style.visibility = 'hidden'
    }
    draw()
    return () => cancelAnimationFrame(next)
  }, [])
  return (
    <g ref={all} className="film" style={{ visibility: 'hidden' }}>
      <path ref={way} d={d} />
      <g ref={dot}><circle r="6" fill={colour} />{text && <text x="0" y="-11">{text}</text>}</g>
    </g>
  )
}
