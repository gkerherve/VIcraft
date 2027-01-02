# VIcraft

Programs drawn as wires, with a front panel. While and For loops, shift registers, case structures, sub-VIs (blocks of your own), live charts, serial ports and Arduino.

**Arduino:** choose Operate › Get the Arduino Sketch, upload it once with the Arduino IDE, close its Serial Monitor, then choose the board's port in VIcraft's Open node. "Simulated" works without a board.

**Raspberry Pi:** on a Pi (64-bit Raspberry Pi OS, the `arm64.deb`), choose "Raspberry Pi" in the Pi Open block to use its own pins, I²C, SPI and 1-Wire (switch the last three on in `raspi-config`). "Simulated Pi" works on any computer. See the 23 examples named "Raspberry Pi: …". Not yet tried on a real Pi.

**Projects:** File › New Project keeps programs, data and the applications to build together in one tree (a `.vicraftproj` file).

**Applications:** File › Build Application makes a copy of VIcraft with your program inside. It runs without VIcraft, shows the front panel only and keeps its theme. It is made for the kind of computer it is built on.

**Images:** the live camera; PNG, JPEG, TIFF, BMP, PGM and PPM; filters, thresholds, particles, edges, circles, pattern matching that follows a moving and turning thing, spectra, drift, barcodes (Code 128, EAN-13) and plain printed text. See the examples under Images.

**Instruments:** VISA names over the network (VXI-11 and sockets) and serial need nothing else; USB and GPIB instruments go through the VISA library of NI, Keysight or others if it is installed. "SimInstrument" works without an instrument. Modbus, TCP, UDP and HTTP have blocks too.

**Libraries:** the Call Library Function Node calls a function of a `.dll`, `.dylib` or `.so`, written as in its C header. Structures and callbacks cannot be passed.

**LabVIEW files:** VIcraft reads many `.vi` files and says what it had to leave out; blocks it does not know stand empty in their place, with their LabVIEW name. It opens `.lvproj` projects and `.llb` libraries too. Event Structures, Feedback Nodes, Property Nodes, NI-DAQmx, VISA, TCP, UDP, queues, notifiers, complex numbers, maps, sets, variants, file dialogs and settings files come over. It can also save a copy as a `.vi`, with graphs, charts and 2D maps as LabVIEW’s own, and Arduino and serial blocks as VISA calls (the board then needs the newest sketch). Maths and signal blocks that LabVIEW has no simple function for are written as Formula Nodes. Those copies are checked by reading them back and comparing the results; they have not been tried in LabVIEW yet.

## Trying it

It is young, and not yet tried with a real board or instrument, only with the simulated one. The Windows installer is made by GitHub Actions (Windows installer › the last run › Artifacts); it is not signed, so Windows warns about it. The Linux packages (.deb, .rpm, AppImage, and a .deb for the Raspberry Pi) are made the same way by the Linux packages workflow.

To build it: Node.js and Rust, then

    npm install --legacy-peer-deps
    npx tauri build

`cargo test`, `npx tsc --noEmit` and `npx vitest run` test it.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE). VIcraft is an independent project. It is not made, checked or supported by National Instruments; LabVIEW is a trademark of its owner.

The numbers and names of LabVIEW’s functions come in part from [lvkit](https://github.com/pragmatest-dev/lvkit), Apache-2.0, see [NOTICE](NOTICE).
