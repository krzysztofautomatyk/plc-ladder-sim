---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
# Coding Conventions

**Analysis Date:** 2026-12-24

## Naming Patterns

**Files:**
- Svelte components: PascalCase `.svelte` files in `src/features/ladder/components/` (e.g. `LadderEditor.svelte`, `LadderNetwork.svelte`, `ElementPalette.svelte`).
- Pure TS modules: camelCase (e.g. `src/features/ladder/lib/ladderEdit.ts`, `src/shared/lib/api.ts`, `src/shared/lib/waterTankModbusMap.ts`).
- Store: `src/shared/stores/plc.svelte.ts` (`.svelte.ts` suffix enables runes outside components).
- Ladder instruction packages: kebab-case folders under `src/features/ladder/elements/` (e.g. `contact-no`, `contact-nc`, `coil-negated`, `contact-rising`, `ton`, `ctu`, `math`), each containing `definition.ts`, `glyph.svelte`, `index.ts`.
- Shared element helpers folder: `src/features/ladder/elements/_shared/` (leading underscore marks non-instruction code: `registry.ts`, `id.ts`, `types.ts`).
- Tests: co-located with the module, same base name plus `.test.ts` (e.g. `src/features/ladder/lib/ladderEdit.test.ts`, `src/shared/lib/demoProgram.test.ts`).
- Rust modules: snake_case files under `src-tauri/src/` and `src-tauri/src/plc/` (e.g. `modbus_map.rs`, `memconfig.rs`, `engine.rs`, `compiler.rs`).

**Functions (TypeScript):**
- camelCase, verb-first for operations: `insertBeforeCoils`, `updateNodeById`, `moveNodeById`, `makeParallelGroup`, `isCoilNode`, `newId`.
- Predicates prefixed `is`: `isCoilNode` in `src/features/ladder/lib/ladderEdit.ts`.
- Test factories are local `const` arrow helpers: `contact(id, index)`, `coil(id)` in `ladderEdit.test.ts`.

**Functions (Rust):**
- snake_case; Tauri commands are `pub fn` with `#[tauri::command]` in `src-tauri/src/commands.rs` (e.g. `update_program`, `load_demo_program`, `start_simulation`).
- Test function names describe behaviour in snake_case: `divide_by_zero_faults`, `or_seal_in_holds_q0`, `falling_edge_contact_fires_one_scan` (`src-tauri/src/plc/engine.rs`).

**Variables and fields:**
- TypeScript: camelCase locals; `const` by default; `as const` not required.
- Rust: snake_case fields; serde payloads keep snake_case on the wire for ladder data (e.g. `or_branches`, `parallel`, `coil_negated`) and `#[serde(tag = "type", rename_all = "snake_case")]` for enums.

**Types:**
- TypeScript types live in `src/shared/lib/types.ts` (`LadderElement`, `RungNode`, `ParallelNode`, `LadderProgram`, `CommandResult`). `ElementType` is the registry key union and excludes `"parallel"`.
- Rust: `thiserror` error enums are named `*Error` (e.g. `ScanError` in `src-tauri/src/plc/engine.rs`, error enums in `compiler.rs` and `memory.rs`).

**Element identifiers:**
- Generated via `newId(prefix)` in `src/features/ladder/elements/_shared/id.ts`, producing `<prefix>_<base36>` (e.g. `c_abc123`, `ton_k9x2`).
- Per-element display labels use the metadata key `program.metadata["lbl:<elementId>"]`.

## Code Style

**Formatting:**
- `.editorconfig` (`/Users/krzysztof/Repo/plc-ladder-sim/.editorconfig`): UTF-8, LF, final newline, trimmed trailing whitespace, spaces.
  - Default indent: 2 spaces (TS, Svelte, JSON, YAML).
  - Rust (`[*.rs]`): 4 spaces.
  - Markdown keeps trailing whitespace (`trim_trailing_whitespace = false`).
- TypeScript formatting observed: double quotes, semicolons, trailing commas in multi-line literals, arrow functions for callbacks, one-line object literals when short (see `contact` helper in `ladderEdit.test.ts`).
- No Prettier or ESLint configuration is present in the repository. `npm run check` (svelte-check) is the static gate for TS/Svelte.
- Rust formatting is owned by `cargo fmt --all` (no custom `rustfmt.toml` in `src-tauri/`); keep code fmt-clean.

**Linting:**
- Frontend: `svelte-check` via `npm run check` (`--tsconfig ./tsconfig.json`). Required state: 0 errors and 0 warnings (see `.github/instructions/frontend.instructions.md`).
- Rust: `cargo clippy --all-targets --all-features -- -D warnings`. Warnings are errors.
- `#![forbid(unsafe_code)]` is set in the crate root; do not introduce `unsafe`.

**Editor setup:**
- `.vscode/settings.json` enables Rust formatting on save (rust-analyzer) and Svelte formatter for `.svelte` files.

## Import Organization

**Order (observed):**
1. External packages (`vitest`, `svelte`, `@tauri-apps/api/*`).
2. Relative imports, parent-directory first when shared types are needed (e.g. `../../../shared/lib/types`).
3. Type-only imports are written with `import type { ... }` (see `ladderEdit.ts` and `api.ts`).

