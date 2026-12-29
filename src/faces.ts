// The shapes a control or an indicator can have on the Front Panel, and the
// looks (as LabVIEW's Modern, Silver, Classic and System) they can wear.
// The palette, the Style menu, the sizes and the pictures all follow this list.
export interface Shape { style: string; title: string; w: number; h: number; /** Offered in the palette, as a control or an indicator. */ as: 'control' | 'indicator'; /** Its group in the palette and the Style menu. */ group: string; props?: Record<string, any> }
const under = (name: string, ...list: Shape[]) => list.map((q) => ({ ...q, group: name }))
const s = (style: string, title: string, as: Shape['as'], w: number, h: number, props?: Record<string, any>): Shape => ({ style, title, as, w, h, props, group: '' })
export const choices = 'Low, Middle, High'

export const numbers: Shape[] = [
  ...under('Numeric controls',
    s('numeric', 'Numeric Control', 'control', 120, 64), s('stepper', 'Stepper', 'control', 150, 70), s('wheel', 'Thumbwheel', 'control', 90, 180)),
  ...under('Knobs and sliders',
    s('knob', 'Knob', 'control', 130, 150), s('dial', 'Dial', 'control', 130, 150), s('pot', 'Pointer Knob', 'control', 130, 150), s('ringknob', 'Ring of Lights Knob', 'control', 130, 150), s('bigdial', 'Ring Slider', 'control', 130, 150),
    s('slider', 'Horizontal Slider', 'control', 170, 84), s('vslider', 'Vertical Slider', 'control', 90, 190),
    s('hpointer', 'Horizontal Pointer Slide', 'control', 170, 84), s('vpointer', 'Vertical Pointer Slide', 'control', 90, 190),
    s('hround', 'Horizontal Round Slider', 'control', 170, 84), s('vround', 'Vertical Round Slider', 'control', 90, 190),
    s('hscroll', 'Horizontal Scrollbar', 'control', 190, 74), s('vscroll', 'Vertical Scrollbar', 'control', 90, 190),
    s('fader', 'Mixer Fader', 'control', 90, 210), s('wedge', 'Volume Wedge', 'control', 180, 120), s('blocks', 'Block Slider', 'control', 200, 100), s('stars', 'Star Rating', 'control', 180, 90, { min: 0, max: 5, rep: 'i32' })),
  ...under('Choices',
    s('ring', 'Text Ring', 'control', 140, 64, { rep: 'i32', items: choices }), s('radio', 'Radio Buttons', 'control', 130, 110, { rep: 'i32', items: choices }),
    s('tabs', 'Tab Selector', 'control', 220, 64, { rep: 'i32', items: choices }), s('pages', 'Tab Control', 'control', 420, 300, { rep: 'i32', items: 'Page 1, Page 2' }), s('enum', 'Enum Control', 'control', 170, 64, { rep: 'i32', items: choices }), s('selector', 'Rotary Selector', 'control', 170, 150, { rep: 'i32', items: choices })),
  ...under('Lists and tables', s('listbox', 'List Box', 'control', 150, 120, { rep: 'i32', items: choices })),
  // Seconds since 1904, as LabVIEW's time stamps.
  ...under('Time and colour',
    s('stamp', 'Time Stamp Control', 'control', 220, 64), s('colour', 'Colour Box', 'control', 90, 80, { rep: 'i32', value: 0x1668c7 }),
    s('stamped', 'Time Stamp Indicator', 'indicator', 200, 64), s('hands', 'Clock', 'indicator', 130, 150), s('swatch', 'Colour Indicator', 'indicator', 90, 80, { rep: 'i32' })),
  ...under('Gauges and bars',
    s('digital', 'Digital Display', 'indicator', 160, 74), s('seven', 'Seven-Segment Display', 'indicator', 190, 90), s('gauge', 'Gauge', 'indicator', 130, 150), s('meter', 'Meter', 'indicator', 160, 140),
    s('zones', 'Meter with Zones', 'indicator', 160, 150), s('ringgauge', 'Ring Gauge', 'indicator', 130, 140), s('pie', 'Pie Gauge', 'indicator', 120, 140), s('compass', 'Compass', 'indicator', 130, 170, { min: 0, max: 360 }),
    s('hprogress', 'Horizontal Progress Bar', 'indicator', 190, 80), s('vprogress', 'Vertical Progress Bar', 'indicator', 90, 190),
    s('hgrad', 'Horizontal Graduated Bar', 'indicator', 190, 94), s('vgrad', 'Vertical Graduated Bar', 'indicator', 90, 190),
    s('hleds', 'Horizontal LED Bar', 'indicator', 210, 110), s('vleds', 'Vertical LED Bar', 'indicator', 100, 220),
    s('battery', 'Battery', 'indicator', 140, 100), s('signal', 'Signal Bars', 'indicator', 120, 130),
    s('tank', 'Tank', 'indicator', 90, 190), s('silo', 'Silo', 'indicator', 110, 190), s('flask', 'Flask', 'indicator', 110, 190), s('thermometer', 'Thermometer', 'indicator', 90, 190)),
]
export const booleans: Shape[] = [
  ...under('Stop buttons',
    s('stop', 'Stop Button', 'control', 120, 64, { action: 'latch' }), s('stop_round', 'Round Stop Button', 'control', 90, 110, { action: 'latch' }), s('stop_sign', 'Stop Sign', 'control', 90, 110, { action: 'latch' }),
    s('stop_emergency', 'Emergency Stop', 'control', 120, 140, { action: 'latch' }), s('stop_mushroom', 'Mushroom Stop', 'control', 110, 120, { action: 'latch' }), s('stop_lighted', 'Lighted Stop Button', 'control', 110, 104, { action: 'latch' }),
    s('stop_key', 'Stop Key', 'control', 80, 90, { action: 'latch' }), s('stop_pill', 'Rounded Stop Button', 'control', 130, 70, { action: 'latch' }), s('stop_line', 'Outlined Stop Button', 'control', 130, 74, { action: 'latch' }),
    s('stop_hazard', 'Striped Stop Button', 'control', 150, 96, { action: 'latch' }), s('stop_cross', 'Cancel Button', 'control', 80, 100, { action: 'latch' }), s('stop_hand', 'Stop Hand', 'control', 90, 110, { action: 'latch' }),
    s('stop_start', 'Start/Stop Button', 'control', 140, 80)),
  ...under('Boolean controls',
    s('switch', 'Switch', 'control', 120, 64), s('vswitch', 'Vertical Switch', 'control', 80, 100), s('slide', 'Slide Switch', 'control', 120, 64),
    s('rocker', 'Rocker Switch', 'control', 80, 110), s('toggle', 'Toggle Lever', 'control', 80, 110), s('check', 'Checkbox', 'control', 120, 64),
    s('button', 'Push Button', 'control', 120, 64, { action: 'latch' }), s('lamp', 'Lighted Button', 'control', 120, 74), s('round', 'Round Button', 'control', 90, 100),
    s('start', 'Start Button', 'control', 90, 110, { action: 'latch' }), s('power', 'Power Button', 'control', 90, 110), s('arrow', 'Arrow Button', 'control', 100, 96, { action: 'latch' }), s('touch', 'Touch Key', 'control', 100, 104),
    s('segment', 'Off/On Selector', 'control', 140, 74), s('key', 'Key Switch', 'control', 100, 124), s('rotary', 'Rotary Switch', 'control', 100, 124), s('breaker', 'Circuit Breaker', 'control', 80, 130),
    s('dip', 'DIP Switch', 'control', 110, 90), s('wall', 'Wall Switch', 'control', 90, 130), s('lever', 'Lever Switch', 'control', 100, 130)),
  ...under('Lamps and signs',
    s('led', 'Round LED', 'indicator', 90, 80), s('square', 'Square LED', 'indicator', 90, 80), s('diamond', 'Diamond LED', 'indicator', 80, 90), s('bar_led', 'Long LED', 'indicator', 130, 64), s('arrow_led', 'Arrow Light', 'indicator', 90, 90),
    s('plate', 'On/Off Plate', 'indicator', 110, 64), s('jewel', 'Panel Lamp', 'indicator', 80, 96), s('bulb', 'Light Bulb', 'indicator', 90, 124), s('beacon', 'Beacon', 'indicator', 100, 114),
    s('tick', 'Tick or Cross', 'indicator', 80, 96), s('verdict', 'Pass/Fail Plate', 'indicator', 120, 74), s('warning', 'Warning Sign', 'indicator', 100, 106), s('traffic', 'Traffic Light', 'indicator', 80, 140),
    s('valve', 'Valve', 'indicator', 110, 110), s('pump', 'Pump', 'indicator', 100, 116), s('fan', 'Fan', 'indicator', 100, 116), s('heater', 'Heater', 'indicator', 110, 110)),
]
export const texts: Shape[] = [...under('String controls',
  s('text', 'String Control', 'control', 200, 64), s('line', 'Single Line Text', 'control', 200, 58), s('password', 'Password', 'control', 200, 58), s('search', 'Search Field', 'control', 200, 58),
  s('code', 'Code Box', 'control', 260, 130), s('note', 'Sticky Note', 'control', 170, 140),
  s('port', 'Serial Port Name', 'control', 220, 58), s('combo', 'Combo Box', 'control', 180, 58, { items: 'Red, Green, Blue' }),
  s('shown', 'String Indicator', 'indicator', 200, 64), s('terminal', 'Terminal Display', 'indicator', 280, 140), s('headline', 'Headline', 'indicator', 240, 70),
  s('lcd', 'LCD Display', 'indicator', 240, 84), s('banner', 'Banner', 'indicator', 280, 66), s('badge', 'Badge', 'indicator', 140, 58), s('bubble', 'Speech Bubble', 'indicator', 220, 90), s('paper', 'Paper Printout', 'indicator', 220, 160)),
  ...under('Paths', s('path', 'File Path Control', 'control', 340, 58), s('folder', 'Folder Path Control', 'control', 340, 58), s('pathshown', 'Path Indicator', 'indicator', 300, 58))]
