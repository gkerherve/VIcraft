// A file dragged from the Finder or the Explorer onto a window opens there.
import { inApp } from './link'

export async function onDrop(open: (path: string) => void) {
  if (!inApp) return
  const { getCurrentWebview } = await import('@tauri-apps/api/webview')
  await getCurrentWebview().onDragDropEvent((e) => { if (e.payload.type === 'drop' && e.payload.paths[0]) open(e.payload.paths[0]) })
}
