import * as E from './edit'
import { convert, listTypes } from './lists'
import { type Node, inputs, spec, typeName } from './model'
import { rename } from './subvi'
import { edit, findPorts, use } from './store'
import { visibleText } from './Diagram'

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return <label className="field"><span>{label}</span>{children}</label>
}
function Num({ n, name, label, step }: { n: Node; name: string; label: string; step?: number }) {
  return <Field label={label}><input type="number" step={step ?? 'any'} value={n.props[name] ?? ''} onChange={(e) => { const v = e.target.valueAsNumber; if (!Number.isNaN(v)) edit((d) => E.setProps(d, n.id, { [name]: v }), `prop${name}${n.id}`) }} /></Field>
}
function Choice({ n, name, label, options }: { n: Node; name: string; label: string; options: [string | number, string][] }) {
  return <Field label={label}><select value={n.props[name]} onChange={(e) => { const v = options.find((o) => String(o[0]) === e.target.value)![0]; edit((d) => E.setProps(d, n.id, { [name]: v })) }}>{options.map(([v, t]) => <option key={v} value={v}>{t}</option>)}</select></Field>
}
function Text({ n, name, label }: { n: Node; name: string; label: string }) {
  return <Field label={label}><input value={n.props[name] ?? ''} onChange={(e) => { const v = e.target.value; edit((d) => E.setProps(d, n.id, { [name]: v }), `prop${name}${n.id}`) }} /></Field>
}
function PortChoice({ n }: { n: Node }) {
  const ports = use((s) => s.ports[n.kind === 'arduino_open' ? 'board' : 'serial'])
  const all = ports.includes(n.props.port) ? ports : [...ports, n.props.port]
  return (
    <Field label="Port">
      <select value={n.props.port} onFocus={findPorts} onPointerDown={findPorts} onChange={(e) => { const port = e.target.value; edit((d) => E.setProps(d, n.id, { port })) }}>
        {all.map((p) => <option key={p} value={p}>{p === 'Simulated' ? 'Simulated Arduino' : p === 'Loopback' ? 'Loopback (for testing)' : p.replace(/^\/dev\/(cu\.)?/, '')}{ports.includes(p) ? '' : ' (not connected)'}</option>)}
      </select>
    </Field>
  )
}

const carried = ['[dbl]', '[i32]', '[bool]', '[str]', '[[dbl]]', 'err', 'board', 'serial']

