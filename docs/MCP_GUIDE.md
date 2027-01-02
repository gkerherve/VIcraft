# VIcraft

VIcraft runs programs that are drawn, as in LabVIEW. A program has two windows. The **front panel** holds controls (knobs, switches, fields) and indicators (numbers, lamps, graphs). The **block diagram** holds blocks joined by wires. A block works as soon as all its inputs have come: the wires decide the order, not the places. The user sees everything you change at once, and can undo it.

Work like this:
1. `get_program`: see what is open. Never throw away the user's changes without asking.
2. `find_blocks`: get the exact names of blocks, inputs and outputs. Do not guess them.
3. `edit_program`: add and wire in one list of steps, with ids of your own. Give each block that matters, and each loop and case, a `label`: a few words that stand above it on the diagram and say what it is for ("Shirley background", "Repeats until Stop"). Do this always, also when you build fast, so that the user sees what is what.
4. Read the `problems` in its answer. While there are any, the program cannot run.
5. `run_program`, look at the values, and check that they are right. `look` gives a picture.

**Build it neat, always.** The main program stays small and simple: a few blocks, few wires, nothing that crosses the whole diagram. Whatever belongs together (a camera, an instrument, a file, a calculation with its settings) goes into a small sub-VI of its own, a **driver**, that remembers its own values. Read the chapter *Small programs: driver sub-VIs* before you build anything with more than a dozen blocks, and build it that way without being asked.

There are two ways to build. **Fast**: the steps are done at once; the labels are what explains the program. **Slow**, with `show: true` (or `show_lesson`): a pointer moves by itself and does each step before the user's eyes, with words beside it; give each step a `say` that tells why. Use slow when the user wants to learn or to watch; otherwise fast.

## Steps of edit_program
Each step is an object with `do`:
- `{"do": "add", "block": "Knob", "id": "gain", "label": "Gain", "props": {"min": 0, "max": 5, "value": 2}}`: controls and indicators appear on the front panel, and as a small box, their terminal, on the diagram. `block` is a kind (`num_control`) or a name (`Knob`, which is a `num_control` that looks like one).
- `{"do": "add", "block": "while", "id": "loop", "label": "Repeats until Stop"}`, then `"in": "loop"` for what goes inside it. On a control or indicator `label` is its name; on any other block or structure it is the words above it on the diagram.
- `{"do": "wire", "from": "gain", "to": "mul.x"}`: from an output to an input. A name can be left out where there is only one. An output feeds as many inputs as you like; an input takes one wire, and a new one replaces it.
- `{"do": "set", "id": "gain", "props": {"max": 10}, "inputs": {}, "label": "…", "panel": {"x": 20, "y": 20}}`.
- `{"do": "shift_register", "loop": "loop", "id": "sum"}`: gives the ends `loop.sum:init` (first value, from outside), `loop.sum:get` (from the last turn, inside), `loop.sum:put` (for the next turn, inside) and `loop.sum:out` (last value, outside).
- `{"do": "frames", "id": "case", "frames": ["0", "1", "Default"]}`; `{"do": "show_frame", "id": "case", "frame": "1"}`.
- `{"do": "tunnel", "id": "loop", "ids": ["t1"], "tunnel": "last"}`: changes a tunnel that is there.
- `delete`, `move` (`x`, `y`), `clean_up`.
- `say`, `run`, `stop`, `use` (sets a control): mostly for demonstrations.

An input with a default needs no wire: give another value with `inputs`, as in `{"do": "add", "block": "wait", "id": "w", "in": "loop", "inputs": {"milliseconds": 50}}`.

## Loops, tunnels and shift registers
**While** (`while`) repeats until `loop.stop` gets True, and always runs once at least. Give it a stop button and a wait, or it uses a whole processor core: `{"do": "add", "block": "Stop Button", "id": "stop", "in": "loop"}` and wire `stop` to `loop.stop`.

**For** (`for`) repeats `loop.N` times: wire a whole number to `loop.N` (a `num_const` with `"props": {"value": 10, "rep": "i32"}`). An array that comes in through an indexing tunnel sets the number too. `loop.i` is the turn, from 0.

