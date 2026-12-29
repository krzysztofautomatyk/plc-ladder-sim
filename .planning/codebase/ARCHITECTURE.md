> Zapis z grudnia 2026, sprzed podziału plików. Aktualna mapa: `docs/STRUCTURE.md`, zasady działania: `docs/ARCHITECTURE.md`.

---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
<!-- refreshed: 2026-12-24 -->
# Architecture

**Analysis Date:** 2026-12-24

## System Overview

```text
┌──────────────────────────────────────────────────────────────────────┐
│  Svelte 5 UI (src/)                                                   │
│  App.svelte shell → features/* (ladder, watch, symbols, modbus, …)    │
│  shared/stores/plc.svelte.ts  (single reactive PlcStore)              │
│  shared/lib/api.ts  (invoke + listen wrappers, browser mock fallback) │
└───────────────┬───────────────────────────────▲──────────────────────┘
                │ invoke("cmd", args)           │ events plc://scan-tick,
                │ → CommandResult<T>            │ plc://memory, plc://fault
┌───────────────▼───────────────────────────────┴──────────────────────┐
│  Tauri command layer (src-tauri/src/commands.rs, lib.rs)             │
│  AppState { memory, engine, audit, modbus, symbols, mem_config }     │
└───┬──────────────┬────────────────┬──────────────────┬──────────────┘
    │              │                │                  │
┌───▼─────────┐ ┌──▼───────────┐ ┌──▼──────────────┐ ┌─▼────────────────┐
│ compiler.rs │ │ engine.rs    │ │ modbus.rs       │ │ audit.rs         │
│ AST → BC    │→│ scan thread  │ │ Modbus TCP slave│ │ SHA-256 chain    │
│ + SHA-256   │ │ (std thread) │ │ (tokio runtime) │ │ + audit_trail    │
└─────────────┘ └──┬───────────┘ └──┬──────────────┘ │   .jsonl         │
                   │ read/write     │ read/write     └──────────────────┘
                ┌──▼────────────────▼──┐      ▲
                │ memory.rs PlcMemory  │◀─────┘ (mapping via modbus_map.rs)
                │ process image, locks │
                └──────────────────────┘
```

Note: `docs/ARCHITECTURE.md` describes the scan loop as a "Tokio interval". The
code in `src-tauri/src/plc/engine.rs` runs the scan on a dedicated
`std::thread` (named thread spawned around line 143), while Tokio is used for
the Modbus server (`src-tauri/src/plc/modbus.rs`).

## Pattern Overview

**Overall:** Layered desktop application (Tauri v2 shell) with a Rust
soft-PLC core and a Svelte 5 presentation layer. Communication is one-way
request/response (IPC `invoke`) plus push events for live state. Frontend holds
no PLC logic beyond editing the ladder model; compilation and execution happen
in Rust.

**Key Characteristics:**
- Thin IPC boundary: every backend command returns `CommandResult<T>`
  (`{ ok, data | error }`), defined in `src-tauri/src/commands.rs` (`ok`/`err`
  helpers near line 37) and mirrored in `src/shared/types/`.
- Compile-then-run: the ladder JSON (`LadderProgram`) is compiled to bytecode
  (`plc/compiler.rs::compile`) on `update_program`; the engine executes only the
  compiled `CompiledProgram`.
- Shared state via `Arc<PlcMemory>`; the engine, Modbus service, and UI snapshot
  all hold clones of the same `Arc`.
- Deterministic scan with a documented refinement: inputs (I, IW) are captured
  once per scan (`ScanInputImage::capture`, `plc/engine.rs`); coils, markers and
  registers are read live. See `docs/ARCHITECTURE.md` "Scan semantics".
- Security posture is part of the architecture: Modbus off by default and
  localhost-bound, writes gated, minimal Tauri capabilities
  (`src-tauri/capabilities/default.json`), `#![forbid(unsafe_code)]` in
  `src-tauri/src/lib.rs`.

## Layers

**Frontend shell:**
- Purpose: Application frame, left navigation tree, view switching.
- Location: `src/app/`, `src/main.ts`
- Contains: `App.svelte` (view switch by `plc.view`), `app.css`.
- Depends on: `src/shared/stores/plc.svelte.ts`, all `src/features/*` views.
- Used by: Entry only.

**Frontend feature modules:**
- Purpose: One folder per UI area.
- Location: `src/features/{ladder,watch,symbols,modbus,memory,audit,diagnostics,docs}/`
- Contains: Svelte views/components and pure TypeScript helpers.
- Depends on: `src/shared/`, `src/shared/ladder/elements/` (ladder only).
- Used by: `src/app/App.svelte`.

