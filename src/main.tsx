import { createRoot } from 'react-dom/client'
import './style.css'
import { alone } from './toolsLink'

const root = createRoot(document.getElementById('root')!)
// A palette's window must not start a program of its own.
if (alone) import('./PaletteWindow').then(({ PaletteWindow }) => root.render(<PaletteWindow />))
else import('./App').then(({ App }) => root.render(<App />))
