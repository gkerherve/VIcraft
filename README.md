# VIcraft

Programs drawn as wires, with a front panel. While and For loops, shift registers, case structures, sub-VIs (blocks of your own), live charts, serial ports and Arduino.

**Arduino:** choose Operate › Get the Arduino Sketch, upload it once with the Arduino IDE, close its Serial Monitor, then choose the board's port in VIcraft's Open node. "Simulated" works without a board.

**Projects:** File › New Project keeps programs, data and the applications to build together in one tree (a `.vicraftproj` file).

**Applications:** File › Build Application makes a copy of VIcraft with your program inside. It runs without VIcraft, shows the front panel only and keeps its theme. It is made for the kind of computer it is built on.

**LabVIEW files:** VIcraft reads many `.vi` files and says what it had to leave out. It can also save a copy as a `.vi`; those copies have not been tried in LabVIEW yet.

## Trying it

It is young, and not yet tried with a real board or instrument, only with the simulated one. The Windows installer is made by GitHub Actions (Windows installer › the last run › Artifacts); it is not signed, so Windows warns about it.

To build it: Node.js and Rust, then

    npm install --legacy-peer-deps
    npx tauri build

`cargo test`, `npx tsc --noEmit` and `npx vitest run` test it.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). VIcraft is an independent project. It is not made, checked or supported by National Instruments; LabVIEW is a trademark of its owner.