**Frontend shared layer:**
- Purpose: State, IPC, types, demo/sample program builders.
- Location: `src/shared/stores/`, `src/shared/lib/`
- Contains: `plc.svelte.ts` (`PlcStore` class, ~1090 lines), `api.ts` (invoke
  wrapper + mock fallback when `__TAURI__` is absent, plus `listenScanTick`,
  `listenMemory`, `listenFault`), `types.ts` (`AppView`, `LadderProgram`,
  `Rung`, `LadderElement`, `MemorySnapshot`, …), `waterTankProgram.ts`,
  `waterTankModbusMap.ts`, `demoProgram.ts`.
- Depends on: Tauri JS API (`@tauri-apps/api/core`, `@tauri-apps/api/event`).
- Used by: All features.

**Ladder model and editing (pure logic):**
- Purpose: Edit the rung tree without UI coupling.
- Location: `src/features/ladder/lib/` (`ladderEdit.ts`, `ladderMove.ts`,
  `ladderLayout.ts`, `addressFormat.ts`, `memoryRead.ts`, `shortcuts.ts`,
  `strokeColors.ts`).
- Depends on: `shared/lib/types.ts`.
- Used by: `shared/stores/plc.svelte.ts`, ladder components.
- Rule: `Rung.elements` is `RungNode[]` (elements plus inline `parallel` groups).
  Edits go through `ladderEdit.ts` helpers (`insertBeforeCoils`,
  `makeParallelGroup`, `updateNodeById`, …).

**Instruction packages:**
- Purpose: One package per IEC instruction (`definition.ts`, `glyph.svelte`,
  `index.ts`).
- Location: `src/shared/ladder/elements/<name>/`, registry in
  `src/shared/ladder/elements/_shared/registry.ts`.
- Depends on: `shared/lib/types.ts`.
- Used by: `createElement` used from the store, palette and host components.

**Backend command layer:**
- Purpose: Tauri IPC handlers that validate input and delegate.
- Location: `src-tauri/src/commands.rs`, registered in `src-tauri/src/lib.rs`
  (`tauri::generate_handler![...]`, about 50 commands).
- Contains: `AppState` struct (`commands.rs`) managed via `app.manage` in `lib.rs`.
- Depends on: every `plc::*` module and `audit`.

**PLC core:**
- Purpose: Compile and execute the ladder program, own the process image.
- Location: `src-tauri/src/plc/`
- Contains: `compiler.rs` (AST `LadderElement`/`Instruction` → `CompiledProgram`,
  bytecode import/export, SHA-256 program hash), `engine.rs` (`PlcEngine`,
  scan loop, timers, counters, faults as `ScanError`), `memory.rs` (`PlcMemory`,
  `MemorySnapshot`, six areas I/Q/M/R/MR/IW), `memconfig.rs`
  (`MemoryConfigStore`), `modbus.rs` (`ModbusController`, `PlcModbusService`),
  `modbus_map.rs` (`ModbusMap` translation matrix), `symbols.rs` (`SymbolTable`).
- Depends on: `tokio-modbus`, `parking_lot`, `sha2`, `serde`.

**Cross-cutting services:**
- `src-tauri/src/audit.rs`: `AuditTrail` hash chain, persisted to
  `audit_trail.jsonl` under the Tauri app data directory and verified on startup.
- `src-tauri/src/logbuf.rs`: `tracing` layer feeding an in-memory ring buffer
  (`LOG_STORE`, `once_cell::Lazy` + `parking_lot::Mutex`) exposed by `get_logs`.

## Data Flow

### Program load and compile

1. User edits ladder in `src/features/ladder/components/LadderEditor.svelte`,
   which calls store methods in `src/shared/stores/plc.svelte.ts`.
2. Store mutates the model through `src/shared/ladder/ladderEdit.ts`.
3. Store calls `api.updateProgram` (`src/shared/ipc/api.ts`), which invokes
   `update_program` (`src-tauri/src/commands.rs:80`).
4. Command calls `plc::compiler::compile` (`compiler.rs:372`), which returns a
   `CompiledProgram` with a SHA-256 `program_hash`.
5. Command calls `engine.load_program(...)`; result returned as `ProgramInfo`.

### Scan cycle (runtime)

1. `start_simulation` (`commands.rs:126`) calls `PlcEngine::start(self, app)`
   (`src-tauri/src/plc/engine.rs:132`), which spawns the scan thread.
2. Each tick: `ScanInputImage::capture` snapshots I/IW, the compiled bytecode is
   evaluated against live Q/M/R/MR, timers and counters update their status words
   (T at R2048+, C at R3072+).
3. Faults (divide-by-zero, overflow, out-of-range) return `ScanError` and drive
   the engine to FAULT/STOP. The scan path must not panic (see `AGENTS.md`).
