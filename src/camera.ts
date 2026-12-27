// The live camera. The engine says in each snapshot which one the program wants;
// a window opens it, as a web page does, and sends picture after picture.
import { call } from './api'
import { chosen, filling, rgb } from './images'
import { playing, role } from './link'

export interface Wanted { id: number; name: string; w: number; h: number; held: boolean }
type Source = { names: string[]; /** The next picture, drawn to this size. */ next: (g: CanvasRenderingContext2D, w: number, h: number) => Promise<void>; end: () => void }
export const pretend = 'Pretend camera'
const page = crypto.randomUUID?.() ?? String(Math.random())
let busy = 0, since = { id: 0, at: 0 }

/** Called with each snapshot. The front panel's window takes the camera; the
 *  diagram's only when no other has done so for a second. */
export function look(c: Wanted | undefined) {
  if (!c || c.held || busy === c.id) return
  if (since.id !== c.id) since = { id: c.id, at: performance.now() }
  if (role === 'diagram' && !playing && performance.now() - since.at < 1000) return
  busy = c.id
  hold(c).catch(() => {}).finally(() => { if (busy === c.id) busy = 0 })
}
async function hold(c: Wanted) {
  const tell = (more: object) => call<boolean>('camera', { page, id: c.id, ...more })
  if (!(await tell({ asking: true }))) return
  // Asking the user may take its time: meanwhile the program hears that it goes on.
  const beat = setInterval(() => void tell({ asking: true }).catch(() => {}), 500)
  let from: Source
  try {
    from = await (c.name.toLowerCase() === pretend.toLowerCase() ? made() : real(c))
  } catch (e) {
    clearInterval(beat)
    return void (await tell({ fault: why(e) }))
  }
  clearInterval(beat)
  try {
    const canvas = Object.assign(document.createElement('canvas'), { width: c.w, height: c.h }), g = canvas.getContext('2d', { willReadFrequently: true })!
    let names: string[] | undefined = from.names
    for (;;) {
      await from.next(g, c.w, c.h)
      if (!(await tell({ w: c.w, h: c.h, names, px: await base64(rgb(g.getImageData(0, 0, c.w, c.h).data)) }))) return
      names = undefined
    }
  } catch (e) {
    await tell({ fault: why(e) })
  } finally {
    from.end()
  }
}

export function base64(b: Uint8Array): Promise<string> {
  return new Promise((done, fail) => {
    const r = new FileReader()
    r.onload = () => done((r.result as string).slice((r.result as string).indexOf(',') + 1))
    r.onerror = () => fail(r.error)
    r.readAsDataURL(new Blob([b as Uint8Array<ArrayBuffer>]))
  })
}
async function real(c: Wanted): Promise<Source> {
  const m = navigator.mediaDevices
  if (!m?.getUserMedia) throw new Error('This system gives VIcraft no camera.')
  const size = { width: { ideal: c.w }, height: { ideal: c.h } }
  const cameras = async () => (await m.enumerateDevices()).filter((d) => d.kind === 'videoinput')
  // Names are only told once a camera may be used.
  let known = c.name ? await cameras() : []
  let stream = await m.getUserMedia({ audio: false, video: { ...size, deviceId: chosen(c.name || ' ', known)?.deviceId } })
  const stop = () => stream.getTracks().forEach((t) => t.stop())
  try {
    known = await cameras()
    if (c.name) {
      const d = chosen(c.name, known)
      if (!d) throw new Error(`There is no camera “${c.name}”. ${known.length ? `There is: ${known.map((q) => q.label).join(', ')}.` : ''}`)
      if (stream.getVideoTracks()[0].getSettings().deviceId !== d.deviceId) {
        stop()
        stream = await m.getUserMedia({ audio: false, video: { ...size, deviceId: { exact: d.deviceId } } })
      }
    }
    const v = document.createElement('video')
    v.muted = v.playsInline = true
    v.srcObject = stream
    await v.play()
    // The first pictures are dark, until the camera has got used to the light.
    await new Promise((f) => setTimeout(f, 400))
    let last = -1
    return {
      names: known.map((d) => d.label), end: () => { stop(); v.srcObject = null },
      next: async (g, w, h) => {
        for (let k = 0; v.currentTime === last || !v.videoWidth; k++) {
          if (stream.getVideoTracks()[0].readyState === 'ended') throw new Error('The camera was unplugged or taken away.')
          if (k > 1000) throw new Error('The camera gives no pictures any more.')
          await new Promise((f) => setTimeout(f, 5))
        }
        last = v.currentTime
        const q = filling(v.videoWidth, v.videoHeight, w, h)
        g.drawImage(v, q.x, q.y, q.w, q.h, 0, 0, w, h)
      },
    }
  } catch (e) {
    stop()
    throw e
  }
}

/** Made-up pictures, about 30 a second. */
async function made(): Promise<Source> {
  const begin = performance.now()
  let due = begin
  return {
    names: [pretend], end: () => {},
    next: async (g, w, h) => {
      due = Math.max(due + 33, performance.now())
      await new Promise((f) => setTimeout(f, Math.max(0, due - performance.now())))
      const t = (performance.now() - begin) / 1000, k = h / 480
      const sky = g.createLinearGradient(0, 0, w, h)
      sky.addColorStop(0, '#dfe7ee'); sky.addColorStop(1, '#a9b8c4')
      g.fillStyle = sky; g.fillRect(0, 0, w, h)
      g.fillStyle = '#2a6b3a'; g.fillRect(40 * k, h - 110 * k, 150 * k, 70 * k)
      g.fillStyle = '#d23b30'; g.beginPath(); g.arc(w / 2 + Math.sin(t * 0.8) * w * 0.32, h / 2 + Math.cos(t * 0.6) * h * 0.24, 34 * k, 0, 7); g.fill()
      g.fillStyle = '#1b232b'; g.font = `bold ${44 * k}px system-ui, sans-serif`
      g.fillText('VIcraft', 36 * k, 70 * k)
      g.font = `${26 * k}px ui-monospace, monospace`
      g.fillText(`${t.toFixed(1)} s`, w - 150 * k, h - 30 * k)
    },
  }
}

function why(e: unknown): string {
  const name = (e as { name?: string })?.name
  if (name === 'NotAllowedError' || name === 'SecurityError') return 'VIcraft may not use the camera. Allow it in the settings of your system (on a Mac: System Settings ▸ Privacy & Security ▸ Camera), then start VIcraft again.'
  if (name === 'NotFoundError' || name === 'OverconstrainedError') return 'No camera was found.'
  if (name === 'NotReadableError' || name === 'AbortError') return 'The camera did not start. Another program may be using it.'
  return e instanceof Error ? e.message : String(e)
}
