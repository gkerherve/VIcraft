// What a running program asks: messages, choices, texts, values and files.
import { useEffect, useRef, useState } from 'react'
import { call, choose, inWindow } from './api'
import { blank, parts } from './clusters'
import { Elements } from './Panel'
import { type Asked, say, useLive } from './store'

export function Ask() {
  const ask = useLive((l) => l?.ask), [done, setDone] = useState(0)
  if (!ask || ask.id === done) return null
  const reply = (value: unknown) => { setDone(ask.id); call('reply', { id: ask.id, value: value ?? null }).catch(say) }
  return ask.kind === 'dlg_file' && inWindow ? <Files key={ask.id} ask={ask} reply={reply} /> : <Dialog key={ask.id} ask={ask} reply={reply} />
}

/** The computer's own dialog. */
function Files({ ask, reply }: { ask: Asked; reply: (v: unknown) => void }) {
  const once = useRef(false)
  useEffect(() => {
    if (once.current) return
    once.current = true
    const ends = (ask.q.kinds ?? '').split(/[\s,;]+/).map((e) => e.replace(/^\*?\.?/, '')).filter((e) => e && e !== '*')
    choose(ask.q.what!, String(ask.q.value || '') || undefined, ends.length ? [{ name: ends.join(', '), extensions: ends }] : []).then(reply, (e) => { reply(null); say(e) })
  })
  return null
}

function Dialog({ ask, reply }: { ask: Asked; reply: (v: unknown) => void }) {
  const { kind, q } = ask, type = q.type ?? '', single = kind === 'dlg_values' && !parts(type).length
  const [value, setValue] = useState<any>(q.value), box = useRef<HTMLElement>(null)
  const plain = kind === 'dlg_text' || kind === 'dlg_file', buttons = q.buttons
  useEffect(() => { (box.current?.querySelector<HTMLElement>('input') ?? box.current?.querySelector<HTMLElement>('.main'))?.focus() }, [])
  // Escape is the last answer: Cancel, or the only button.
  const away = () => reply(buttons ? buttons.length - 1 : null)
  // One value is shown like a cluster of one.
  const shape = single ? `{Value:${type}}` : type, shown = single ? [value ?? blank(type)] : value
  return (
    <div className="veil" onPointerDown={(e) => e.stopPropagation()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') away() }}>
      <section className="ask" ref={box} role="dialog" aria-modal="true" aria-label={ask.message || 'Question'}>
        {(ask.message || kind === 'dlg_file') && <p>{ask.message || (q.what === 'folder' ? 'Choose a folder' : q.what === 'save' ? 'Save a file' : 'Open a file')}</p>}
        {plain && <input value={value ?? ''} aria-label={kind === 'dlg_file' ? 'Path' : 'Text'} placeholder={kind === 'dlg_file' ? '/whole/path/of/the/file' : ''} onFocus={(e) => e.target.select()} onChange={(e) => setValue(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') reply(value ?? '') }} />}
        {kind === 'dlg_values' && <Elements type={shape} value={shown} name="Input" give={(v) => setValue(single ? v[0] : v)} />}
        <footer>{buttons ? buttons.map((b, k) => <button key={k} className={k === 0 ? 'main' : ''} onClick={() => reply(k)}>{b || 'OK'}</button>)
          : <><button onClick={() => reply(null)}>Cancel</button><button className="main" onClick={() => reply(value ?? '')}>OK</button></>}</footer>
      </section>
    </div>
  )
}