4. Each tick emits `plc://scan-tick`; memory snapshots are emitted as
   `plc://memory`, faults as `plc://fault`.
5. Frontend listeners (`listenScanTick`, `listenMemory`, `listenFault` in
   `api.ts`) update `PlcStore` state, which drives `WatchPanel`, `LadderEditor`
   and `MemoryView`.

### Modbus TCP exposure

1. `start_modbus` (`commands.rs`) calls `ModbusController` (`modbus.rs:553`).
2. A Tokio task runs `run_server` (`modbus.rs`, spawned near line 715) with a
   `PlcModbusService` (`modbus.rs:49`) that implements `tokio-modbus` `Service`.
3. Requests are translated via `ModbusMap` (`plc/modbus_map.rs`): Direct,
   BitToRegister, RegisterToBit rules with per-rule write protection and
   Strict/SilentDrop deny modes. Reads and writes go to the shared `PlcMemory`.
4. Default bind is localhost; writes stay disabled until
   `set_modbus_write_enabled` is called.

### Audit flow

1. Operator/system actions call `AuditTrail::record(actor, action, detail, hash)`
   (`src-tauri/src/audit.rs`).
2. Each entry links to the previous SHA-256 hash and is appended to
   `audit_trail.jsonl`.
3. On boot `lib.rs` calls `audit.load_persisted()`; if the restored chain fails
   verification an `AUDIT_CHAIN_WARNING` entry is recorded.

**State Management:**
- Backend: `Arc<PlcMemory>` with per-area locks; `snapshot()` locks all areas
  together for a coherent image; `snapshot_ui()` gives the compact UI view
  (256 bits / 128 words / 32 IR).
- Frontend: one `PlcStore` instance (`plc` export of `plc.svelte.ts`) using Svelte
  5 runes; `SvelteSet` for selection sets; the store is initialized in `App.svelte`
  `onMount` (`plc.init()`) and disposed on unmount.

## Key Abstractions

**`LadderProgram` / `Rung` / `RungNode`:**
- Purpose: Persisted editable ladder model (JSON import/export).
- Examples: `src/shared/types/`, `src-tauri/src/plc/compiler.rs` (`LadderProgram` line ~210, `Rung` ~191).
- Pattern: Mirror types on both sides; Rust is the executor, TypeScript the editor.
  Per-element labels are stored in `program.metadata["lbl:<id>"]`.

**`LadderElement` → `Instruction`:**
- Purpose: Semantic model (Rust) and bytecode instructions.
- Examples: `src-tauri/src/plc/compiler.rs:75` (`LadderElement`), `:240` (`Instruction`).
- Pattern: AST lowered by `compile_elements` (`compiler.rs:433`) into flat bytecode.

**`ElementDefinition` / registry entries:**
- Purpose: UI descriptor for each instruction (kind, labels, help, `create()`).
- Examples: `src/shared/ladder/elements/ton/definition.ts`,
  `src/shared/ladder/elements/_shared/registry.ts`.
- Pattern: Registry-by-folder; adding an instruction means one folder plus one
  registry line.

**`PlcMemory` / `Address` / `MemArea`:**
- Purpose: Typed addressing for the process image.
- Examples: `src-tauri/src/plc/memory.rs:88`, `src-tauri/src/plc/compiler.rs:14, 28`.
- Pattern: Bounds-checked accessors returning `MemoryError`; no direct indexing in
  the scan path.

**`ModbusMap` rules:**
- Purpose: Decide what each Modbus address exposes and whether it is writable.
- Examples: `src-tauri/src/plc/modbus_map.rs`, `src/shared/samples/waterTankModbusMap.ts`.
- Pattern: Declarative rule table, mirrored by the frontend map view.

**`CommandResult<T>`:**
- Purpose: Uniform IPC result envelope.
- Examples: `src-tauri/src/commands.rs:37-44`, `src/shared/types/`.

## Entry Points

**Desktop app:**
- Location: `src-tauri/src/main.rs` (calls the library `run()`), `src-tauri/src/lib.rs::run`.
- Triggers: Launch of the Tauri binary.
- Responsibilities: Init tracing and log buffer, build `PlcMemory`, `PlcEngine`,
  `AuditTrail`, `ModbusMap`, `ModbusController`, `SymbolTable`,
  `MemoryConfigStore`, load demo program, record `APPLICATION_START`, register
  commands.

**Web entry (dev / UI-only):**
- Location: `index.html` → `src/main.ts` → `src/app/App.svelte`.
- Triggers: `npm run dev` on port 1500 (`vite.config.ts`). Without Tauri,
  `api.ts` returns mock responses.

