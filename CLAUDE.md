# VIcraft

Called kLab until version 38: `.klab` files still open, and the names of stored settings and of events between windows still begin with `klab-`. The board's greeting is still `kL`, so boards with the older sketch work.

Graphical dataflow programming that works the way LabVIEW does: a front panel, a block diagram, wires. Rust engine, React interface, Tauri 2 window. Shown name: **VIcraft** (capital V and I, small c). Not KherveLAB, which is the instrument-booking app.

## Decided by the owner
- Follow LabVIEW's behaviour everywhere: wiring, tunnels, auto-indexing, shift registers, case frames, error wires, types and coercion, palettes, shortcuts. When unsure what VIcraft should do, do what LabVIEW does. The name, icons and artwork are our own. `.vi` files are read, and written as copies.
- It must be fast. Arduino and serial matter most among devices.

- Two separate windows, as in LabVIEW: the Front Panel has only a slim bar with start, pause and stop, then the controls and indicators; everything else is in the Block Diagram window (a slim bar on top, vertical bars at the left and right, no floating palettes). The bars show icons only; names and help show on hover, and a group's tools lie over the diagram until one is put down, so the diagram keeps the room. The owner wants no mess: wires lay themselves around blocks and each other (`src/tidy.ts`), one laid by hand stays, and Clean Up Diagram (Ctrl+U) sets out everything.
- Plenty of examples, above all ones that work with data. They are written by `scripts/examples.py`; the data are made up and say so.

## Commands
- `cargo test` (engine; also compiles the firmware on a pretend Arduino and talks to it, so it needs a C++ compiler), `npx tsc --noEmit`, `npx vitest run`: all must pass before a commit.
- In a browser: `cargo run --release --bin bridge`, then `npm run dev` and http://127.0.0.1:5196.
- `scripts/install-mac.sh` builds the app and puts it in the Desktop APPS folder; run it after each round so the owner always has the newest. `cargo run --release --example speed` times the engine.
- `npm install` needs `--legacy-peer-deps` (npm 10 fails without it).
- On this Mac Rust is in `~/.rustup/toolchains/stable-aarch64-apple-darwin/bin`, which is not on the PATH.

## Shape
- Mathematics (and what else is a plain function of its inputs) is a table in `engine/src/maths.rs`; its catalogue rows, with help texts, are written by `scripts/blocks.py`, never by hand. A block with no picture of its own gets its sign under a band with the group's name (`bands` in `src/pictures.tsx`). `engine/tests/maths.rs` compares with known values.
- `engine/catalogue.json`: the one list of nodes, with their ports and types; engine and editor both read it. A new function = a line here, a name and an arm in `ops.rs` (or an `Op` in `compile.rs` and `run.rs`), a test.
- `engine/src/`: `model` (the file), `types` (what each wire carries), `compile` (graph to ordered steps), `run` (threads, loops, devices), `ops` (functions), `board` (Arduino), `serial`, `panel` (values shared with the front panel), `api` (what the interface calls).
- Wires never cross a structure's border: they end at its tunnels (`<id>:a` where data goes in, `<id>:b` where it comes out). `src/edit.ts` makes the tunnels when the user draws one wire across.
- A wait only sets when its diagram may end, so it overlaps with the rest, as in LabVIEW. Slow steps that do not depend on each other get threads.
- `firmware/VIcraft_Arduino`: 500 000 baud, frames described in `board.rs`. Change `VICRAFT_PROTOCOL` and `PROTOCOL` together when they change.
- `src/link.ts`: the two windows. The diagram's owns the program; the panel's (`index.html?panel`) shows it and sends its changes.
- `src/`: `store` (state, undo, running), `edit` (changes to a program), `model` (geometry, colours), `Diagram`, `Panel`, `Plot`, `Toolbars` (the palette), `Menu` with `signs` (its drawings), `Help` with `describe`.

