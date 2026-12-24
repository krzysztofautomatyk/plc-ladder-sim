---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
# Codebase Structure

**Analysis Date:** 2026-12-24

## Directory Layout

```
plc-ladder-sim/
├── src/                        # Svelte 5 + TypeScript frontend
│   ├── main.ts                 # Frontend entry, mounts App.svelte
│   ├── app/                    # Shell (App.svelte), global CSS
│   ├── shared/                 # Cross-feature code
│   │   ├── lib/                # api.ts, types.ts, sample/demo programs, Modbus map helpers
│   │   └── stores/             # plc.svelte.ts (PlcStore)
│   └── features/               # One folder per UI area
│       ├── ladder/             # Ladder editor (components, lib, elements)
│       ├── watch/              # WatchPanel.svelte
│       ├── symbols/            # SymbolTableView.svelte
│       ├── modbus/             # ModbusConfigView, WaterTankRegisterMapView
│       ├── memory/             # MemoryView, MemoryAllocationView
│       ├── audit/              # AuditPanel.svelte
│       ├── diagnostics/        # LogsView.svelte
│       └── docs/               # MathHelpView.svelte
├── src-tauri/                  # Tauri v2 + Rust backend
│   ├── src/
│   │   ├── main.rs             # Binary entry → lib::run()
│   │   ├── lib.rs              # Tauri builder, state wiring, command registry
│   │   ├── commands.rs         # #[tauri::command] IPC handlers, AppState
│   │   ├── audit.rs            # SHA-256 audit chain + JSONL persistence
│   │   ├── logbuf.rs           # tracing layer → in-memory log buffer
│   │   └── plc/                # PLC core (compiler, engine, memory, Modbus, symbols)
│   ├── capabilities/default.json   # Minimal Tauri permissions
│   ├── icons/                  # App icons (png, icns, ico)
│   ├── build.rs
│   ├── tauri.conf.json         # Window, bundle, CSP config
│   ├── Cargo.toml / Cargo.lock
├── programs/                   # Sample ladder programs (JSON)
├── docs/                       # Architecture, Modbus, setup, release docs
├── .github/                    # CI workflows, Copilot instructions, prompts
├── .vscode/                    # Editor settings
├── index.html                  # Vite HTML entry
├── package.json / package-lock.json
├── vite.config.ts / vitest.config.ts / svelte.config.js / tsconfig.json
├── AGENTS.md / README.md / SETUP.md / CONTRIBUTING.md / SECURITY.md
└── .planning/                  # GSD planning artifacts (this directory)
```

## Directory Purposes

**`src/app/`:**
- Purpose: Application shell and global styling.
- Contains: `App.svelte` (nav tree, view switch on `plc.view`), `app.css`.
- Key files: `src/app/App.svelte`, `src/app/app.css`.

**`src/shared/lib/`:**
- Purpose: Framework-agnostic helpers and IPC types.
- Contains: `api.ts` (invoke and event wrappers, browser mock), `types.ts`
  (all shared interfaces, `AppView`, `PaletteKind`), `copyToClipboard.ts`,
  `demoProgram.ts`, `waterTankProgram.ts`, `waterTankModbusMap.ts`.
- Key files: `src/shared/lib/api.ts`, `src/shared/lib/types.ts`.

**`src/shared/stores/`:**
- Purpose: Reactive application state.
- Contains: `plc.svelte.ts` (`PlcStore` class, exported as `plc`).
- Key files: `src/shared/stores/plc.svelte.ts`.

**`src/features/ladder/`:**
- Purpose: Ladder diagram editor, the main workspace.
- Contains:
  - `components/`: `LadderEditor.svelte`, `LadderNetwork.svelte`,
    `LadderElementHost.svelte`, `LadderInsertToolbar.svelte`,
    `ElementPalette.svelte`, `ElementPropertiesDialog.svelte`, and `shared/FunctionBlockBox.svelte`.
  - `lib/`: pure logic (`ladderEdit.ts`, `ladderMove.ts`, `ladderLayout.ts`,
    `addressFormat.ts`, `memoryRead.ts`, `shortcuts.ts`, `strokeColors.ts`), each
    with a colocated `*.test.ts`.
  - `elements/`: instruction packages (see below).
  - `index.ts`: public barrel for the feature.
- Key files: `src/features/ladder/components/LadderEditor.svelte`,
  `src/features/ladder/lib/ladderEdit.ts`, `src/features/ladder/elements/index.ts`.