export function Inspector() {
  const n = use((s) => (s.selected.size === 1 ? s.doc.nodes.find((q) => s.selected.has(q.id)) : undefined))
  const wires = use((s) => s.doc.wires)
  const wrong = use((s) => s.problems.find((p) => n && p.node === n.id)?.message)
  if (!n) return null
  const s = spec(n.kind)
  const plot = ['chart', 'graph', 'xy_graph'].includes(n.kind)
  const numeric = n.kind === 'num_control' || n.kind === 'num_indicator'
  const open = inputs(n).filter((p) => p.default != null && !wires.some((w) => w.to.node === n.id && w.to.port === p.name))
  return (
    <section className="inspector" aria-label="Properties" onKeyDown={(e) => e.stopPropagation()}>
      <h3>{s.title}: properties</h3>
      {wrong && <p className="wrong">{wrong}</p>}
      {n.kind === 'subvi' && <Field label="Name"><input value={n.ports?.title ?? ''} onChange={(e) => { const name = e.target.value; edit((d) => rename(d, n.props.sub, name), `sub${n.props.sub}`) }} /></Field>}
      {(n.kind === 'array_control' || n.kind === 'array_const') && <Field label="Elements"><select value={n.props.type} onChange={(e) => { const type = e.target.value; edit((d) => E.setProps(d, n.id, { type, value: convert(type, n.props.value) })) }}>{listTypes.map(([t, w]) => <option key={t} value={t}>{w}</option>)}</select></Field>}
      {n.kind === 'wire_in' && <Choice n={n} name="type" label="Carries" options={[...new Set([...carried, n.props.type as string])].map((t) => [t, t === 'err' || t === 'board' || t === 'serial' ? typeName(t) : t.startsWith('{') ? `cluster ${t}` : typeName(t)])} />}
      {(s.panel || s.group === 'Sub-VIs') && <Field label="Label"><input value={n.label} onChange={(e) => { const label = e.target.value; edit((d) => E.change(d, n.id, { label }), `label${n.id}`) }} /></Field>}
      {(numeric || n.kind === 'num_const') && <Choice n={n} name="rep" label="Representation" options={[['dbl', 'DBL (real number)'], ['i32', 'I32 (integer)']]} />}
      {n.kind === 'num_control' && <Choice n={n} name="style" label="Style" options={[['numeric', 'Numeric'], ['knob', 'Knob'], ['slider', 'Horizontal slider'], ['vslider', 'Vertical slider']]} />}
      {n.kind === 'num_indicator' && <Choice n={n} name="style" label="Style" options={[['numeric', 'Numeric'], ['gauge', 'Gauge'], ['tank', 'Tank'], ['thermometer', 'Thermometer']]} />}
      {n.kind === 'bool_control' && <><Choice n={n} name="style" label="Style" options={[['switch', 'Switch'], ['button', 'Push button'], ['stop', 'Stop button']]} /><Choice n={n} name="action" label="Mechanical action" options={[['switch', 'Switch when pressed'], ['latch', 'Latch when pressed']]} /></>}
      {n.kind === 'num_const' && <Num n={n} name="value" label="Value" />}
      {(numeric && n.props.style !== 'numeric') && <><Num n={n} name="min" label="Minimum" /><Num n={n} name="max" label="Maximum" /></>}
      {n.kind === 'chart' && <Num n={n} name="history" label="History (samples)" step={1} />}
      {plot && <><Field label="Autoscale Y"><input type="checkbox" checked={!!n.props.auto} onChange={(e) => { const auto = e.target.checked; edit((d) => E.setProps(d, n.id, { auto })) }} /></Field>{!n.props.auto && <><Num n={n} name="min" label="Y minimum" /><Num n={n} name="max" label="Y maximum" /></>}</>}
      {plot && <>
        <Text n={n} name="names" label="Curve names, comma between" />
        <Text n={n} name="looks" label="Drawn as: line, points, both or bars" />
        <Text n={n} name="xlabel" label="X axis" /><Text n={n} name="ylabel" label="Y axis" />
      </>}
      {n.kind === 'str_control' && <Choice n={n} name="style" label="Style" options={[['text', 'Text'], ['path', 'File path']]} />}
      {(s.grow || n.kind === 'unbundle') && <Field label={n.kind === 'unbundle' ? 'Outputs' : 'Inputs'}><input type="number" min={1} max={64} value={n.props.n} onChange={(e) => { const k = e.target.valueAsNumber; if (k >= 1 && k <= 64) edit((d) => E.tidy(E.setProps(d, n.id, { n: Math.round(k) }))) }} /></Field>}
      {n.kind.endsWith('_open') && <PortChoice n={n} />}
      {n.kind === 'serial_open' && <>
        <Choice n={n} name="data" label="Data bits" options={[[8, '8'], [7, '7'], [6, '6'], [5, '5']]} />
        <Choice n={n} name="parity" label="Parity" options={[['none', 'None'], ['even', 'Even'], ['odd', 'Odd']]} />
        <Choice n={n} name="stop" label="Stop bits" options={[[1, '1'], [2, '2']]} />
        <Choice n={n} name="flow" label="Flow control" options={[['none', 'None'], ['hardware', 'RTS/CTS'], ['software', 'XON/XOFF']]} />
      </>}
      {open.length > 0 && <h4>Unwired inputs</h4>}
      {open.map((p) => {
        const v = n.inputs[p.name] ?? p.default
        const give = (value: any) => edit((d) => E.change(d, n.id, (q) => ({ inputs: { ...q.inputs, [p.name]: value } })), `in${p.name}${n.id}`)
        return (
          <Field key={p.name} label={p.label ?? p.name}>
            {p.type === 'bool' ? <input type="checkbox" checked={v} onChange={(e) => give(e.target.checked)} />
              : p.type === 'str' ? <input value={visibleText(v)} title={typeName(p.type)} onChange={(e) => give(e.target.value.replace(/\\n/g, '\n').replace(/\\r/g, '\r').replace(/\\t/g, '\t'))} />
              : <input type="number" step={p.type === 'i32' ? 1 : 'any'} value={v} onChange={(e) => { if (!Number.isNaN(e.target.valueAsNumber)) give(e.target.valueAsNumber) }} />}
          </Field>
        )
      })}
    </section>
  )
}
