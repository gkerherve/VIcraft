import { createRoot } from 'react-dom/client'
import './style.css'
import { splash, starting } from './startLink'
import { alone, helping } from './toolsLink'

const root = createRoot(document.getElementById('root')!)
// A palette's window must not start a program of its own.
if (splash) import('./Start').then(({ Splash }) => root.render(<Splash />))
else if (starting) import('./Start').then(({ Start }) => root.render(<Start />))
else if (helping) import('./HelpWindow').then(({ HelpWindow }) => root.render(<HelpWindow />))
else if (alone) import('./PaletteWindow').then(({ PaletteWindow }) => root.render(<PaletteWindow />))
else import('./App').then(({ App }) => root.render(<App />))
