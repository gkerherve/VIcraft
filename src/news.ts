// What's New, newest first. Each version that changes something for the user adds an entry.
export interface News { version: number; title: string; points: string[] }
export const news: News[] = [
  { version: 40, title: 'See where a double-click takes you', points: ['Double-click a control: its terminal flashes in the other window, and the other way round.'] },
  { version: 39, title: 'A 3D theme for the night', points: ['3D night: deep blue, with raised controls and lights that glow. Choose it with the theme button at the bottom right.'] },
  { version: 38, title: 'kLab is now VIcraft', points: ['Same program, new name. Programs are saved as .vicraft files; your .klab files open as before.'] },
  { version: 37, title: 'Twelve themes', points: ['New: Instrument grey, Paper, Glass, Black and white, Blueprint, Midnight violet, Green screen and High contrast.', 'Choose one with the theme button at the bottom right. Plots follow it, unless they have colours of their own.'] },
  { version: 36, title: 'A 3D theme', points: ['3D light and 3D dark, in the theme button at the bottom right: raised blocks, round wires, real knobs and buttons.', '3D is also a look of its own for single controls, beside Modern, Silver, Classic, System and Night instrument.', 'The themes you had are as they were.'] },
  { version: 35, title: 'A start-up image and Getting Started', points: ['VIcraft opens with Getting Started: a new program, your recent programs, all the examples and what is new.', 'Getting Started comes back at any time from the Help menu.'] },
  { version: 34, title: 'Many more tools for the front panel', points: ['Paths, lists and tables, time and colour, and decorations have groups of their own.', 'Every control comes in five looks: Modern, Silver, Classic, System and Night instrument.', 'The right-click palette is four across.'] },
  { version: 33, title: 'Opens LabVIEW VIs', points: ['File ▸ Open takes .vi files, with their sub-VIs, and lists what did not come over.'] },
  { version: 32, title: 'An AI can work in VIcraft', points: ['Window ▸ Connect an AI lets an assistant build and run programs with you.', 'The lessons under “Show me how” move the pointer by themselves.'] },
  { version: 31, title: '43 more examples', points: ['Maths, simulations, signals, electronics, texts, games and Arduino.', 'Blocks for the date and the time.'] },
  { version: 30, title: 'Thirteen stop buttons and 54 more shapes', points: ['More switches, lamps, knobs, gauges, choices and texts, with five galleries.'] },
  { version: 28, title: 'Loop tunnels', points: ['Drag a tunnel along the border of its loop.', 'Tunnels can join arrays or take a value only on a condition.', 'Search in the right-click menu.'] },
  { version: 27, title: 'Examples about data', points: ['14 more examples, with their data.'] },
  { version: 26, title: 'Looks and colours', points: ['44 shapes of controls and indicators, six looks and your own colours.'] },
  { version: 22, title: 'Floating palettes', points: ['Functions and Controls are windows of their own.', 'A dark theme.'] },
  { version: 16, title: 'Peak Fit', points: ['Finds and fits the peaks of a spectrum.'] },
  { version: 15, title: 'Many plot types', points: ['Bars, error bars, polar, maps, contours, 3D surface, histogram, box, violin and more.'] },
  { version: 14, title: 'Event structure', points: ['A program can wait for a click or a changed value.'] },
  { version: 11, title: 'Sub-VIs', points: ['Make a block of your own from a selection or a saved program.'] },
  { version: 1, title: 'The first version', points: ['Front panel and block diagram, loops, charts, serial devices and Arduino.'] },
]
