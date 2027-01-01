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
  // How the text is shown: kept with the block.
  const wrap = n.props.wrap !== false, numbered = n.props.numbers !== false, fs = Math.max(9, Math.min(22, Number(n.props.size) || 12.5)), lh = Math.round(fs * 1.38)
  const set = (p: Record<string, unknown>) => edit((d) => E.setProps(d, n.id, p), `look${n.id}`)
  // Line by line, so that each has its number, also when it runs over several rows.
  const lines: [string, string][][] = [[]]
  for (const [c, t] of pieces(n.kind, text)) t.split('\n').forEach((part, k) => { if (k) lines.push([]); if (part) lines.at(-1)!.push([c, part]) })
  const gutter = numbered ? String(lines.length).length * fs * 0.62 + 16 : 7
  /** As large as its text, within reason. */
  const fit = () => {
    const longest = Math.max(...text.split('\n').map((l) => l.replace(/\t/g, '    ').length)), names = (l: string[] = []) => Math.max(0, ...l.map((q) => q.length)) * 7 + 22
    const w = Math.round(Math.min(wrap ? 760 : 1400, Math.max(260, longest * fs * 0.602 + gutter + 30 + names(n.props.ins) + names(n.props.outs))))
    const rows = wrap ? lines.reduce((a, l) => a + Math.max(1, Math.ceil(l.reduce((b, q) => b + q[1].length, 0) * fs * 0.602 / Math.max(60, w - gutter - 30 - names(n.props.ins) - names(n.props.outs)))), 0) : lines.length
    edit((d) => E.resize(d, n.id, w, Math.round(Math.min(1100, Math.max(90, (rows + 1) * lh + 50)))), `fit${n.id}`)
  }
  const tool = (label: string, tip: string, sign: string, go: () => void, on?: boolean) => <button aria-label={label} aria-pressed={on} data-tip={`${label}|${tip}`} onPointerDown={stop} onClick={go}>{sign}</button>
  const title = n.kind === 'python_node' ? 'Python' : n.kind === 'dll_node' ? 'Call Library · the function as in C' : 'Formula Node · C-like, as in LabVIEW'
  const side = (which: 'ins' | 'outs') => {
    const own: string[] = n.kind === 'dll_node' ? [] : n.props[which] ?? [], fixed = (which === 'ins' ? inputs(n) : outputs(n)).slice(own.length)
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
      <div className="body">
      <div className="tools">
        {tool('Wrap long lines', 'A line too long for the box goes on in the next row.', '↵', () => set({ wrap: !wrap }), wrap)}
        {tool('Line numbers', 'Shows the number of each line.', '#', () => set({ numbers: !numbered }), numbered)}
        {tool('Smaller text', '', 'A−', () => set({ size: fs - 1 }))}
        {tool('Larger text', '', 'A+', () => set({ size: fs + 1 }))}
        {tool('Fit the box to the text', 'Makes the block as large as what is written in it.', '⤢', fit)}
        <em>{title} · {lines.length} {lines.length === 1 ? 'line' : 'lines'}</em>
      </div>
      <div className={`page ${wrap ? 'wraps' : ''}`} style={{ ['--fs' as string]: `${fs}px`, ['--lh' as string]: `${lh}px`, ['--gutter' as string]: `${gutter}px` }}>
        <pre ref={back} aria-hidden="true">{lines.map((l, j) => <div key={j} className="ln" data-n={numbered ? j + 1 : undefined}>{l.map(([c, t], k) => (c ? <i key={k} className={`k-${c}`}>{t}</i> : t))}</div>)}<div className="ln"> </div></pre>
        <textarea value={text} spellCheck={false} aria-label={n.kind === 'python_node' ? 'Python' : n.kind === 'dll_node' ? 'Function, as in C' : 'Formulas'} autoCapitalize="off" autoCorrect="off" wrap={wrap ? 'soft' : 'off'} onPointerDown={(e) => { if (e.button === 0) e.stopPropagation() }}
          onWheel={(e) => { const q = e.currentTarget; if (!e.ctrlKey && !e.metaKey && document.activeElement === q && (q.scrollHeight > q.clientHeight || q.scrollWidth > q.clientWidth)) e.nativeEvent.stopPropagation() }}
          onScroll={(e) => { back.current!.scrollTop = e.currentTarget.scrollTop; back.current!.scrollLeft = e.currentTarget.scrollLeft }} onKeyDown={down} onChange={(e) => give(e.target.value)} />
        {wrong && <p>{wrong}</p>}
      </div>
      </div>
      {side('outs')}
      <div className="corner" onPointerDown={resize} />
    </div>
  )
}