- Snap to grid: 10 px, one switch for each window (`state.grid`, kept in localStorage, not shared); on for the Front Panel, off for the Block Diagram. Alt moves freely.
- Array controls and constants: `src/lists.ts` reads what is typed or pasted; the control's own value counts, as the engine's snapshot cuts long arrays.
- The toolbox (`src/Tools.tsx`, LabVIEW's Tools palette) is docked at the bottom left of the diagram: automatic, select, wire, hand, ask, probe, breakpoint; keys 1 to 7, Escape for automatic. It takes the press before the diagram does (`useTool`).
- Breakpoints are the node's `stop`, saved with the program, so they also work inside sub-VIs. The engine looks at each step (`Run::look`) only while there are breakpoints or a single step is asked for; the fast path is untouched.
- Event structure (`event`): `props.frames` holds "timeout", "change:<control id>" or "<event>:<id>" with `*` for the panel and `user:<name>` for `event_send`; commas between. The events and what each tells: `engine/events.json`, read by both sides. Inner terminals `time`, `new:<frame>`, `x:<frame>`… (renumbered when a frame goes); beside a value change nothing else is told. `src/panelEvents.ts` sends them.
- No side panels and no toolbars at the sides: the owner asked for LabVIEW's floating palette (Ctrl+K, open from the start on the diagram, pictures only) and does not want them back. Settings are entries of the right-click menu (`src/settings.ts`, drawn by `src/Menu.tsx`).
- The right-click menu shows drawings, two in a row, not words: give a new entry a sign in `src/signs.tsx`, by its text. Without one it is written out.
- The palette, and menus that hold tools, are dark grey with raised keys, like LabVIEW's; the owner asked for it.
- Windows open only as large as what is in them (`src/windowSize.ts`, `arrange` in `src-tauri/src/main.rs`), at the start, for each program opened, and with Ctrl+T. The owner does not want them to fill the screen.
- In the app each palette is a window of its own (`tools-main` Functions, `tools-panel` Controls; `src-tauri/src/tools.rs`, `src/toolsLink.ts`, `src/PaletteWindow.tsx`): there while its window is the one worked in. It holds no program; it says what was picked. In a browser the palette stays inside the page.
- The help is one window (`help`, `HelpWindow.tsx`) for the diagram and the front panel. The page pointed at renders the text hidden and sends its HTML (`Help.tsx`); in a browser it stays inside the page.
- A block that is not a shape (triangle, gate) is always a square with the thick raised frame, on the diagram (`size` in `model.ts`) and in the help; its wires share the side.
- Shapes of number, Boolean and text controls are all in `faces.ts` (style, palette name, size); a new one needs a line there, a picture of that name in `pictures.tsx`, and its CSS. `props.skin` is the look (Modern, Silver…), `props.tone` the colour; new controls take the look all the others wear.
- Examples about data are written in `scripts/data_examples.py` (blocks by name, no positions; `scripts/neat.mjs` lays them out with Clean Up Diagram). `scripts/more_examples.py` holds simulations, signals, sums, texts, games and more, where `a * b + 1` puts the blocks down and `l.keep(first)` / `l.then(held, value)` make a shift register. `scripts/examples.py` runs all. `engine/tests/examples.rs` runs every example and every block by itself. A chart takes several values as a bundle (`p.pair`), an array adds points in time. A new data file also goes into `SAMPLES` in `engine/src/file.rs`.
- Shapes of controls: listed in `src/faces.ts` with their palette group; most newer ones are one SVG drawing in `src/art.ts` (`flags` for Booleans, `scales` for numbers), used for the Front Panel, the palette and the Style menu alike. A new one needs a line in each and shows up everywhere; add it to a gallery in `scripts/data_examples.py`. A user's own text goes through `safe`.
- Loop tunnels: `index` (one element a turn), `join` (concatenating), `when` (conditional, port `<t>:when`); shift registers have `more` left sides (`:get2`, `:init2`…). A tunnel lies above its two terminals so that it can be dragged; while a wire is laid it lets the pointer through. A click selects it (`node>tunnel` in `selected`) and never starts a wire; its ends beside it do, except with the Select tool, where nothing does.
- A palette's window must never be given the keyboard when it is shown (`sync` in `tools.rs`): the focus events then chase each other, windows flash and jump in front of other programs. A group opens in a window of its own (`tools-main-<n>`), as high as its contents, and goes when the next opens unless pinned or dragged.
- Themes: colours in `style.css` are written `light-dark(light, dark)`; `src/theme.ts` sets the class `dark`. The switch is in the status bar. The Front Panel is white in the light theme; the owner asked for that.
- Plots follow the theme, white in the light one, unless one was given its own (`mode` in `draw.ts`).
- The stop terminal of a While loop turns round with a click (`go_on`: continue if true).
- Pictures (`src/pictures.tsx`, 32 x 32, SVG written out): every tool has one, in LabVIEW's manner but drawn for VIcraft, never copied from it; `pictures.test.ts` wants one for a new node. Shapes such as triangles and gates are the whole block on the diagram.
- Help window (Ctrl+H, `src/Help.tsx`): tells what is under the pointer, with inputs and outputs. A new node wants a line in `src/describe.ts`.
- Arduino blocks open by double-click: `src/insides.json` (written by `scripts/examples.py`) has what they are built from, on `arduino_command`. The engine still runs the blocks themselves; an engine test checks that both do the same. Changing the inside turns that one block into a sub-VI (`own` in `src/subvi.ts`).
- The titles show `VIcraft <commit count>`, from `package.json`. The status bar shows state, time, loop speed and processor load.
- Peak Fit (`peak_fit`, `engine/src/fit.rs`): finds peaks by prominence over the noise, then Levenberg-Marquardt on all at once; its `curves` output goes straight into an XY graph. An input with `choices` in the catalogue is a whole number that the menu shows by name.
- Graphs: `src/draw.ts` draws all of them (pure, tested in every form by `draw.test.ts`), `src/Plot.tsx` has the mouse, `src/plotSettings.ts` every setting. Per-curve settings are in `props.curves[k]`; `props.look` is for all; `names`/`looks` lines are from older programs and still read. `intensity_graph` and `stat_graph` choose their form by `props.view`. The engine sends summaries (`panel::grid`, `panel::groups`), never the raw data; for `stat_graph` the panel's `widths` entry is the number of bins.
- Highlight execution (watch level 2): the engine lights each node (`lit`) and sends each value off (`flow`), and waits as long as the page's film takes (`LIT`, `WAY` in `run.rs`; `WAY` in `store.ts`, drawn by `src/Film.tsx`). Only outputs wired on the diagram shown (`Compiled::wired`) are waited for.
- `findOther(id)` goes to the same thing in the other window (double-click on a terminal, or on a label of the panel).
- Sub-VIs: a `subvi` node names a program in the file's `subs`; its controls and indicators are its terminals (`wire_in`/`wire_out` for what no control can hold). `engine/src/expand.rs` turns each into a one-frame Sequence before checking, with ids `<node>/<id>`; `outside_view` puts messages and types back on the node. In the editor `src/subvi.ts`. Each opens in a window of its own (`?sub=<key>`, in the app `sub-<key>`; its front panel `?panel&sub=<key>`, `subpanel-<key>`), and a ready-made block's insides too. The program's own diagram window owns the whole program: the others report each change to it (`src/subLink.ts`, `src/subPlace.ts`, `connectSubs` in `store.ts`), and it tells them what became of theirs. Saving, opening and quitting are done by it for all. One window runs at a time. `Part.icon` is a 32 × 32 icon (`src/icon.ts`), drawn in `src/IconEditor.tsx`. The app's palettes serve the window in front of their kind (`tools::front`). A file taken in is copied, not linked.
- A Sequence is a Case that runs all its frames; its registers (the same tunnels as a loop's shift registers) carry values from frame to frame.

## Rules
- The version is the number of commits. Commit subject: `v<N>: <type>: <what>`, N = `git rev-list --count HEAD` + 1. The hooks in `.githooks` set `package.json` and check the subject (`git config core.hooksPath .githooks` once in a new clone).
- Work on `dev`. The repository `gkerherve/VIcraft` is public: nothing private goes in, no VI of anyone, no names, addresses or paths. A release needs the owner's approval. Windows is built by GitHub Actions (`gh workflow run windows.yml --ref dev`).
- MCP, for an AI: `vicraft --mcp` (`engine/src/mcp.rs`, `relay`) speaks MCP on stdin/stdout and passes calls to the open VIcraft over 127.0.0.1, with a port and a secret in a file only the user can read (`serve`; `VICRAFT_MCP=<file>` puts it elsewhere, and makes the bridge listen too: `bridge --mcp` then talks to it). The diagram's page takes them with `mcp_next` and answers with `mcp_answer` (`src/mcp.ts`). Tools: `engine/src/mcp_tools.json`; the guide the AI reads: `docs/MCP_GUIDE.md`, to be kept true when blocks or steps change. What would use a real port or write a file needs `user_agreed`, what would lose unsaved work `discard`.
- Steps by name (`add`, `wire "a" to "b.x"`, …) are done by `src/steps.ts`, pure and tested. The pointer that moves by itself is `src/show.ts`: it opens the real menus and draws the wire, and the change is the step's. Lessons for it: `src/lessons.ts`; a new one is tested by being there. In a hidden browser tab timers are slow and a lesson seems to hang; in the app they are not.

## LabVIEW's `.vi` files

`engine/src/vi.rs` turns a `.vi` into a VIcraft program (`open_vi`; File ▸ Open, Select a VI, the AI's `open_program`). National Instruments does not describe the format, so the numbers in it come from looking at files.

- Never guess. `primitive()` lists only functions whose number is certain; anything else becomes an empty sub-VI with `missing: true`, its wires attached, which stops the program from running until it is filled in or replaced. Everything left out is said in `notes`.
- Not taken over: event, disable, in-place and flat sequence structures, local variables, property nodes, feedback nodes, default values of controls, free text. LabVIEW 8.5 and older keep their types elsewhere (`TRec`), so names and types are missing there; LabVIEW 7 and older cannot be read.
- `engine/src/vi_write.rs` writes one (`write_vi`; File ▸ Save a Copy as LabVIEW VI, the AI's `save_program`), without compiled code. Standard controls come from `vi_parts.txt`, functions from `vi_functions.txt`. What cannot be written goes into the notes, never away silently. No such file has been opened in LabVIEW yet: until that is done, do not claim that it works there. A VI that VIcraft did not write is never replaced.
- `cargo run --release --example write_vi -- <folder> <programs>` writes programs as VIs, reads them back and tells what differs.
- `cargo run --release --example vis -- <folder>` opens every VI in a folder and counts what is missing; `--example run_vi -- <file> <ms> "Label=value"` runs one. VIs belong to whoever made them: none go in this repository. The tests build their own small file.

## Starting

`splash` (the start-up image) and `start` (Getting Started, with What's New) are windows of `src/Start.tsx`; they ask the diagram's window for everything (`src/startLink.ts`). The diagram and the panel stay hidden until a program is opened (`arrange` in `main.rs` shows them and puts Getting Started away). A version with something new for the user gets an entry at the top of `src/news.ts`.

## Data files

`vamas.rs` reads VAMAS files (ISO 14976); try it on real ones with `cargo run --example vamas -- FILE…`. Opening a `.csv` or `.vms` (`viewer` in `api.ts`) puts its path into an example, `data-table` or `data-vamas`: keep their names and the ids `file` and `k`.

## Themes

A list in `theme.ts`: dark or light (`:root.dark`, colours by `light-dark()`), 3D (`:root.deep`), a look for controls without one of their own (`skin`), colours for plots. At the end of `style.css` a theme names its colours (`--paper`, `--soft`, `--rim`, `--grid`, `--dim`, `--ink`, `--main`, `--pick`); the rules above use them with the plain colour as fallback: `var(--paper, light-dark(#fff, #1d1f23))`. `theme.test.ts` checks that text can be read in each.

Structures are raised frames 8 px wide, centred on their edge as the tunnels are; `--metal` is a kind's colour. Mono, Blueprint, High contrast and Green screen draw them in plain lines.

## The front panel's palette

`src/faces.ts` lists every shape of a control; the palette, the right-click menu, the Style menu, sizes and pictures follow it. Each look (`skins`) has all groups again in the palette: "Silver: Paths" holds "File Path Control (Silver)" (`inGroup`, `byTitle`). Titles of tools must be unique: a palette's own window sends only the title. Decorations are nodes of kind `decor` with the parent `#panel`, so that no diagram shows them, and the engine leaves them out before it checks a program.

## Tests

`driver_talks_to_the_real_firmware` runs the firmware as a program on this computer. While other suites keep the processor busy it can end with “Samples were lost”: run `cargo test` by itself.