**Frontend mount:**
- Location: `src/main.ts`, `src/app/App.svelte`.
- Responsibilities: Mount shell, start store listeners, switch views via
  `AppView` (`ladder`, `tags`, `modbus`, `regmap`, `math`, `audit`, `watch`,
  `logs`, `memory`, `alloc`).

**Compile-only and tests:**
- Tests are colocated inside Rust modules (`#[cfg(test)]` in `compiler.rs`,
  `engine.rs`, `memory.rs`, `modbus.rs`, `modbus_map.rs`, `symbols.rs`,
  `memconfig.rs`, `audit.rs`, `logbuf.rs`) and as `*.test.ts` files in `src/`.

## Architectural Constraints

- **Threading:** The scan runs on a dedicated `std::thread` (`plc/engine.rs`
  around line 143). Modbus runs on Tokio (`plc/modbus.rs`). Tauri commands run on
  the Tauri async runtime. `PlcMemory` is shared across these via `Arc` and locks
  (`parking_lot`). `memory.rs` has a test that spawns a writer thread (around line 638).
- **Global state:** `LOG_STORE` static in `src-tauri/src/logbuf.rs` (`once_cell::Lazy`).
  Logs are process-wide, not per `AppState`.
- **Circular imports:** None detected between Rust modules; the frontend has
  `shared/stores` importing `features/ladder/lib` and `features/ladder/elements`,
  while ladder features import `shared/lib/types.ts`. This is a two-way package
  relationship (shared store ↔ ladder feature) but no import cycle among modules
  that load each other at init time.
- **Unsafe code:** Forbidden crate-wide (`#![forbid(unsafe_code)]` in `src-tauri/src/lib.rs`).
  file and is not declared in `src-tauri/src/plc/mod.rs`, so it is not compiled.

## Anti-Patterns

### Editing rung structure directly in components

**What happens:** Components mutating `Rung.elements` or `or_branches` inline.
**Why it's wrong:** Bypasses invariants (coils only on output rail, parallel group
shape) enforced by helpers.
**Do this instead:** Use `src/shared/ladder/ladderEdit.ts` helpers and the
store methods in `src/shared/stores/plc.svelte.ts`.

### Panicking or unchecked indexing in the scan path

**What happens:** `unwrap`, `expect`, or raw `[]` indexing on memory or bytecode.
**Why it's wrong:** A panic during scan breaks the deterministic FAULT/STOP path
(`ScanError`), and `Cargo.toml` release profile uses `panic = "abort"`.
**Do this instead:** Checked arithmetic and `PlcMemory` accessors returning typed
errors, as in `src-tauri/src/plc/engine.rs` and `src-tauri/src/plc/memory.rs`.

### Logic in glyph components

**What happens:** A `glyph.svelte` file holding store access or click handlers.
**Why it's wrong:** Breaks the rule that glyphs are pure SVG and makes elements
untestable.
**Do this instead:** Put behaviour in `definition.ts` or in the feature
components (`src/features/ladder/components/`), keep `glyph.svelte` pure.

### Doc drift: element UI location

**What happens:** `src-tauri/src/plc/README.md` says element UI lives in
`src/features/ladder/components/elements/`.
**Why it's wrong:** That directory does not exist; element UI is in
`src/shared/ladder/elements/<name>/`.
**Do this instead:** Follow the registry rules in `docs/ARCHITECTURE.md`.

## Error Handling

**Strategy:** Typed errors at each layer, converted to `CommandResult` at the IPC
boundary; faults inside the scan become machine state, not exceptions.

**Patterns:**
- `ScanError` (`plc/engine.rs:877`) for user-logic faults → FAULT/STOP.
- `EngineError` (`plc/engine.rs:869`), `MemoryError` (`plc/memory.rs:557`),
  `CompileError` (`plc/compiler.rs:362`) for control-path errors.
- Command handlers convert errors to `CommandResult::err(msg)`.
- Frontend `api.ts::invoke` returns `{ ok: false, error }` on rejected promises.

## Cross-Cutting Concerns

**Logging:** `tracing` with `EnvFilter` (default `info,plc_ladder_sim_lib=debug`)
in `src-tauri/src/lib.rs`; `logbuf::layer()` mirrors events to the UI `LogsView`.

**Validation:** Compile-time validation in `compiler.rs`; address and map
validation in `modbus_map.rs` and `symbols.rs`; frontend validation in
`ladderEdit.ts` and `addressFormat.ts`.

**Authentication:** None. The app is a local single-user tool. Modbus has no auth;
protection is localhost binding and the write-enable switch.

**Audit:** SHA-256 hash chain (`src-tauri/src/audit.rs`), persisted and re-verified
on startup, exported via `export_audit_report` / `verify_audit_chain`.

---

*Architecture analysis: 2026-12-24*
