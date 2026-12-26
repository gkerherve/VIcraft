// Where the program shown in a sub-VI's window is in the whole program, and how a
// change of it comes back into that.
import type { Doc, Node, Part } from './model'
import * as S from './subvi'

// A ready-made block opened from a diagram has no sub-VI yet. Its key is the way
// to it: the sub-VI it is in ("" for the program itself), then its id, and the id
// of a block inside that one, and so on. No key or id has a dot in it.
const inside = 'inside.'
export const insideKey = (holder: string, id: string) => (holder.startsWith(inside) ? `${holder}.${id}` : `${inside}${holder}.${id}`)
const split = (key: string) => {
  const [, base, ...ids] = key.split('.'), id = ids.pop()!
  return { id, holder: ids.length ? [inside + base, ...ids].join('.') : base }
}
const within = (d: Doc, holder: string): Doc | null => (holder ? partAt(d, holder) : d)
const blockOf = (d: Doc, key: string): Node | undefined => { const { holder, id } = split(key); return within(d, holder)?.nodes.find((n) => n.id === id) }
/** The sub-VI's own key: a ready-made block has one once it was changed. */
export function keyNow(d: Doc, key: string): string {
  if (!key.startsWith(inside)) return key
  const n = blockOf(d, key)
  return n?.kind === 'subvi' ? n.props.sub : key
}
/** The sub-VIs that cannot be put into this one, for it is in them, or is it. */
export function chain(d: Doc, key: string): string[] {
  const k = keyNow(d, key)
  return !k.startsWith(inside) ? [k] : split(k).holder ? chain(d, split(k).holder) : []
}
/** What that window shows, or null if it is gone. */
export function partAt(d: Doc, key: string): Doc | null {
  const k = keyNow(d, key), p: Part | undefined = k.startsWith(inside) ? S.insides[blockOf(d, k)?.kind ?? ''] : d.subs?.[k]
  return p ? { ...p, subs: d.subs } : null
}
/** The program with this change of a sub-VI in it. */
export function putAt(d: Doc, key: string, sub: Doc): Doc {
  const k = keyNow(d, key)
  if (!partAt(d, k)) return d
  if (!k.startsWith(inside)) return S.refresh({ ...d, subs: { ...d.subs, ...sub.subs, [k]: S.partOf(sub) } })
  const { holder, id } = split(k), next = S.own(within(d, holder)!, id, sub)
  return holder ? putAt(d, holder, next) : next
}