A wire across a border makes a **tunnel** by itself: just wire from the block inside to the one outside.
- Out of a For loop it is *indexing*: an array of what each turn gave. Out of a While loop it is *last*. Say otherwise with `"tunnel"` in the wire step.
- Into a For loop an array is indexed, one element a turn; `"tunnel": "whole"` gives the whole array each time.
- `concatenating` joins arrays end to end. `conditional` keeps only turns where a Boolean is True: wire it to `loop.<tunnel>:when`; the wire step's answer has the tunnel's id.

A **shift register** carries a value from one turn to the next: sums, counters, the state before. Always wire its `init`, except in a driver sub-VI, where it is left open on purpose (see *Small programs: driver sub-VIs*).

What is outside a While loop runs before it starts or after it ends. A control outside is read once; to follow a knob while it runs, put it inside.

## Small programs: driver sub-VIs
A program is neat when its main diagram reads at a glance. Keep the main program to a loop, a few calls and what the user sees. Put everything else into sub-VIs, each small and doing one thing. Do not run long wires through the main program to carry settings, open ports or results from one end to the other: a **driver** holds them instead.

A driver is a sub-VI that remembers. Inside it is a While loop that runs once (a `bool_const` True wired to `loop.stop`) with a shift register whose `init` is **not** wired: such a shift register keeps its value from one call to the next, and it is the same value wherever the sub-VI is called from. The loop does nothing but hold the information. A `command` input (a whole number, or text) chooses in a Case what this call does: 0 sets up, 1 reads, 2 writes, 3 closes. What is remembered is usually a cluster (`bundle`, `unbundle`): the port, the settings, the last readings. Name each driver after what it drives: “Camera driver”, “Stage driver”, “Data file driver”.

`{"do": "sub_vi", "name": "Counter driver", "steps": [...]}` draws a sub-VI with steps of its own, exactly like the main list; its controls are its inputs and its indicators its outputs. Then `{"do": "add", "block": "Counter driver", "id": "c1"}` places it, as often as you like, and wires go to `c1.<name of the control>` and from `c1.<name of the indicator>`. Giving the same `name` again draws it anew, everywhere it is used.

A driver that counts, and keeps the count between calls:
```json
{"do": "sub_vi", "name": "Counter driver", "steps": [
 {"do": "add", "block": "num_control", "id": "add", "label": "add", "props": {"value": 1}},
 {"do": "add", "block": "while", "id": "hold", "label": "Runs once: only holds the count"},
 {"do": "shift_register", "loop": "hold", "id": "count"},
 {"do": "add", "block": "add", "id": "plus", "in": "hold"},
 {"do": "add", "block": "bool_const", "id": "once", "in": "hold", "props": {"value": true}},
 {"do": "add", "block": "num_indicator", "id": "total", "label": "total"},
 {"do": "wire", "from": "hold.count:get", "to": "plus.x"},
 {"do": "wire", "from": "add", "to": "plus.y"},
 {"do": "wire", "from": "plus", "to": "hold.count:put"},
 {"do": "wire", "from": "once", "to": "hold.stop"},
 {"do": "wire", "from": "hold.count:out", "to": "total"}
]}
```
Called three times with 1, 5 and 1 it gives 1, 6 and 7. This is the one place where a shift register's `init` stays open on purpose. A Feedback Node in a sub-VI remembers in the same way.

Rules of thumb: no diagram with more than about fifteen blocks; no wire that passes more than one structure it has nothing to do with; one driver for each device or file; the main program only says *what* happens, the drivers know *how*.

## Cases and other structures
`case` runs one of its frames, chosen by what goes to `case.?`: a Boolean (`False`, `True`), a whole number (`0`, `1, 2`, `3..5`), text, or an error. Numbers and texts need a `Default` frame. Put blocks in a frame with `"in": "case#True"`. A value that leaves a case must be wired in every frame. For a plain choice between two values `select` is shorter.
`sequence` runs its frames one after the other. `event` waits until a control is changed.

