// The shapes a control or an indicator can have on the Front Panel, and the
// looks (as LabVIEW's Modern, Silver, Classic and System) they can wear.
// The palette, the Style menu, the sizes and the pictures all follow this list.
export interface Shape { style: string; title: string; w: number; h: number; /** Offered in the palette, as a control or an indicator. */ as: 'control' | 'indicator'; props?: Record<string, any> }
const s = (style: string, title: string, as: Shape['as'], w: number, h: number, props?: Record<string, any>): Shape => ({ style, title, as, w, h, props })
export const choices = 'Low, Middle, High'

export const numbers: Shape[] = [
  s('numeric', 'Numeric Control', 'control', 120, 64), s('stepper', 'Stepper', 'control', 150, 70),
  s('knob', 'Knob', 'control', 130, 150), s('dial', 'Dial', 'control', 130, 150),
  s('slider', 'Horizontal Slider', 'control', 170, 84), s('vslider', 'Vertical Slider', 'control', 90, 190),
  s('hpointer', 'Horizontal Pointer Slide', 'control', 170, 84), s('vpointer', 'Vertical Pointer Slide', 'control', 90, 190),
  s('hround', 'Horizontal Round Slider', 'control', 170, 84), s('vround', 'Vertical Round Slider', 'control', 90, 190),
  s('hscroll', 'Horizontal Scrollbar', 'control', 190, 74), s('vscroll', 'Vertical Scrollbar', 'control', 90, 190),
  s('ring', 'Text Ring', 'control', 140, 64, { rep: 'i32', items: choices }), s('radio', 'Radio Buttons', 'control', 130, 110, { rep: 'i32', items: choices }),
  s('digital', 'Digital Display', 'indicator', 160, 74), s('gauge', 'Gauge', 'indicator', 130, 150), s('meter', 'Meter', 'indicator', 160, 140),
  s('hprogress', 'Horizontal Progress Bar', 'indicator', 190, 80), s('vprogress', 'Vertical Progress Bar', 'indicator', 90, 190),
  s('hgrad', 'Horizontal Graduated Bar', 'indicator', 190, 94), s('vgrad', 'Vertical Graduated Bar', 'indicator', 90, 190),
  s('tank', 'Tank', 'indicator', 90, 190), s('thermometer', 'Thermometer', 'indicator', 90, 190),
]
export const booleans: Shape[] = [
  s('switch', 'Switch', 'control', 120, 64), s('vswitch', 'Vertical Switch', 'control', 80, 100), s('slide', 'Slide Switch', 'control', 120, 64),
  s('rocker', 'Rocker Switch', 'control', 80, 110), s('toggle', 'Toggle Lever', 'control', 80, 110), s('check', 'Checkbox', 'control', 120, 64),
  s('button', 'Push Button', 'control', 120, 64, { action: 'latch' }), s('lamp', 'Lighted Button', 'control', 120, 74), s('round', 'Round Button', 'control', 90, 100),
  s('stop', 'Stop Button', 'control', 120, 64, { action: 'latch' }),
  s('led', 'Round LED', 'indicator', 90, 80), s('square', 'Square LED', 'indicator', 90, 80), s('plate', 'On/Off Plate', 'indicator', 110, 64),
]
export const texts: Shape[] = [
  s('text', 'String Control', 'control', 200, 64), s('line', 'Single Line Text', 'control', 200, 58), s('password', 'Password', 'control', 200, 58),
  s('combo', 'Combo Box', 'control', 180, 58, { items: 'Red, Green, Blue' }), s('path', 'File Path Control', 'control', 340, 58),
  s('shown', 'String Indicator', 'indicator', 200, 64), s('terminal', 'Terminal Display', 'indicator', 280, 140), s('headline', 'Headline', 'indicator', 240, 70),
]
export const shapesOf = (kind: string): Shape[] | undefined =>
  kind.startsWith('num_') && kind !== 'num_const' ? numbers : kind.startsWith('bool_') && kind !== 'bool_const' ? booleans : kind === 'str_control' || kind === 'str_indicator' ? texts : undefined
export const sizeOf = (kind: string, style: string) => shapesOf(kind)?.find((q) => q.style === style)
export const allShapes = [...numbers, ...booleans, ...texts]

/** Without a scale, so without a range. */
export const plain = new Set(['numeric', 'stepper', 'digital', 'ring', 'radio'])
export const listed = new Set(['ring', 'radio', 'combo'])
export const itemsOf = (p: Record<string, any>): string[] => String(p.items ?? choices).split(',').map((q) => q.trim()).filter(Boolean)

export const skins: [string, string][] = [['', 'kLab'], ['modern', 'Modern (3D grey)'], ['silver', 'Silver'], ['classic', 'Classic'], ['system', 'System'], ['night', 'Night instrument']]
export const tones = ['#1668c7', '#0a8790', '#28a859', '#e0a100', '#e2700a', '#d23b3b', '#cf3595', '#7b41b3', '#5c6773']