/** An array as an indicator. */
export const lists: Shape[] = [
  ...under('Array controls', s('shown', 'Array Indicator', 'indicator', 130, 170)),
  ...under('Lists and tables', s('table', 'Table', 'indicator', 280, 170), s('lights', 'Row of LEDs', 'indicator', 240, 70), s('columns', 'Array as Bars', 'indicator', 240, 130), s('lines', 'Text List', 'indicator', 200, 150))]
/** On the front panel only: nothing on the diagram, nothing when it runs. */
export const decorations: Shape[] = under('Decorations',
  s('words', 'Free Label', 'indicator', 160, 34, { text: 'Text' }), s('title', 'Heading', 'indicator', 280, 48, { text: 'Heading' }),
  s('frame', 'Group Box', 'indicator', 280, 180, { text: 'Group' }), s('flat', 'Flat Box', 'indicator', 240, 160), s('raised', 'Raised Box', 'indicator', 240, 160), s('sunken', 'Recessed Box', 'indicator', 240, 160),
  s('rounded', 'Rounded Box', 'indicator', 240, 160), s('oval', 'Circle', 'indicator', 140, 140),
  s('across', 'Horizontal Line', 'indicator', 260, 12), s('down', 'Vertical Line', 'indicator', 12, 200),
  s('right', 'Arrow Right', 'indicator', 120, 30), s('left', 'Arrow Left', 'indicator', 120, 30), s('up', 'Arrow Up', 'indicator', 30, 120), s('under', 'Arrow Down', 'indicator', 30, 120))
