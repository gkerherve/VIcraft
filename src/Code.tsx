// Blocks you write in: the Formula Node and the Python Node. A box on the
// diagram with the text, and the inputs and outputs by name at its border.
import { type KeyboardEvent, type PointerEvent as RPointer, useRef } from 'react'
import { pieces, typed } from './codeText'
import * as E from './edit'
import { type Node, inputs, look, outputs } from './model'
import { edit, use } from './store'

export function CodeNode({ n, common, className, wrong, resize }: { n: Node; common: any; className: string; wrong?: string; resize: (e: RPointer) => void }) {
  const back = useRef<HTMLPreElement>(null), text = String(n.props.code ?? '')
  const type = use((s) => outputs(n).map((p) => s.types[`${n.id}:${p.name}`] ?? '').join('|')).split('|')
  const give = (code: string) => edit((d) => E.setProps(d, n.id, { code }), `code${n.id}`)
  const stop = (e: { stopPropagation(): void }) => e.stopPropagation()
  const down = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    e.stopPropagation()
    const q = e.currentTarget
    if (e.key === 'Escape') return q.blur()
    if ((e.metaKey || e.ctrlKey) && e.key === 'a') { e.preventDefault(); return q.select() }
    const put = e.metaKey || e.ctrlKey || e.altKey || e.shiftKey ? null : typed(e.key, n.kind, text.slice(0, q.selectionStart))
    if (put === null) return
    e.preventDefault()
    // As if typed, so that the box can undo it.
    if (!document.execCommand('insertText', false, put)) { q.setRangeText(put, q.selectionStart, q.selectionEnd, 'end'); give(q.value) }
  }
  const side = (which: 'ins' | 'outs') => {
    const own: string[] = n.props[which] ?? [], fixed = (which === 'ins' ? inputs(n) : outputs(n)).slice(own.length)
    return (
      <div className={`names ${which}`}>
        {own.map((name, k) => <input key={k} value={name} size={Math.max(2, Math.min(12, name.length))} spellCheck={false} aria-label={`${which === 'ins' ? 'Input' : 'Output'} ${k + 1}`} data-tip={`${which === 'ins' ? 'Input' : 'Output'}|Type its name. Right-click the block to add or remove some.`}
          style={which === 'outs' ? { borderColor: look(type[k] || undefined).colour } : undefined} onPointerDown={stop} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Enter' || e.key === 'Escape') e.currentTarget.blur() }}
          onChange={(e) => { const v = e.target.value.replace(/[^\p{L}\d_]/gu, ''); edit((d) => E.setProps(d, n.id, { [which]: own.map((q, j) => (j === k ? v : q)) }), `name${which}${k}${n.id}`) }} />)}
        {fixed.map((p) => <span key={p.name}>{p.name}</span>)}
      </div>
    )
  }
  return (
    <div {...common} className={`node code ${n.kind} ${className}`}>
      {side('ins')}
      <div className="page">
        <pre ref={back} aria-hidden="true">{pieces(n.kind, text).map(([c, t], k) => (c ? <i key={k} className={`k-${c}`}>{t}</i> : t))}{'\n '}</pre>
        <textarea value={text} spellCheck={false} aria-label={n.kind === 'python_node' ? 'Python' : 'Formulas'} autoCapitalize="off" autoCorrect="off" wrap="off" onPointerDown={(e) => { if (e.button === 0) e.stopPropagation() }}
          onWheel={(e) => { const q = e.currentTarget; if (!e.ctrlKey && !e.metaKey && document.activeElement === q && (q.scrollHeight > q.clientHeight || q.scrollWidth > q.clientWidth)) e.nativeEvent.stopPropagation() }}
          onScroll={(e) => { back.current!.scrollTop = e.currentTarget.scrollTop; back.current!.scrollLeft = e.currentTarget.scrollLeft }} onKeyDown={down} onChange={(e) => give(e.target.value)} />
        {wrong && <p>{wrong}</p>}
      </div>
      {side('outs')}
      <div className="corner" onPointerDown={resize} />
    </div>
  )
}
