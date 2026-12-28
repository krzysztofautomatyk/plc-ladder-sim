# AGENTS.md

Guidance for AI coding agents (GitHub Copilot, and any tool that reads `AGENTS.md`)
working in this repository. GitHub Copilot also reads
[`.github/copilot-instructions.md`](.github/copilot-instructions.md) and the
path-scoped rules in [`.github/instructions/`](.github/instructions).

## What this is

**PLC Ladder Simulator Pro** — a desktop PLC Ladder Diagram (LAD) editor and
real-time simulator with a built-in Modbus TCP slave.

- **Backend:** Rust + Tauri v2 (`src-tauri/`) — deterministic scan engine, bytecode
  compiler, process image, Modbus slave, SHA-256 audit chain. `#![forbid(unsafe_code)]`.
- **Frontend:** Svelte 5 (runes) + TypeScript (`src/`) — ladder editor, watch table,
  symbols, Modbus config.

> Training / lab tool. **Not** a certified safety PLC — do not remove the safety
> disclaimers or weaken the safety/security posture described below.

## Setup & commands

```bash
npm ci                 # install frontend deps (lockfile)
npm run dev            # Vite dev server on :1500 with a mock backend (UI-only work)
npm run build          # frontend production build
npm run check          # svelte-check — must be 0 errors / 0 warnings
npm run test           # Vitest unit tests
npm run tauri:dev      # full desktop app (needs Rust + Tauri system deps, see docs/SETUP.md)
```

Rust (run inside `src-tauri/`):

```bash
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings   # warnings are errors
cargo fmt --all -- --check
```

## Definition of done (mirror CI before you finish)

- Frontend: `npm run build`, `npm run test`, `npm run check` all green (check at 0/0).
- Rust: `cargo fmt --all -- --check`, `cargo clippy … -D warnings`, `cargo test --all-features` all green.
- All of it at once: `pwsh scripts/ci.ps1`. There is no CI on GitHub.

## Rules that matter most

1. **The scan path never panics.** Faults (divide-by-zero, overflow, out-of-range)
   return a typed `ScanError` → FAULT/STOP. Use checked arithmetic and bounds-checked
   `PlcMemory`. Add a Rust test for any execution-semantics change.
2. **Security defaults are intentional:** Modbus binds to localhost and writes are
   disabled until enabled; minimal Tauri capabilities; CSP set; audit chain restored
   and verified on startup. Don't regress these.
3. **Instruction packages:** one folder per IEC instruction under
   `src/features/ladder/elements/`; glyphs are pure SVG (no store/click logic);
   register with one line in `_shared/registry.ts`.
4. **Rung model:** `Rung.elements` is `RungNode[]` (elements + inline `parallel`
   groups); edit via the pure helpers in `features/ladder/lib/ladderEdit.ts`. Coils
   only on the output rail. Per-element labels live in `program.metadata["lbl:<id>"]`.
5. Keep changes surgical and consistent with surrounding code; don't reformat unrelated
   files (fmt/clippy/svelte-check own formatting).

## Reusable prompts

`.github/prompts/` contains ready-made prompt files: `new-ladder-instruction`,
`verify-changes`, `review-changes`.

## Layout

See [`.github/copilot-instructions.md`](.github/copilot-instructions.md) and
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the full directory map and design.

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

- `src-tauri/tia-bridge/TiaBridge.cs` is compiled on the computer of the user with the compiler of .NET Framework: C# 5
  only. It has to compile against V17, V18 and V19; newer parts stand in `#if V18` / `#if V19`. An installed V19 has
  all three under `PublicAPI`.
- Every change of it makes TIA Portal ask for access again.
- Tests against a real TIA Portal are `#[ignore]`d: `tia_lab_*` in `src-tauri/src/tia/tests.rs`, set up by
  environment variables, for example
  `TIA_FILE=<copy.ap19> TIA_OUT=<folder> TIA_WHAT=sums,safety cargo test --lib tia_lab_tools -- --ignored --nocapture`.
- Values are told as Openness gives them. A unit that is not documented is not added.
- New Tauri commands are registered in `src-tauri/src/lib.rs` and in the list of `src-tauri/src/commands/tests.rs`.
