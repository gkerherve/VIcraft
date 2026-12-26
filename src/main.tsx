import { createRoot } from 'react-dom/client'
import './style.css'
import { splash, starting } from './startLink'
import { probing } from './probeLink'
import { alone, helping } from './toolsLink'

const root = createRoot(document.getElementById('root')!)
const page = new URLSearchParams(location.search)
// A palette's window must not start a program of its own.
if (splash) import('./Start').then(({ Splash }) => root.render(<Splash />))
else if (starting) import('./Start').then(({ Start }) => root.render(<Start />))
else if (page.has('player')) import('./Player').then(({ Player }) => root.render(<Player />))
else if (page.has('project')) import('./ProjectWindow').then(({ ProjectWindow }) => root.render(<ProjectWindow />))
else if (probing) import('./ProbeWindow').then(({ ProbeWindow }) => root.render(<ProbeWindow />))
else if (helping) import('./HelpWindow').then(({ HelpWindow }) => root.render(<HelpWindow />))
else if (alone) import('./PaletteWindow').then(({ PaletteWindow }) => root.render(<PaletteWindow />))
else import('./App').then(({ App }) => root.render(<App />))
