import { expect, test, vi } from 'vitest'

vi.stubGlobal('window', {})
const { add, far, fresh, near, tidy } = await import('./projects')
const at = '/Users/me/Lab/Lab.vicraftproj'

test('paths go from the project’s folder on, and back', () => {
  for (const [path, kept] of [['/Users/me/Lab/a.vicraft', 'a.vicraft'], ['/Users/me/Lab/sub/a.csv', 'sub/a.csv'], ['/Users/me/other/b.csv', '../other/b.csv'], ['/Volumes/Disk/c.csv', '/Volumes/Disk/c.csv']]) {
    expect(near(at, path)).toBe(kept)
    expect(far(at, kept)).toBe(path)
  }
  expect(near('C:\\Lab\\p.vicraftproj', 'C:\\Lab\\a.vicraft')).toBe('a.vicraft')
  expect(near('C:\\Lab\\p.vicraftproj', 'D:\\a.vicraft')).toBe('D:\\a.vicraft')
  expect(far(at, '~/x.csv')).toBe('~/x.csv')
})
test('a file is in a project once', () => {
  let p = add(fresh('Lab'), at, ['/Users/me/Lab/a.vicraft', '/Users/me/Lab/a.vicraft', at])
  p = add(p, at, ['/Users/me/Lab/a.vicraft', '/Users/me/Lab/b.csv'], 'Data')
  expect(p.items).toEqual([{ path: 'a.vicraft' }, { path: 'b.csv', in: 'Data' }])
})
test('a damaged project gives what is right in it', () => {
  expect(tidy({ items: [{ path: 'a.vicraft', in: 'Mine' }, { path: 3 }, null], folders: ['Old', 5], builds: [{}, 1] }, 'Lab')).toEqual({ ...fresh('Lab'), items: [{ path: 'a.vicraft', in: 'Mine' }], folders: ['Old', 'Mine'] })
  expect(tidy(null, 'Lab')).toEqual(fresh('Lab'))
})
