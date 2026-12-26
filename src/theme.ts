// Light or dark, the same in all of kLab's windows.
import { plotsIn } from './draw'
import { inApp } from './link'

const key = 'klab-theme'
export const keptDark = () => localStorage.getItem(key) === 'dark'
export function wear(dark: boolean) {
  document.documentElement.classList.toggle('dark', dark)
  plotsIn(dark)
}
export async function keepDark(dark: boolean) {
  localStorage.setItem(key, dark ? 'dark' : 'light')
}
/** The title bars, which are the system's. */
export async function bars(dark: boolean) {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('windows', { what: dark ? 'dark' : 'light' })
}
wear(keptDark())