## Types and colours
Orange `dbl` real number; blue `i32` whole number; green `bool`; pink `str`; thick wires are arrays (`[dbl]`), thicker ones tables (`[[dbl]]`). Whole numbers become real ones where needed. `num_const` gives `dbl` unless `"rep": "i32"`. Division gives `dbl`. Reddish `cdb` is a complex number, kept as the text `"3 + 4i"` (`"rep": "cdb"`); add, mul, div, sqrt, exp and the like take it, and cpx_… join and split it.

A map (`map[str,i32]`) finds a value by its key, a set (`set[str]`) holds each element once. `map_new` takes an example of the key and of the value, and the types of what is wired count. Keep a growing map in a shift register: `map_put` changes it in place. A `variant` carries anything; `variant_data` takes it out as the type of what is wired to `type`. `any_indicator` shows all three.

`dll_node` calls a function of a shared library. Its `code` is the function as in the C header, such as `int32_t Read(void *h, char answer[256], double *value);`; its inputs and outputs have the names of the parameters, and what comes back is `result`. `library` is the path; empty is the computer's own C library. A wrong prototype can crash VIcraft: copy it from the header, never guess it, and ask the user before running it.

## Graphs
- `chart` keeps its history: wire one number a turn, inside the loop. For several curves put the numbers in a `bundle` and wire that. An array wired to a chart adds many points in time, not many curves.
- `graph` draws a whole array at once. Several curves: an `array_build` of arrays.
- `xy_graph` takes a `bundle` of the X array and the Y array, or an `array_build` of such bundles.
- `intensity_graph` draws a table; `stat_graph` makes histograms, columns, box plots.
Useful props: `xlabel`, `ylabel`, `names` ("Sine, Noise"), `auto`, `min`, `max`, `look` (`line`, `points`, `both`, `bars`, `stairs`, `area`), `xlog`, `ylog`, `history` (chart).

## Looks of controls
The shape is the `style`: knob, slider, gauge, tank, thermometer, led, bulb, … `find_blocks` with the group "Knobs and sliders", "Gauges and bars", "Lamps and signs" or "Stop buttons" lists them. `skin` is the look (`modern`, `silver`, `classic`, `system`, `night`), `tone` a colour (`#28a859`). `digits` with `format: "fixed"` sets the decimals. Without `panel` each finds a free place; leave 10 between them, and graphs want about 420 × 240.

**Pages.** For a front panel with more than fits, use a **Tab Control** (`"block": "Tab Control"`, a `num_control` with `"style": "pages"`): its `items` are the names of its pages, its value is the page in front, and its `panel` is as large as the tabs and the room under them. What belongs on a page gets `"props": {"page": "<the tab's id>#<the page's number>"}`, counted from 0, and a `panel` place inside that room; it then shows only while its page is in front, whether the program runs or not. Nothing has to be wired for it: no Property Nodes, no loop. What is on every page has no `page`. Wire the tab's value only if the diagram should know the page. Its tabs are drawn as `"tabs"` says: `"labview"`, `"strip"`, `"folder"`, `"line"`, `"pills"`, `"left"` or `"bottom"`; without it, LabVIEW's in the LabVIEW theme and the strip elsewhere.

## Arduino, serial ports and files
An Arduino needs the VIcraft sketch on it once (menu Operate, Get the Arduino Sketch). A program opens the board once **before** the loop, passes the `board` wire from block to block, and closes it **after** the loop:
`arduino_open` → (into the loop) `arduino_analog_read` → (out of the loop) `arduino_close`. `"props": {"port": "Simulated"}` is a pretend board, with a sine at A0, a triangle at A1, a square wave at A2, noise at A3, and pin 2 that goes on and off. Serial works alike: `serial_open`, `serial_write`, `serial_read_line`, `serial_close`; port `Loopback` gives back what is written.

