// A picture of this window, where the system gives none: the page is drawn
// from a copy of itself with its styles.
export async function snapshot(): Promise<string> {
  const w = innerWidth, h = innerHeight, copy = document.documentElement.cloneNode(true) as HTMLElement
  const css = [...document.styleSheets].map((s) => { try { return [...s.cssRules].map((r) => r.cssText).join('\n') } catch { return '' } }).join('\n')
  copy.querySelectorAll('script, link, style').forEach((e) => e.remove())
  const [a, b] = [document, copy].map((d) => [...d.querySelectorAll('canvas, input, textarea, select')])
  a.forEach((e, k) => {
    if (e instanceof HTMLCanvasElement) {
      const i = document.createElement('img')
      i.src = e.toDataURL()
      i.setAttribute('style', `${e.getAttribute('style') ?? ''};width:${e.clientWidth}px;height:${e.clientHeight}px`)
      i.className = e.className
      b[k].replaceWith(i)
    } else if (e instanceof HTMLInputElement) b[k].setAttribute('value', e.value)
    else if (e instanceof HTMLTextAreaElement) b[k].textContent = e.value
  })
  const style = document.createElement('style')
  style.textContent = css
  copy.querySelector('head')!.append(style)
  copy.style.cssText += `;width:${w}px;height:${h}px`
  const xml = new XMLSerializer().serializeToString(copy)
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><foreignObject width="100%" height="100%">${xml}</foreignObject></svg>`
  const img = new Image()
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
  await img.decode()
  const c = Object.assign(document.createElement('canvas'), { width: w, height: h })
  c.getContext('2d')!.drawImage(img, 0, 0)
  return c.toDataURL('image/png').split(',')[1]
}