export const shapesOf = (kind: string): Shape[] | undefined =>
  kind.startsWith('num_') && kind !== 'num_const' ? numbers : kind.startsWith('bool_') && kind !== 'bool_const' ? booleans : kind === 'str_control' || kind === 'str_indicator' ? texts : kind === 'array_indicator' ? lists : kind === 'decor' ? decorations : undefined
export const sizeOf = (kind: string, style: string) => shapesOf(kind)?.find((q) => q.style === style)
export const allShapes = [...numbers, ...booleans, ...texts, ...lists, ...decorations]

/** Without a scale, so without a range. */
export const plain = new Set(['numeric', 'stepper', 'digital', 'seven', 'ring', 'radio', 'tabs', 'pages', 'listbox', 'selector', 'enum', 'stamp', 'stamped', 'hands', 'colour', 'swatch'])
/** How the tabs of a Tab Control are drawn; none chosen: LabVIEW's in the LabVIEW theme, else the strip. */
export const tabLooks: [string, string][] = [['', 'Automatic'], ['strip', 'Strip'], ['labview', 'LabVIEW'], ['folder', 'Folders'], ['line', 'Underlined'], ['pills', 'Pills'], ['left', 'Down the left side'], ['bottom', 'Along the bottom']]
export const listed = new Set(['ring', 'enum', 'radio', 'tabs', 'pages', 'listbox', 'selector', 'combo'])
export const itemsOf = (p: Record<string, any>): string[] => String(p.items ?? choices).split(',').map((q) => q.trim()).filter(Boolean)

export const skins: [string, string][] = [['', 'VIcraft'], ['modern', 'Modern (3D grey)'], ['solid', '3D'], ['silver', 'Silver'], ['classic', 'Classic'], ['system', 'System'], ['night', 'Night instrument']]
export const tones = ['#1668c7', '#0a8790', '#28a859', '#e0a100', '#e2700a', '#d23b3b', '#cf3595', '#7b41b3', '#5c6773']
/** The palette has all controls once more for each look, as LabVIEW has. */
export const styled = ['Numeric controls', 'Knobs and sliders', 'Choices', 'Gauges and bars', 'Time and colour', 'Stop buttons', 'Boolean controls', 'Lamps and signs', 'String controls', 'Paths', 'Array controls', 'Lists and tables', 'Graph controls']
export const lookName = (skin: string) => skins.find((q) => q[0] === skin)![1].split(' (')[0]
/** "Knob (Silver)" is a Knob that wears Silver. */
export const undress = (title: string): [title: string, skin: string | undefined] => {
  const m = title.match(/^(.*) \((.+)\)$/), skin = m && skins.find((q) => q[0] && lookName(q[0]) === m[2])
  return skin ? [m[1], skin[0]] : [title, undefined]
}