A Raspberry Pi uses its own pins when VIcraft runs on it: `pi_open` with `"props": {"port": "Raspberry Pi"}`, then `pi_digital_write`, `pi_pwm`, `pi_i2c_read` and others in the same way, and `pi_close`. Pins are GPIO numbers, not places on the connector. `"Simulated Pi"` runs on any computer: a button at GPIO 27, motion at 22, the pulses of a fan at 25, an MCP3008 on SPI, a TMP102 (72), a BH1750 (35) and an MPU-6050 (104) on I²C.

**Instruments** (SCPI, as with VISA in LabVIEW): `visa_open` → `visa_query`, `visa_command`, `visa_query_numbers`, `visa_query_block` → `serial_close`. Names are VISA's: `TCPIP::192.168.0.5::INSTR`, `TCPIP::192.168.0.5::5025::SOCKET`, `ASRL…`; `USB…` and `GPIB…` need a VISA library on the computer. `SimInstrument` is a pretend supply and oscilloscope for trying. `modbus_…` speaks Modbus, `tcp_…` and `udp_…` the network, `http_get` and `http_post` the web.

**Two loops that work together**: `queue_obtain` before both; `queue_put` in the one that measures, `queue_get` in the one that handles; `queue_release` after the first ends the second, by the error that `queue_get` then gives (`error_status` to its `stop`). `notify_…` tells several loops the newest value. `pid` controls, and the blocks of Point By Point work on one value each turn and remember by themselves: no shift register needed.

**Running a program is real.** Outputs, motors, servos and serial commands act on things in the room, and file blocks write to the disk. Try with `Simulated` or `Loopback` first. Before the first run with a real port, or one that writes a file, tell the user what will happen and get their yes; `run_program` refuses until you say so with `user_agreed: true`. `stop_program` ends it at once.

## Showing the user how it is done
With `"show": true` the VIcraft windows come to the front and a pointer moves by itself: it right-clicks, finds the block in the menu, puts it down, and draws the wires from end to end, with words beside it. The user can stop it with a click or Escape; the answer then says how far it came, and you should ask before going on.
- Keep it short: ten to twenty steps. Say why, not only what, with `say` on a step: `{"do": "wire", "from": "add", "to": "g", "say": "The sum goes to the gauge."}`.
- `{"do": "say", "text": "…", "at": "button:Run"}` points at something without doing anything. `at` takes a block's id, `id.port`, `panel:id`, or `button:` and a button's name.
- End with `run`, then `use` to turn a control, then `stop`, so that they see it work.
- Names, values and settings are filled in directly; the words tell which menu they are in.
`show_lesson` has ready ones: first wires, a While loop with a chart, a shift register, a case, an Arduino.

## A complete example
Noise whose size a knob sets, drawn live:
```json
{"steps": [
 {"do": "add", "block": "while", "id": "loop"},
 {"do": "add", "block": "Knob", "id": "size", "in": "loop", "label": "Size", "props": {"min": 0, "max": 5, "value": 2}},
 {"do": "add", "block": "random", "id": "rnd", "in": "loop"},
 {"do": "add", "block": "mul", "id": "mul", "in": "loop"},
 {"do": "add", "block": "chart", "id": "c", "in": "loop", "label": "Noise"},
 {"do": "add", "block": "wait", "id": "w", "in": "loop", "inputs": {"milliseconds": 50}},
 {"do": "add", "block": "Stop Button", "id": "stop", "in": "loop"},
 {"do": "wire", "from": "size", "to": "mul.x"},
 {"do": "wire", "from": "rnd", "to": "mul.y"},
 {"do": "wire", "from": "mul", "to": "c"},
 {"do": "wire", "from": "stop", "to": "loop.stop"}
]}
```

## When something is wrong
- *“is not wired”*: that input needs a wire, or a value in `inputs` if it has a default.
- *Types do not fit*: look at both ends with `find_blocks`; use `num_to_str`, `str_to_num`, `to_i32`, or an indexing tunnel.
- *A loop of wires*: a value cannot depend on itself; use a shift register.
- *The program never ends*: it has a While loop. That is usual; `stop_program` ends it.
- *Nothing on the chart*: the chart must be inside the loop.