**`src/features/ladder/elements/`:**
- Purpose: One folder per IEC instruction.
- Contains: 17 instruction folders plus `_shared/`.
  - Contacts/coils: `contact-no`, `contact-nc`, `contact-rising`, `contact-falling`,
    `coil`, `coil-negated`, `coil-set`, `coil-reset`.
  - Timers/counters: `ton`, `tof`, `rto`, `ctu`, `ctd`.
  - Data: `math`, `move`, `compare`, `wire`.
- Each folder has `definition.ts` (kind, labels, help, `create()`), `glyph.svelte`
  (pure SVG), `index.ts`.
- `_shared/` contains `registry.ts` (central registration), `types.ts`,
  `id.ts` (+ `id.test.ts`).

**`src/features/{watch,symbols,modbus,memory,audit,diagnostics,docs}/`:**
- Purpose: Single-view feature modules. Each contains one or two `.svelte` views.
- Key files: `src/features/watch/WatchPanel.svelte`,
  `src/features/modbus/ModbusConfigView.svelte`,
  `src/features/modbus/WaterTankRegisterMapView.svelte`,
  `src/features/memory/MemoryView.svelte`, `src/features/audit/AuditPanel.svelte`,
  `src/features/diagnostics/LogsView.svelte`.

**`src-tauri/src/`:**
- Purpose: Backend crate root and IPC layer.
- Key files: `lib.rs` (command registration list), `commands.rs` (handlers, `AppState`),
  `audit.rs`, `logbuf.rs`.

**`src-tauri/src/plc/`:**
- Purpose: PLC core. `plc/README.md` documents the module responsibilities.
- Key files:
  - `compiler.rs`: ladder AST, instruction set, bytecode, program hash (`#[cfg(test)]` inside).
  - `engine.rs`: scan thread, timers, counters, `ScanError`, fuzz-style tests.
  - `memory.rs`: `PlcMemory`, process image, snapshots.
  - `memconfig.rs`: memory sizing configuration.
  - `modbus.rs`: TCP slave service and controller.
  - `modbus_map.rs`: translation matrix (Direct / BitToRegister / RegisterToBit).
  - `symbols.rs`: PLC tag table.
  - `mod.rs`: declares the eight modules above (`compiler`, `engine`, `memconfig`,
    `memory`, `modbus`, `modbus_map`, `symbols`).
  - `water_tank_compile_test.rs`: one-line placeholder, not declared in `mod.rs`.

**`programs/`:**
- Purpose: Example ladder programs for import.
- Contains: `water_tank_dual_pump.json`, `water_tank_modbus_map.json`.
- Generated: No. Committed: Yes.

**`docs/`:**
- Purpose: Human documentation.
- Key files: `docs/ARCHITECTURE.md`, `docs/MODBUS.md`, `docs/SETUP.md`,
  `docs/RELEASES.md`, `docs/AI_AGENTS.md`, `docs/WATER_TANK_*.md`.

**`.github/`:**
- Purpose: CI and AI-assistant guidance.
- Contains: `workflows/ci.yml`, `workflows/release.yml`, `workflows/copilot-setup-steps.yml`,
  `instructions/frontend.instructions.md`, `instructions/rust.instructions.md`,
  `prompts/` (`new-ladder-instruction`, `verify-changes`, `review-changes`),
  `copilot-instructions.md`, `pull_request_template.md`.

**`.planning/`:**
- Purpose: GSD planning state and codebase maps.
- Contains: `codebase/` (this document set). Currently untracked in git.
- Generated: Yes (by GSD commands). Committed: decided by the user.

## Key File Locations

**Entry Points:**
- `index.html`, `src/main.ts`, `src/app/App.svelte`: frontend.
- `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`: backend.

**Configuration:**
- `package.json`: scripts (`dev`, `build`, `check`, `test`, `tauri:dev`).
- `vite.config.ts`: dev server on port 1500, mock backend.
- `vitest.config.ts`: unit test config.
- `svelte.config.js`, `tsconfig.json`: Svelte and TS settings.
- `src-tauri/tauri.conf.json`: window, bundle, CSP.
- `src-tauri/capabilities/default.json`: minimal permissions.
- `src-tauri/Cargo.toml`: Rust dependencies (tauri 2, tokio, tokio-modbus 0.16, sha2 0.10).
- `.editorconfig`, `.gitattributes`: formatting.

**Core Logic:**
- `src-tauri/src/plc/compiler.rs`, `src-tauri/src/plc/engine.rs`, `src-tauri/src/plc/memory.rs`.
- `src-tauri/src/plc/modbus.rs`, `src-tauri/src/plc/modbus_map.rs`.
- `src/features/ladder/lib/ladderEdit.ts`, `src/shared/stores/plc.svelte.ts`.

