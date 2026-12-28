// A menu with no room in its window is shown as one of the system's own,
// which may reach beyond the window. Only menus of plain entries can be:
// those with fields, colours, icons or a search stay drawn in the window.
import type { MenuItem } from './store'

type Items = (MenuItem | null)[]
/** Whether it is made of things to choose and menus of such, and nothing else. */
export function plain(items: Items, depth = 0): boolean {
  return depth < 5 && items.every((i) => !i || (!i.field && !i.icons && !i.colours && !i.find && !i.stay && (!i.sub || plain(i.sub(), depth + 1))))
}
/** How high it is drawn, about: two with a sign stand in a row (four, if they are many). */
export function height(items: Items, signed: (i: MenuItem) => boolean): number {
  let h = 8, run = 0
  const end = () => { h += Math.ceil(run / (run > 8 ? 4 : 2)) * 32; run = 0 }
  for (const i of items) {
    if (i && signed(i)) { run++; continue }
    end()
    h += i ? 24 : 9
  }
  end()
  return h
}
/** Whether it, and each menu in it, has room in a window of this size. */
export function fits(items: Items, signed: (i: MenuItem) => boolean, w: number, h: number, depth = 0): boolean {
  const subs = items.filter((i) => i?.sub)
  if (height(items, signed) > h - 8 || w < (subs.length ? 470 : 235)) return false
  return depth > 4 || subs.every((i) => fits(i!.sub!(), signed, w, h, depth + 1))
}

const text = (i: MenuItem) => `${i.text}${i.note ? `   ${i.note}` : ''}`.replace(/&/g, '&&')
function made(items: Items): any[] {
  if (!items.length) return [{ text: '(nothing)', enabled: false }]
  return items.map((i) => {
    if (!i) return { item: 'Separator' }
    if (i.sub) return { text: text(i), enabled: !i.off, items: made(i.sub()) }
    const action = () => i.do?.()
    return i.ticked ? { text: text(i), enabled: !i.off, checked: true, action } : { text: text(i), enabled: !i.off, action }
  })
}
/** Shows it where the pointer is. */
export async function popup(items: Items) {
  const { Menu } = await import('@tauri-apps/api/menu')
  const menu = await Menu.new({ items: made(items) })
  await menu.popup()
}
