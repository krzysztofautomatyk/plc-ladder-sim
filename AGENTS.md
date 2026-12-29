# AGENTS.md

Guidance for AI coding agents (GitHub Copilot, and any tool that reads `AGENTS.md`)
working in this repository. GitHub Copilot also reads
[`.github/copilot-instructions.md`](.github/copilot-instructions.md) and the
path-scoped rules in [`.github/instructions/`](.github/instructions).

## On Windows: open work first

If you run on Windows, read [`docs/WINDOWS_HANDOFF.md`](docs/WINDOWS_HANDOFF.md) before anything else. While its status is
**OPEN**, the owner wants you to work through it on your own, without being asked again. On macOS and Linux skip it.

## What this is

**PLC Ladder Simulator Pro** — a desktop PLC Ladder Diagram (LAD) editor and
real-time simulator with a built-in Modbus TCP slave.

- **Backend:** Rust + Tauri v2 (`src-tauri/`) — deterministic scan engine, bytecode
  compiler, process image, Modbus slave, SHA-256 audit chain. `#![forbid(unsafe_code)]`.
- **Frontend:** Svelte 5 (runes) + TypeScript (`src/`) — ladder editor, watch table,
  symbols, Modbus config.

> Training / lab tool. **Not** a certified safety PLC — do not remove the safety
> disclaimers or weaken the safety/security posture described below.

## Find your way

1. [`docs/STRUCTURE.md`](docs/STRUCTURE.md): the map of every folder, where a new thing goes, and recipes for an
   instruction and a command. **Read it before you add a file.**
2. The `README.md` of the folder you work in: `src/shared/ladder`, `src/shared/stores/plc`, `src/shared/i18n`,
   `src-tauri/src/plc`, `src-tauri/src/s7`, `src-tauri/src/tia`, `src-tauri/src/industrial_mcp`, `src-tauri/tia-bridge`.
3. [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): how the parts work together, scan semantics, audit log.

## Setup & commands

```bash
npm ci                 # install frontend deps (lockfile)
npm run dev            # Vite dev server on :1500 with a mock backend (UI-only work)
npm run build          # frontend production build
npm run check          # svelte-check — must be 0 errors / 0 warnings
npm run test           # Vitest unit tests
npm run structure      # file size, direction of imports, paths in the documentation
npm run test:e2e       # the built window in Chrome, with the mock backend
npm run carbon         # writes the theme colours and icons from the packages of IBM Carbon
npm run tauri:dev      # full desktop app (needs Rust + Tauri system deps, see docs/SETUP.md)
```

Rust (run inside `src-tauri/`):

```bash
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings   # warnings are errors
cargo fmt --all -- --check
```

## Definition of done (mirror CI before you finish)

- Frontend: `npm run build`, `npm run test`, `npm run check`, `npm run structure` all green (check at 0/0).
- Rust: `cargo fmt --all -- --check`, `cargo clippy … -D warnings`, `cargo test --all-features` all green.
- All of it at once: `pwsh scripts/ci.ps1`. There is no CI on GitHub.

## Rules that matter most

1. **The scan path never panics.** Faults (divide-by-zero, overflow, out-of-range)
   return a typed `ScanError` → FAULT/STOP. Use checked arithmetic and bounds-checked
   `PlcMemory`. Add a Rust test for any execution-semantics change.
2. **Security defaults are intentional:** Modbus binds to localhost and writes are
   disabled until enabled; minimal Tauri capabilities; CSP set; audit chain restored
   and verified on startup. Don't regress these.
3. **Look:** IBM Carbon, Gray 10 (light) and Gray 100 (dark). Use the shared classes and the variables of
   `src/app/styles/base.css`, never a colour in place; icons through `Icon.svelte`; `Button`, `Tabs`
   and `Field` from `src/shared/components/`. It is a tool for work: data 14 px, no text under 12 px, no decoration and
   no animation. The bar at the top has a quiet tone of its own (`--header-*`), so it stands apart from the
   work below. Own components only for what Carbon does not have: LAD, schematics, visualization.
   A shortcut is a command of `src/app/shell/commands.ts`, never a fixed key; show it with `keymap.hint(id)`.
4. **Instruction packages:** one folder per IEC instruction under
   `src/shared/ladder/elements/`; glyphs are pure SVG (no store/click logic);
   register with one line in `_shared/registry.ts`.
5. **Rung model:** `Rung.elements` is `RungNode[]` (elements + inline `parallel`
   groups); edit via the pure helpers in `src/shared/ladder/ladderEdit.ts`. Coils
   only on the output rail. Per-element labels live in `program.metadata["lbl:<id>"]`.
6. **No god files.** The limit is 600 lines, and a file is split by responsibility. `shared` imports no feature, and a
   feature imports only those listed in `scripts/check-structure.mjs`.
7. **Two languages.** Every text of the window goes through `t("…")` and has an entry in `src/shared/i18n/dictionary/`.
   A test fails for a missing one.
8. **Bytecode counts by position:** a new variant of `Instruction` goes to the end of the enum.
9. Keep changes surgical and consistent with surrounding code; don't reformat unrelated
   files (fmt/clippy/svelte-check own formatting).

## Reusable prompts

`.github/prompts/` contains ready-made prompt files: `new-ladder-instruction`,
`verify-changes`, `review-changes`.

## Layout

See [`docs/STRUCTURE.md`](docs/STRUCTURE.md). When you add, move or rename a folder or module, change that page in the same step.

## Agreements with the owner

- **Nothing runs on GitHub's machines.** Checks and releases run on the owner's computer. No `v*` tag is pushed by
  hand, and no workflow is started: `node scripts/release.mjs publish` makes the tag.
- Answer in Polish. Commit, push and release only when asked.
- **TIA Portal:** never work on an original project, always on a copy. Only stop TIA Portal processes that you
  started. The questions of TIA Portal about access belong to the owner. Never bypass a password, also not the one of the
  safety program. Nothing is downloaded to a real PLC.
- No plant data in the repository: names, addresses and exports of real projects stay out of code, tests and notes.
- Files of Siemens (libraries, pictures) are read from the installation and never distributed.

### Working with TIA Portal

- The parts in `src-tauri/tia-bridge/` are joined into `TiaBridge.cs`, which is compiled on the computer of the user with the compiler of .NET Framework: C# 5
  only. It has to compile against V17, V18 and V19; newer parts stand in `#if V18` / `#if V19`. An installed V19 has
  all three under `PublicAPI`.
- Every change of it makes TIA Portal ask for access again.
- Tests against a real TIA Portal are `#[ignore]`d: `tia_lab_*` in `src-tauri/src/tia/tests/lab.rs`, set up by
  environment variables, for example
  `TIA_FILE=<copy.ap19> TIA_OUT=<folder> TIA_WHAT=sums,safety cargo test --lib tia_lab_tools -- --ignored --nocapture`.
- Values are told as Openness gives them. A unit that is not documented is not added.
- New Tauri commands are registered in `src-tauri/src/lib.rs` and in the list of `src-tauri/src/commands/tests/registry.rs`.