**Rust `use` order:** `crate::` / `super::` modules first, then external crates grouped by origin (`parking_lot`, `serde`, `std::...`, `tauri::...`, `tracing::...`), as in `src-tauri/src/plc/engine.rs`.

**Path Aliases:**
- None configured. Use relative imports.

## Error Handling

**Frontend:**
- Backend calls return `CommandResult<T>` (`{ ok: true, data } | { ok: false, error }`) defined in `src/shared/lib/types.ts`; callers check `ok` rather than catching exceptions.
- `src/shared/lib/api.ts` wraps `invoke` in try/catch, converting exceptions to `{ ok: false, error: msg }`, and falls back to `mockInvoke` when Tauri is not present (browser dev).
- Pure editing helpers (`src/features/ladder/lib/ladderEdit.ts`) return new arrays and do not throw on normal input.

**Backend (Rust):**
- `#[tauri::command]` functions return `CommandResult<T>` built with `ok(data)` / `err(msg)` helpers (private in `src-tauri/src/commands.rs`, lines ~37-47). Map internal errors with `CommandResult::err(e.to_string())` (see `commands.rs` ~112, ~150).
- Domain errors use `#[derive(Debug, thiserror::Error)]` enums (`src-tauri/src/plc/compiler.rs`, `src-tauri/src/plc/memory.rs`, `src-tauri/src/plc/engine.rs`).
- Scan path must never panic: user-logic faults return `ScanError` and drive the engine to FAULT/STOP. Use `checked_add` / `checked_mul` and bounds-checked `PlcMemory` accessors.
- `anyhow` is a dependency for application-level glue; prefer typed `thiserror` enums inside `plc/`.

**Anti-pattern to avoid:** introducing `unwrap()`/`expect()` or direct slice indexing with user-supplied addresses in non-test code under `src-tauri/src/plc/`.

## Logging

**Backend:**
- `tracing` macros (`info!`, `warn!`, `error!`) imported per module (e.g. `use tracing::{error, info, warn};` in `src-tauri/src/plc/engine.rs`).
- Subscriber is initialised in `src-tauri/src/lib.rs` using `tracing_subscriber` with env-filter, JSON and fmt layers; in-memory log buffer lives in `src-tauri/src/logbuf.rs`.

**Frontend:**
- Direct `console.warn` used only for mock-backend diagnostics in `src/shared/lib/api.ts` (`[mock] <cmd>`). Diagnostics UI lives in `src/features/diagnostics/LogsView.svelte`.
- Avoid adding new `console.*` calls in committed code paths beyond these.

## Comments

**File headers:**
- Rust modules open with a `//!` block describing purpose, e.g. `src-tauri/src/plc/engine.rs` (`// PLC Scan Engine — deterministic cyclic execution...`), often framed with `// ====` rules.
- TS modules open with a `/** ... */` block describing purpose and constraints (`ladderEdit.ts`, `api.ts`).

**When to comment:**
- Explain why (safety posture, determinism, bytecode/hash invariants), not what.
- Document constraints such as "display-only, does not affect compiled bytecode or program hash".

**JSDoc/TSDoc:**
- Used for module headers and occasionally for exported helpers. Not required on every function.

## Function Design

**Size:** Small pure helpers in `features/ladder/lib/`; larger orchestration (engine, compiler) lives in Rust modules.

**Parameters:** Pass explicit values; tree-manipulation helpers take `RungNode[]` and an id/node and return a new array (immutability).

**Return values:** Pure functions return new values. Backend commands return `CommandResult<T>`.

## Module Design

**Exports:** Named exports only in TS (`export function ...`, `export type ...`). No default exports observed in the pure lib modules.

**Instruction package contract:**
- `definition.ts`: pure factory (`create`), category, labels, help text. No store access.
- `glyph.svelte`: pure SVG. No store access, no click logic.
- `index.ts`: re-exports.
- Register with one line in `src/features/ladder/elements/_shared/registry.ts`.
- NO and NC are separate packages (`contact-no`, `contact-nc`).

**Rung model rules:**
- `Rung.elements` is `RungNode[]` (`LadderElement | { type: "parallel", branches }`). `Rung.or_branches` is the leading OR block.
- Edit through `src/features/ladder/lib/ladderEdit.ts` helpers, not ad-hoc array mutation in the store.
- Coils (`coil`, `coil_negated`, `coil_set`, `coil_reset`) belong on the output rail only.

**Barrel Files:**
- `src/features/ladder/elements/index.ts` and `src/features/ladder/elements/_shared/` act as barrels for the registry; individual instruction folders expose `index.ts`.

**Svelte 5:**
- Runes only (`$state`, `$derived`, `$effect`, `$props`). The store is a class with `$state` fields in `src/shared/stores/plc.svelte.ts`. Use `SvelteSet` from `svelte/reactivity` or reassign values instead of mutating plain `$state` objects for external libraries.

---

*Convention analysis: 2026-12-24*
