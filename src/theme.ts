// How the whole program looks, the same in all of VIcraft's windows. The colours
// of a theme are in style.css (`:root.t-paper`); without a name of its own a
// colour is the one of the plain light or dark theme.
import { type PlotColours, plotsIn } from './draw'
import { inApp } from './link'
import { paint } from './model'

export interface Theme {
  id: string
  name: string
  dark?: boolean
  /** Light and shadow on everything. */
  deep?: boolean
  /** The look of controls that have none of their own. */
  skin?: string
  plot?: PlotColours
  /** Its own colours of wires and terminals, by type. */
  wires?: Record<string, string>
  /** In the menu. */
  dot: string
}
export const themes: Theme[] = [
  // The first is what a new user sees: grey panel, white diagram, square corners, black graphs, as in LabVIEW.
  { id: 'labview', name: 'LabVIEW', skin: 'modern', dot: 'linear-gradient(135deg, #ffd24a 50%, #b3b3b3 50%)', plot: { back: '#000000', grid: '#3c3c3c', text: '#d6d6d6', strong: '#ffffff', lines: ['#ffffff', '#ff0000', '#00ff00', '#4d7dff', '#ffff00', '#ff00ff', '#00ffff', '#ff8000'] }, wires: { dbl: '#f57a00', i32: '#0000ff', bool: '#008c00', str: '#f000f0', err: '#a89a00' } },
  { id: 'light', name: 'Plain light', dot: '#ffffff' },
  { id: 'dark', name: 'Plain dark', dark: true, dot: '#2b3036' },
  { id: 'light3d', name: '3D light', deep: true, skin: 'solid', dot: 'linear-gradient(145deg, #fff, #9aa4ae)' },
  { id: 'dark3d', name: '3D dark', dark: true, deep: true, skin: 'solid', dot: 'linear-gradient(145deg, #6b757f, #111)' },
  { id: 'night3d', name: '3D night', dark: true, deep: true, skin: 'solid', dot: 'linear-gradient(145deg, #5c86d6, #060b1c)', plot: { back: '#060b18', grid: '#1d2c50', text: '#9db4de', strong: '#e6eeff' } },
  { id: 'grey', name: 'Instrument grey', skin: 'modern', dot: '#b4b8bc' },
  { id: 'paper', name: 'Paper', dot: '#f3e8d0', plot: { back: '#fffaf0', grid: '#e8dcc4', text: '#6b5a41', strong: '#33291a' } },
  { id: 'glass', name: 'Glass', skin: 'pane', dot: 'linear-gradient(135deg, #9fd0ff, #f3b6e6)', plot: { back: '#ffffffb8', grid: '#5b6fa52e', text: '#4b5775', strong: '#1c2440' } },
  { id: 'mono', name: 'Black and white', skin: 'classic', dot: 'linear-gradient(90deg, #000 50%, #fff 50%)', plot: { back: '#ffffff', grid: '#d8d8d8', text: '#000000', strong: '#000000' } },
  { id: 'blueprint', name: 'Blueprint', dark: true, skin: 'drawn', dot: '#1a5a96', plot: { back: '#0c3560', grid: '#2f6296', text: '#b9d8f5', strong: '#ffffff' } },
  { id: 'midnight', name: 'Midnight violet', dark: true, dot: '#7c5cff', plot: { back: '#120f24', grid: '#2d2750', text: '#b3a9dc', strong: '#f1edff' } },
  { id: 'phosphor', name: 'Green screen', dark: true, skin: 'phosphor', dot: '#35ff7a', plot: { back: '#020a05', grid: '#0f3a20', text: '#46d97c', strong: '#a6ffc6' } },
  { id: 'contrast', name: 'High contrast', dark: true, dot: '#ffe100', plot: { back: '#000000', grid: '#5a5a5a', text: '#ffffff', strong: '#ffffff' } },
]
const key = 'klab-look'
export const themeOf = (id: string) => themes.find((t) => t.id === id) ?? themes[0]
export function keptTheme(): string {
  // Before version 37 there were two settings.
  const old = localStorage.getItem('klab-theme') ?? localStorage.getItem('klab-3d')
  const id = localStorage.getItem(key) ?? (old === null ? themes[0].id : `${localStorage.getItem('klab-theme') === 'dark' ? 'dark' : 'light'}${localStorage.getItem('klab-3d') === 'on' ? '3d' : ''}`)
  return themeOf(id).id
}
export const keepTheme = (id: string) => localStorage.setItem(key, id)
export function wear(id: string) {
  const t = themeOf(id), c = document.documentElement.classList
  c.toggle('dark', !!t.dark)
  c.toggle('deep', !!t.deep)
  for (const q of themes) c.toggle(`t-${q.id}`, q === t)
  plotsIn(!!t.dark, t.plot)
  paint(t.wires)
}
/** The title bars, which are the system's. */
export async function bars(id: string) {
  if (inApp) await (await import('@tauri-apps/api/core')).invoke('windows', { what: themeOf(id).dark ? 'dark' : 'light' })
}
wear(keptTheme())
