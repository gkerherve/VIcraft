// The page of the probes' own window. It holds no program.
import { useEffect, useState } from 'react'
import { ProbeList } from './ProbeList'
import { type ProbeNews, askProbes, hearProbeNews, keepPlace } from './probeLink'
import { keptTheme, wear } from './theme'

export function ProbeWindow() {
  const [m, setM] = useState<ProbeNews | null>(null)
  useEffect(() => {
    wear(keptTheme())
    let theme = ''
    void hearProbeNews((q) => { if (q.theme !== theme) wear(theme = q.theme); setM(q) }).then(() => askProbes(null, { do: 'hello' }))
    void keepPlace()
  }, [])
  return <aside className="probes out">{m && <ProbeList rows={m.rows} run={m.run} remove={(key) => askProbes(m.from, { do: 'remove', key })} />}</aside>
}
