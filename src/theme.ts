// Light or dark, flat or 3D, the same in all of kLab's windows.
import { plotsIn } from './draw'
import { inApp } from './link'

const key = 'klab-theme', deepKey = 'klab-3d'
export const keptDark = () => localStorage.getItem(key) === 'dark'
export const keptDeep = () => localStorage.getItem(deepKey) === 'on'
export function wear(dark: boolean, deep = keptDeep()) {
  document.documentElement.classList.toggle('deep', deep)
  document.documentElement.classList.toggle('dark', dark)
  plotsIn(dark)
}
export function keepTheme(dark: boolean, deep: boolean) {
  localStorage.setItem(deepKey, deep ? 'on' : 'off')
  localStorage.setItem(key, dark ? 'dark' : 'light')
}
/** The title bars, which are the system's. */
export async function bars(dark: boolean) {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('windows', { what: dark ? 'dark' : 'light' })
}
wear(keptDark(), keptDeep())
