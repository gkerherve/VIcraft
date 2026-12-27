import { expect, test, vi } from 'vitest'

vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {} })
vi.stubGlobal('location', { search: '' })
vi.stubGlobal('window', {})
const { viewer } = await import('./api')

test('a data file opens in the program that shows such a file', async () => {
  for (const [path, reader] of [['/a/b.CSV', 'file_table'], ['C:\\x\\Au 4f.vms', 'file_vamas']]) {
    const f = (await viewer(path))!, p = JSON.parse(f.text)
    expect(p.nodes.find((n: { id: string }) => n.id === 'file').props.value).toBe(path)
    expect(p.nodes.some((n: { kind: string }) => n.kind === reader)).toBe(true)
    expect([f.path, f.go]).toEqual([null, true])
  }
  expect((await viewer('/a/Au 4f.vms'))!.name).toBe('Au 4f.vms')
  expect(await viewer('/a/b.vicraft')).toBeNull()
}, 30000) // all the examples are read first: slow on a busy computer
