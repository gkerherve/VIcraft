// Start, pause and stop, the same in both windows, and the help that shows
// when the pointer rests on a button.
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Icon } from './icons'
import { role } from './link'
import { get, showOther, toggleGrid, togglePalette, use } from './store'

export function RunBar({ act, step }: { act: (name: string) => void; step?: boolean }) {
  const running = use((s) => s.running), paused = use((s) => s.paused), broken = use((s) => s.problems.length)
  const start = broken && !running ? `Cannot run: ${broken} problem${broken > 1 ? 's' : ''}|Click to go to what is wrong.` : paused ? 'Go on|Goes on from where it was paused.' : running ? 'Running|The program is at work. The red button ends it.' : 'Start|Runs the program. Ctrl+R'
  return (
    <>
      <button className={`run ${broken && !running ? 'broken' : ''} ${running && !paused ? 'on' : ''}`} disabled={running && !paused} onClick={() => act(paused ? 'pause' : 'run')} data-tip={start} aria-label={start.split('|')[0]}><Icon name={broken && !running ? 'broken' : running && !paused ? 'running' : 'run'} /></button>
      <button className={`pause ${paused ? 'on' : ''}`} aria-pressed={paused} disabled={!running} onClick={() => act('pause')} data-tip="Pause|Holds the program where it is. Outputs stay as they are. Click again to go on." aria-label="Pause"><Icon name="pause" /></button>
      {step && <>
        <button className="step" disabled={!paused} onClick={() => act('step')} data-tip="Step Into|While paused: runs one block, then pauses again. Goes into loops, cases and sub-VIs. F11" aria-label="Step Into"><Icon name="step-into" /></button>
        <button className="step" disabled={!paused} onClick={() => act('step-over')} data-tip="Step Over|While paused: runs one block with all that is in it, then pauses again. F10" aria-label="Step Over"><Icon name="step" /></button>
        <button className="step" disabled={!paused} onClick={() => act('step-out')} data-tip="Step Out|While paused: finishes this loop, case or sub-VI, then pauses again. Shift+F11" aria-label="Step Out"><Icon name="step-out" /></button>
      </>}
      <button className="abort" disabled={!running} onClick={() => act('abort')} data-tip="Stop|Ends the program at once. Ctrl+." aria-label="Stop"><Icon name="stop" /></button>
      {running && <div className={`working ${paused ? 'held' : ''}`} aria-hidden="true"><i /></div>}
    </>
  )
}

/** Brings the other window of the program to the front: on the right of both bars. */
export function OtherButton() {
  const name = role === 'panel' ? 'Block Diagram' : 'Front Panel'
  return <button onClick={() => void showOther()} data-tip={`Show the ${name}|Ctrl+E`} aria-label={name}><Icon name={role === 'panel' ? 'diagram' : 'panel'} /></button>
}

/** Each window has its own grid. Alt moves freely while it is on. */
export function GridButton() {
  const grid = use((s) => s.grid)
  return <button className={grid ? 'on' : ''} aria-pressed={grid} onClick={toggleGrid} data-tip={`Snap to grid: ${grid ? 'on' : 'off'}|Things you move or resize line up on the grid. Hold Alt to place one freely. Ctrl+G`} aria-label="Snap to grid"><Icon name="grid" /></button>
}

/** One movable window with everything in it. */
export function PaletteButton() {
  const on = use((s) => s.palette)
  return <button className={on ? 'on' : ''} aria-pressed={on} onClick={togglePalette} data-tip={role === 'diagram' ? 'Floating palette|Everything in one small window you can move. Ctrl+K' : 'Floating palette|All controls and indicators in one small window you can move. Ctrl+K'} aria-label="Floating palette"><Icon name="palette" /></button>
}

/** Shows the `data-tip` ("name|help") of what the pointer is on. */
export function Tip() {
  const [tip, setTip] = useState<{ text: string; r: DOMRect } | null>(null)
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let timer = 0
    let on: Element | null = null
    const over = (e: Event) => {
      const el = (e.target as Element).closest?.('[data-tip]') ?? null
      if (el === on) return
      on = el
      clearTimeout(timer)
      setTip(null)
      if (el) timer = window.setTimeout(() => el.isConnected && setTip({ text: el.getAttribute('data-tip')!.split('|').slice(0, get().help && el.matches('[data-kind]') ? 1 : 9).join('|'), r: el.getBoundingClientRect() }), 200)
    }
    const off = () => { on = null; clearTimeout(timer); setTip(null) }
    document.addEventListener('pointerover', over)
    document.addEventListener('focusin', over)
    document.addEventListener('pointerdown', off)
    document.documentElement.addEventListener('pointerleave', off)
    return () => {
      off()
      document.removeEventListener('pointerover', over)
      document.removeEventListener('focusin', over)
      document.removeEventListener('pointerdown', off)
      document.documentElement.removeEventListener('pointerleave', off)
    }
  }, [])
  // Below a button of the top bar, beside one of the side bars; kept inside.
  useLayoutEffect(() => {
    const b = box.current
    if (!b || !tip) return
    const { r } = tip, w = b.offsetWidth, h = b.offsetHeight
    const top = r.top < 40
    const x = top ? r.left : r.right + 8 + w < innerWidth ? r.right + 8 : r.left - 8 - w
    b.style.left = `${Math.max(4, Math.min(innerWidth - w - 4, x))}px`
    b.style.top = `${Math.max(4, Math.min(innerHeight - h - 4, top ? r.bottom + 6 : r.top))}px`
  }, [tip])
  if (!tip) return null
  const [name, ...help] = tip.text.split('|')
  return <div className="tip" role="tooltip" ref={box}><b>{name}</b>{help.map((h, k) => <p key={k}>{h}</p>)}</div>
}
