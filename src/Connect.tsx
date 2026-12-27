// Connect an AI: a tick for each AI program on this computer. VIcraft writes
// itself among that program's tools; nothing is to be typed.
import { useEffect, useState } from 'react'
import { call } from './api'

interface Host { key: string; label: string; state: 'absent' | 'off' | 'on' | 'elsewhere'; after: string }
const words = { absent: 'Not on this computer', off: 'Not connected', on: 'Connected', elsewhere: 'Connected to another copy of VIcraft' }

export function Connect({ close }: { close: () => void }) {
  const [hosts, setHosts] = useState<Host[] | null>(null), [busy, setBusy] = useState(''), [error, setError] = useState(''), [done, setDone] = useState('')
  const told = (e: unknown) => setError(e instanceof Error ? e.message : String(e))
  const [command, setCommand] = useState(''), [copied, setCopied] = useState(false)
  useEffect(() => { call<Host[]>('mcp_hosts').then(setHosts, told); call<string>('mcp_command').then(setCommand, () => {}) }, [])
  const here = hosts?.filter((h) => h.state !== 'absent') ?? [], away = hosts?.filter((h) => h.state === 'absent') ?? []
  const tick = async (h: Host, on: boolean) => {
    setBusy(h.key); setError(''); setDone('')
    try { setHosts(await call<Host[]>('mcp_connect', { key: h.key, on })); if (on) setDone(h.after) } catch (e) { told(e) }
    setBusy('')
  }
  return (
    <div className="veil" onPointerDown={(e) => e.stopPropagation()} onKeyDown={(e) => { e.stopPropagation(); if (e.key === 'Escape') close() }}>
      <section className="ask build connect" role="dialog" aria-modal="true" aria-label="Connect an AI">
        <h4>Connect an AI</h4>
        <small>Tick an AI program, and it can build, wire and run programs in VIcraft.</small>
        {!hosts && !error && <p>Looking…</p>}
        {here.map((h) => (
          <label key={h.key} className={`tick ${h.state}`}>
            <input type="checkbox" autoFocus={h.key === here[0].key} checked={h.state === 'on'} disabled={!!busy} onChange={(e) => void tick(h, e.target.checked)} />
            <b>{h.label}</b><em>{busy === h.key ? 'Connecting…' : words[h.state]}</em>
          </label>
        ))}
        {hosts?.some((h) => h.state === 'elsewhere') && <small>Tick it to connect it to this copy instead.</small>}
        {hosts && !here.length && <p>None of the AI programs VIcraft knows was found on this computer.</p>}
        {away.length > 0 && <small>Not found on this computer: {away.map((h) => h.label).join(', ')}.</small>}
        {command && <details><summary>Another AI program</summary>
          <small>Any program that takes MCP servers can use VIcraft. Add a server named vicraft with this command:</small>
          <span className="command"><code>{command}</code><button onClick={() => void navigator.clipboard.writeText(command).then(() => setCopied(true), told)}>{copied ? 'Copied' : 'Copy'}</button></span>
        </details>}
        {error && <p className="bad" role="alert">{error}</p>}
        {done && <p className="good" role="status">{done}</p>}
        <footer><button className="main" onClick={close}>Done</button></footer>
      </section>
    </div>
  )
}
