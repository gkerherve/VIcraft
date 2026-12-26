// The little drawings in the right-click menu. What has none is written out:
// ports, names of curves, and words that no drawing would tell.
import { allShapes } from './faces'
import { Icon } from './icons'
import { Picture, hasPicture, menuPicture } from './pictures'

/** Groups without a colour of their own. */
const groups = new Set(['Structures'])

/** By the entry's name: '@' an icon, '=' a run of colours, else a sign. */
const signs: Record<string, string> = {
  'Create constant': '1.2', 'Create control': '◴', 'Create indicator': '◔', 'Auto-indexing': '[i]', 'Replace with shift register': '▾▴', 'Add shift register': '▾▴', 'Add register (carries a value to the next frames)': '▾▴',
  'Use default if unwired': '∅', 'Remove shift register': '@delete', 'Remove tunnel': '@delete', 'Last value': '■', Indexing: '[ ]', Concatenating: '+', Conditional: '?', 'Add element (one turn further back)': '▾+', 'Remove element': '▾−', 'Replace with tunnels': '■ ■', Probe: '@probe', 'Clean up wire': '@clean', 'Delete wire': '@delete', Breakpoint: '@break',
  'Find on the Front Panel': '@panel', 'Find on the Block Diagram': '@diagram', 'Create sub-VI from selection': '▣+', Duplicate: '@copy', Delete: '@delete', 'Delete with contents': '@delete', 'Open sub-VI': '@open', 'Look inside': '@open', 'What is this?': '@help',
  'Add frame': '▭+', 'Delete this frame': '▭−', 'This frame waits for': '⚡', 'Select all': '@all', 'Clean up the diagram': '@clean', 'Show all of the program': '@fit', 'Snap to grid': '@grid',
  Name: 'Aa', Label: 'Aa', Title: 'Aa', 'X title': 'X', 'Y title': 'Y', 'Text on it': 'Aa', Value: '#', Elements: '[ ]', Carries: '⇢', Style: '◴', 'Mechanical action': '⏎', Representation: 'DBL', 'DBL (real number)': 'DBL', 'I32 (integer)': 'I32',
  'Display format': '0.00', Decimals: '0.00', 'Significant digits': '1.23', 'Scientific (1.23E-4)': 'E-4', 'Engineering (123E-6)': 'E-6', 'SI prefix (123 µ)': 'µ', Hexadecimal: 'xFF', Binary: 'b01', Digits: '.00', Numbers: '0.00', Automatic: 'auto',
  Range: '↔', Minimum: '⤓', Maximum: '⤒', First: '⇤', Last: '⇥', Port: '⇄', Inputs: '#→', Outputs: '→#',
  Numeric: '1.2', Knob: '◴', 'Horizontal slider': '─●', 'Vertical slider': '⌽', Gauge: '◔', Tank: '▥', Thermometer: '🌡', Text: 'abc', 'File path': '…/', Switch: '◐—', 'Push button': '▣', 'Stop button': '■',
  'Type of plot': '▂▅▃', Axes: '∟', 'Straight axes': '∟', 'Polar: X is an angle': '◎', 'Intensity map': '▦', 'Contour lines': '◍', '3D surface': '3D', Waterfall: '≋', Histogram: '▁▆▂', 'Box plot': '⊟', 'Violin plot': '⧫', Columns: '▃▇', 'Horizontal bars': '☰', Radar: '⬠', Pie: '◔', Ring: '◯',
  Line: '╱', Points: '∴', 'Line and points': '⟋•', 'Smooth line': '∿', Stairs: '▟', Area: '◢', 'Filled to the next curve': '▰', Bars: '▂▅', Stems: '⫯⫯',
  Curves: '∿', Groups: '▃▇', Look: '╱', 'Line width': '≡', 'Line style': '┄', Solid: '──', Dashed: '╌╌', Dotted: '┈┈', 'Dash and dot': '─·', Point: '●', 'Point size': '⬤', '● Circle': '●', '■ Square': '■', '◆ Diamond': '◆', '▲ Triangle': '▲', '○ Ring': '○', '✕ Cross': '✕', '+ Plus': '+',
  'On an axis at the right': '⊣', Hidden: '@hidden', 'Names, comma between': 'a,b', Bins: '▁▆▂', 'Show the statistics': 'x̄ σ', 'Draw the normal curve': '∩', 'Values on the bars': '1▇', 'Stack the bars': '▙', 'Angles in radians': 'π', Colours: '=viridis', 'Colour range': '↔', 'Contour lines too': '◍', 'Smooth between the cells': '░', 'Colour scale': '▐',
  Viridis: '=viridis', Blue: '=blue', Heat: '=heat', Grey: '=grey', 'Blue – red, about zero': '=split',
  'X axis': 'X', 'Y axis': 'Y', 'Right axis': '⊣', Autoscale: '⤢', Logarithmic: 'log', Reversed: '⇄', 'Grid lines': '@grid', 'Count the columns': '123', 'Own range': '↕', 'History (samples)': '⏱',
  Legend: '•—', 'Above the graph': '⬒', 'Inside, top right': '◳', 'Inside, top left': '◰', 'Inside, bottom right': '◲', 'Inside, bottom left': '◱', None: '∅', 'Colours and text': '◐', Theme: '◐', Dark: '●', Light: '○', Background: '▭', Grid: '@grid', 'Text size': 'A↕', 'Values under the pointer': '⌖',
  Shape: '∩', Gaussian: '∩', Lorentzian: '⋀', 'Pseudo-Voigt': '⋂', Constant: '─', 'Straight line': '╱', Shirley: 'ʃ',
}
const runs: Record<string, string> = { viridis: '#440154,#21918c,#fde725', blue: '#eaf3fc,#257de0,#0b2a4d', heat: '#000,#c0281b,#ffb000,#fff', grey: '#000,#fff', split: '#2166ac,#f7f7f7,#b2182b' }

/** The sign of what is chosen now tells more than that of the setting. */
export const signOf = (i: { text: string; note?: string; sign?: string }) => i.sign ?? ((i.note && i.note !== 'Automatic' && i.note !== 'None' && signs[i.note]) || signs[i.text] || (allShapes.some((q) => q.title === i.text) ? '◴' : undefined))
export function Sign({ sign, colour, text = '', note = '' }: { sign: string; colour?: string; /** The menu's words, for those that have a picture. */ text?: string; note?: string }) {
  const picture = hasPicture(text) && (colour !== undefined || groups.has(text)) ? text : menuPicture(note) ?? menuPicture(text)
  if (picture) return <i className="sign"><Picture kind={picture} size={26} /></i>
  if (sign[0] === '@') return <i className="sign"><Icon name={sign.slice(1)} /></i>
  if (sign[0] === '=' && runs[sign.slice(1)]) return <i className="sign"><s style={{ background: `linear-gradient(90deg,${runs[sign.slice(1)]})` }} /></i>
  return <i className={`sign ${[...sign].length === 1 ? 'one' : ''}`} style={{ color: colour }}>{sign}</i>
}
