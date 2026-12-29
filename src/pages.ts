// A Tab Control, as LabVIEW's: a control whose value is the page in front, and which holds
// the controls and indicators put on it. Each of those says where it lives in `props.page`,
// "<the tab's id>#<the page's number>", and shows only while that page is in front,
// whether the program runs or not.
import type { Node } from './model'

/** A Tab Control on the front panel. */
export const isTab = (n: Node) => n.kind === 'num_control' && n.props.style === 'pages' && !!n.panel

/** The tab and the page a control lives on, if any. */
export function pageOf(n: Node): [string, number] | null {
  const p = n.props.page
  if (typeof p !== 'string') return null
  const at = p.lastIndexOf('#'), k = +p.slice(at + 1)
  return at > 0 && Number.isInteger(k) && k >= 0 ? [p.slice(0, at), k] : null
}

/** The page of a tab that is in front. */
export const front = (tab: Node, now?: unknown) => Math.max(0, Math.round(+(now ?? tab.props.value) || 0))

/** Whether a control is on a page that is not in front: `now` is the tab's value while the program runs. */
export function hidden(n: Node, nodes: Node[], now?: unknown) {
  const home = pageOf(n), tab = home && nodes.find((q) => q.id === home[0])
  return !!home && !!tab && isTab(tab) && front(tab, now) !== home[1]
}

/** What lives on a tab, on any of its pages. */
export const onTab = (nodes: Node[], tab: string) => nodes.filter((n) => pageOf(n)?.[0] === tab).map((n) => n.id)

/** The ids, and with each Tab Control among them all that lives on it: they move together. */
export function withPages(nodes: Node[], ids: Set<string>) {
  const all = new Set(ids)
  for (const n of nodes) if (ids.has(n.id) && isTab(n)) for (const id of onTab(nodes, n.id)) all.add(id)
  return all
}

/** After a move: what lies with its middle on a Tab Control lives on the page in front; what lies on none lives on none. */
export function settle(nodes: Node[], moved: Set<string>): Node[] {
  const tabs = nodes.filter(isTab)
  if (!tabs.length && !nodes.some((n) => moved.has(n.id) && n.props.page !== undefined)) return nodes
  return nodes.map((n) => {
    if (!moved.has(n.id) || !n.panel || isTab(n)) return n
    const x = n.panel.x + n.panel.w / 2, y = n.panel.y + n.panel.h / 2
    // The last one drawn lies on top.
    const tab = [...tabs].reverse().find(({ panel: r }) => x >= r!.x && x <= r!.x + r!.w && y >= r!.y && y <= r!.y + r!.h)
    const page = tab ? `${tab.id}#${front(tab)}` : undefined
    // One that stays on its tab keeps its page, also when another page is in front.
    if (tab && pageOf(n)?.[0] === tab.id && hidden(n, nodes)) return n
    if (n.props.page === page) return n
    const { page: _, ...rest } = n.props
    return { ...n, props: page ? { ...rest, page } : rest }
  })
}
