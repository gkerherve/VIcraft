// The ready-made programs.
import * as E from './edit'

export const groups = ['Basics', 'Events', 'Gallery', 'Data', 'Images', 'Signals', 'Simulation', 'Materials', 'Maths', 'Clusters', 'Files', 'Code', 'Electronics', 'Arduino', 'Raspberry Pi', 'Serial', 'Instruments', 'NI-DAQmx', 'Text', 'Game']
export const groupOf = (name: string) => groups.find((g) => name.startsWith(g)) ?? 'Basics'
export const examples = Object.entries(import.meta.glob('../examples/*.vicraft', { eager: true, query: '?raw', import: 'default' }) as Record<string, string>)
  .map(([, text]) => ({ name: E.read(text).name, text })).sort((a, b) => a.name.localeCompare(b.name))
