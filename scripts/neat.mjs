// Lays out the examples named on the command line with LabCraft's own Clean Up
// Diagram. Used by examples.py; run from the project folder.
import { readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'vite'
const vite = await createServer({ server: { middlewareMode: true, ws: false }, appType: 'custom', logLevel: 'error', optimizeDeps: { noDiscovery: true } })
const E = await vite.ssrLoadModule('/src/edit.ts'), { cleanUp } = await vite.ssrLoadModule('/src/tidy.ts')
for (const f of process.argv.slice(2)) {
  const p = JSON.parse(readFileSync(f, 'utf8')), d = cleanUp(E.tidy(E.read(JSON.stringify(p))))
  writeFileSync(f, JSON.stringify({ format: p.format, version: p.version, name: d.name, nodes: d.nodes, wires: d.wires }, null, 1))
}
await vite.close()