**Testing:**
- Rust: inline `#[cfg(test)] mod tests` in `src-tauri/src/plc/*.rs`, `audit.rs`, `logbuf.rs`.
- TypeScript: colocated `*.test.ts`, for example `src/features/ladder/lib/ladderEdit.test.ts`,
  `src/shared/lib/waterTankModbusMap.test.ts`, `src/shared/lib/demoProgram.test.ts`.

## Naming Conventions

**Files:**
- Svelte components: `PascalCase.svelte` (`LadderEditor.svelte`, `WatchPanel.svelte`).
- Svelte element glyphs: `glyph.svelte` (lowercase, inside instruction folders).
- TypeScript modules: `camelCase.ts` (`ladderEdit.ts`, `plc.svelte.ts` for rune stores).
- Tests: `<module>.test.ts` colocated with source.
- Rust modules: `snake_case.rs` (`modbus_map.rs`, `memconfig.rs`).
- Sample data: `snake_case.json` in `programs/`.
- Shared Svelte-less TS in `shared/lib`: `camelCase.ts` (`waterTankModbusMap.ts`).

**Directories:**
- Feature folders: lowercase, single word (`ladder`, `modbus`, `memory`).
- Instruction folders: IEC name in lowercase with hyphens for variants
  (`contact-no`, `coil-negated`); NO and NC are separate packages.
- Private/shared helpers in `elements/`: underscore prefix (`_shared`).

**Identifiers:**
- Rust: `PascalCase` types, `snake_case` functions, Tauri commands in `snake_case`
  (`update_program`, `set_modbus_map`).
- TypeScript: `camelCase` functions, `PascalCase` types, `AppView` string union values
  in lowercase.

## Where to Add New Code

**New ladder instruction (IEC element):**
- Package: `src/features/ladder/elements/<name>/` with `definition.ts`, `glyph.svelte`, `index.ts`.
- Register: one line in `src/features/ladder/elements/_shared/registry.ts`.
- Element type and types: extend `LadderElement` in `src/shared/lib/types.ts` and
  `src-tauri/src/plc/compiler.rs` (semantics and bytecode).
- Tests: Rust test in `src-tauri/src/plc/compiler.rs` or `engine.rs` for execution
  semantics; TS test beside `definition.ts` if logic is added.
- Guide: `.github/prompts/new-ladder-instruction.prompt.md`.

**New ladder edit operation:**
- Implementation: `src/features/ladder/lib/ladderEdit.ts` (pure function).
- Test: `src/features/ladder/lib/ladderEdit.test.ts`.
- Wire to store: `src/shared/stores/plc.svelte.ts`.

**New UI view:**
- Component: `src/features/<area>/<Name>View.svelte`.
- Navigation: add an `AppView` value in `src/shared/lib/types.ts`, a nav entry and
  a branch in `src/app/App.svelte`.
- Store state and actions: `src/shared/stores/plc.svelte.ts`.

**New Tauri command:**
- Handler: `src-tauri/src/commands.rs` (return `CommandResult<T>`).
- Registration: add to `tauri::generate_handler![...]` in `src-tauri/src/lib.rs`.
- Frontend wrapper: `src/shared/lib/api.ts` plus mock branch in `mockInvoke`.
- Capability: verify `src-tauri/capabilities/default.json` is still minimal.

**New PLC runtime behaviour:**
- Memory access: `src-tauri/src/plc/memory.rs`.
- Scan semantics: `src-tauri/src/plc/engine.rs`.
- Modbus mapping: `src-tauri/src/plc/modbus_map.rs` and `src/shared/lib/waterTankModbusMap.ts`.

**New shared utility (frontend):**
- `src/shared/lib/<camelCase>.ts` with colocated `*.test.ts`.

**New Rust module:**
- File in `src-tauri/src/plc/` (or `src-tauri/src/` for non-PLC code), declared in
  `src-tauri/src/plc/mod.rs` or `lib.rs`. Undeclared files are not compiled.

## Special Directories

**`src-tauri/target/`:**
- Purpose: Cargo build output.
- Generated: Yes. Committed: No (in `.gitignore`).

**`node_modules/`:**
- Purpose: npm dependencies.
- Generated: Yes. Committed: No.

**`dist/`:**
- Purpose: Vite production output.
- Generated: Yes. Committed: No.

**`src-tauri/icons/`:**
- Purpose: Application icons for bundling.
- Generated: No (manually curated). Committed: Yes.

**`.planning/`:**
- Purpose: GSD planning and codebase maps.
- Generated: Yes. Committed: decided by the user (currently untracked).

---

*Structure analysis: 2026-12-24*
