# kLab

Graphical dataflow programming that works the way LabVIEW does: a front panel, a block diagram, wires. Rust engine, React interface, Tauri 2 window. Shown name: **kLab** (small k). Not KherveLAB, which is the instrument-booking app.

## Decided by the owner
- Follow LabVIEW's behaviour everywhere: wiring, tunnels, auto-indexing, shift registers, case frames, error wires, types and coercion, palettes, shortcuts. When unsure what kLab should do, do what LabVIEW does. The name, icons and artwork are our own, and `.vi` files are not read.
- It must be fast. Arduino and serial matter most among devices.

## Commands
- `cargo test` (engine; also compiles the firmware on a pretend Arduino and talks to it, so it needs a C++ compiler), `npx tsc --noEmit`, `npx vitest run`: all must pass before a commit.
- In a browser: `cargo run --release --bin bridge`, then `npm run dev` and http://127.0.0.1:5196.
- `npm run tauri build` makes the app. `cargo run --release --example speed` times the engine.
- `npm install` needs `--legacy-peer-deps` (npm 10 fails without it).
- On this Mac Rust is in `~/.rustup/toolchains/stable-aarch64-apple-darwin/bin`, which is not on the PATH.

## Shape
- `engine/catalogue.json`: the one list of nodes, with their ports and types; engine and editor both read it. A new function = a line here, a name and an arm in `ops.rs` (or an `Op` in `compile.rs` and `run.rs`), a test.
- `engine/src/`: `model` (the file), `types` (what each wire carries), `compile` (graph to ordered steps), `run` (threads, loops, devices), `ops` (functions), `board` (Arduino), `serial`, `panel` (values shared with the front panel), `api` (what the interface calls).
- Wires never cross a structure's border: they end at its tunnels (`<id>:a` where data goes in, `<id>:b` where it comes out). `src/edit.ts` makes the tunnels when the user draws one wire across.
- A wait only sets when its diagram may end, so it overlaps with the rest, as in LabVIEW. Slow steps that do not depend on each other get threads.
- `firmware/kLab_Arduino`: 500 000 baud, frames described in `board.rs`. Change `KLAB_PROTOCOL` and `PROTOCOL` together when they change.
- `src/`: `store` (state, undo, running), `edit` (changes to a program), `model` (geometry, colours), `Diagram`, `Panel`, `Plot`, `Palette`, `Inspector`.

## Rules
- Commit subject: `v<N>: <type>: <what>`, N = `git rev-list --count HEAD` + 1; `package.json` has the version `<N>.0.0`.
- Work on `dev`. There is no remote yet; no push or release without the owner's approval.
