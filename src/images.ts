// Pictures as the engine sends them, and where their pixels are on the screen.

/** Where the picture's upper left corner is, and how large a pixel. */
export interface View { x: number; y: number; k: number }
export interface Sent { id: number; w?: number; h?: number; sw?: number; sh?: number; n?: number; lo?: number; hi?: number; px?: string }

/** All of it, as large as it goes, in the middle. */
export function fitted(w: number, h: number, W: number, H: number): View {
  const k = Math.max(1e-4, Math.min(W / w, H / h))
  return { k, x: (W - w * k) / 2, y: (H - h * k) / 2 }
}
export const toPicture = (v: View, p: { x: number; y: number }) => ({ x: (p.x - v.x) / v.k, y: (p.y - v.y) / v.k })
/** Whole pixels: x, y, width, height, inside the picture. */
export function regionOf(a: { x: number; y: number }, b: { x: number; y: number }, w: number, h: number): number[] {
  const at = (v: number, most: number) => Math.max(0, Math.min(most, Math.round(v)))
  const x = at(Math.min(a.x, b.x), w), y = at(Math.min(a.y, b.y), h)
  return [x, y, at(Math.max(a.x, b.x), w) - x, at(Math.max(a.y, b.y), h) - y]
}
/** Base 64, one or three bytes a pixel, to the four of a canvas. */
export function unpack(px: string, w: number, h: number, n: number): Uint8ClampedArray {
  const s = atob(px), d = new Uint8ClampedArray(w * h * 4)
  for (let k = 0; k < w * h; k++) {
    for (let c = 0; c < 3; c++) d[k * 4 + c] = s.charCodeAt(k * n + (n === 3 ? c : 0))
    d[k * 4 + 3] = 255
  }
  return d
}
const isSent = (v: any): v is Sent => !!v && typeof v === 'object' && !Array.isArray(v) && 'id' in v
/** Which pictures are here already, so that they are not sent again. */
export function have(values: Record<string, any>, not?: Set<string>) {
  return Object.fromEntries(Object.entries(values).filter(([k, v]) => !not?.has(k) && isSent(v) && v.px).map(([k, v]) => [k, v.id]))
}
/** The new values, with the pictures that have not changed. */
export function kept(old: Record<string, any>, now: Record<string, any>) {
  for (const [k, v] of Object.entries(now)) if (isSent(v) && !v.px && old[k]?.id === v.id) now[k] = old[k]
  return now
}

// For the live camera.
/** Without the fourth byte of each pixel. */
export function rgb(d: Uint8ClampedArray) {
  const out = new Uint8Array((d.length / 4) * 3)
  for (let i = 0, o = 0; i < d.length; i += 4) { out[o++] = d[i]; out[o++] = d[i + 1]; out[o++] = d[i + 2] }
  return out
}
/** The part of a picture of `a` × `b` that fills `w` × `h` without being squeezed. */
export function filling(a: number, b: number, w: number, h: number) {
  const k = Math.max(w / a, h / b)
  return { x: (a - w / k) / 2, y: (b - h / k) / 2, w: w / k, h: h / k }
}
/** The camera whose name has `name` in it. */
export function chosen(name: string, all: { label: string; deviceId: string }[]) {
  const q = name.trim().toLowerCase()
  return all.find((d) => d.label.toLowerCase() === q) ?? all.find((d) => d.label.toLowerCase().includes(q))
}
