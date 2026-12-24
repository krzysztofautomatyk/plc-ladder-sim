<!-- GSD:project-start source:PROJECT.md -->

## Project

**PLC Ladder Simulator Pro**

Desktopowy edytor i symulator LAD (Ladder Diagram) działający w czasie rzeczywistym, z wbudowanym slave'em Modbus TCP. Narzędzie szkoleniowe i laboratoryjne (Tauri v2, rdzeń w Rust, UI w Svelte 5). Nie jest certyfikowanym sterownikiem bezpieczeństwa.

Obecny etap to utwardzenie istniejącej aplikacji, bez dodawania nowych funkcji.

**Core Value:** Zachowanie symulatora jest przewidywalne także wtedy, gdy coś zawodzi: błąd prowadzi do znanego, bezpiecznego stanu i nie przechodzi po cichu.

### Constraints

- **Bezpieczeństwo**: ścieżka skanu nigdy nie panikuje; błędy wracają jako `ScanError` — reguła z `AGENTS.md` (release ma `panic = "abort"`)
- **Bezpieczeństwo**: nie osłabiać domyślnych ustawień (localhost, zapis Modbus wyłączony, CSP, minimalne uprawnienia Tauri)
- **Testy**: każda zmiana semantyki wykonania ma test w Rust
- **Jakość**: definicja ukończenia jak w CI — build, vitest, svelte-check 0/0, `cargo fmt`, `clippy -D warnings`, `cargo test`
- **Tech stack**: bez zmiany stosu (Tauri 2, Rust, Svelte 5)

<!-- GSD:project-end -->

<!-- GSD:stack-start source:codebase/STACK.md -->

## Technology Stack

## Languages

- Rust (edition 2021, `rust-version = "1.88"`) - backend core: scan engine, bytecode compiler, process image, Modbus TCP slave, audit chain. Sources in `src-tauri/src/` and `src-tauri/src/plc/`. Crate `plc-ladder-sim` (lib `plc_ladder_sim_lib`) defined in `src-tauri/Cargo.toml`.
- TypeScript (`typescript` 5.9.3 in lockfile) - frontend logic. Sources in `src/`, config `tsconfig.json` (`strict: true`, `checkJs: true`, `types: ["vite/client", "node"]`).
- Svelte 5 (runes, `compilerOptions.runes: true`) - UI components in `src/` (entry `src/main.ts`, root `src/app/App.svelte`).
- HTML/CSS - `index.html` (Vite entry), `src/app/app.css`.
- JSON - program export/import (`export_program_json` / `import_program_json` in `src-tauri/src/commands.rs`), audit trail stored as JSON Lines.
- PLC program/bytecode artifacts under `programs/` (repo-local ladder program files; see `programs/` directory).

## Runtime

- Desktop application via Tauri v2 (WebView host + Rust process). Frontend runs in the system WebView (WebKit on macOS/Linux, WebView2 on Windows).
- Frontend-only dev mode in a browser at `http://localhost:1500` with mock backend (`npm run dev`).
- Node.js: local toolchain observed v26.15.1; CI uses Node `20` in `.github/workflows/ci.yml` (`actions/setup-node@v4`) and `lts/*` in `.github/workflows/copilot-setup-steps.yml`. Docs require Node 20+ LTS (`docs/SETUP.md`).
- Rust: local toolchain observed cargo/rustc 1.97.1. CI uses `dtolnay/rust-toolchain@stable`. Minimum declared `rust-version` is 1.88. No `rust-toolchain` pin file present.
- npm - `package-lock.json` present (lockfileVersion 3). Install with `npm ci`.
- Cargo - `src-tauri/Cargo.lock` present. Crate is in `src-tauri/`, not at repo root.
- Lockfiles: present for both ecosystems.

## Frameworks

- Tauri 2 (`tauri` 2.11.5 in `src-tauri/Cargo.lock`; `@tauri-apps/api` 2.11.1 and `@tauri-apps/cli` 2.11.4 in `package-lock.json`) - desktop shell, IPC commands, window management. Config: `src-tauri/tauri.conf.json` (identifier `com.plc-ladder-sim.pro`, window 1440x900, min 1024x700).
- Svelte 5.56.6 with `@sveltejs/vite-plugin-svelte` ^5.0.3 - frontend UI. Config: `svelte.config.js` (`vitePreprocess`).
- tokio 1.53.0 (`features = ["full"]`) - async runtime for the Modbus server and the scan task.
- Vitest 4.1.10 - frontend unit tests, `src/**/*.{test,spec}.ts`, environment `node`. Config: `vitest.config.ts`. Coverage via `@vitest/coverage-v8` ^4.1.10 (scope: `src/features/ladder/lib/**`, `src/shared/lib/demoProgram.ts`).
- Rust built-in test harness (`cargo test --all-features`), coverage via `cargo llvm-cov` in CI. Test module example: `src-tauri/src/plc/water_tank_compile_test.rs`.
- svelte-check (`svelte-check` ^4.1.4) - type/a11y checking via `npm run check`.
- Vite 6.4.3 - frontend bundler and dev server. Config: `vite.config.ts` (dev port `1500`, `strictPort: true`, build targets `safari14` / `chrome105` for Windows, `envPrefix: ["VITE_", "TAURI_"]`).
- tauri-build 2 (build-dependency) - `src-tauri/build.rs`.
- esbuild (through Vite) for minification in production.
- TypeScript 5.9.3 - `tsconfig.json` extends `@tsconfig/svelte` ^5.0.4.
- `tokio-modbus` is the server-side Modbus library (see Key Dependencies).

## Key Dependencies

- `tauri` 2.x - desktop framework and IPC (`#[tauri::command]` handlers in `src-tauri/src/commands.rs`, registered in `src-tauri/src/lib.rs`).
- `tokio-modbus` 0.16.1 (`default-features = false`, feature `tcp-server`) - Modbus TCP slave, used in `src-tauri/src/plc/modbus.rs` and `src-tauri/src/plc/modbus_map.rs`.
- `tokio` 1.53.0 - async runtime, `oneshot` channels and TCP listener.
- `serde` 1 / `serde_json` 1 - serialization for IPC payloads and program JSON.
- `sha2` 0.10.9 + `hex` 0.4 - SHA-256 hash chain for the audit trail (`src-tauri/src/audit.rs`).
- `parking_lot` 0.12, `dashmap` 6, `once_cell` 1 - shared state and locks.
- `thread-priority` 1 - scan thread priority control.
- `bincode` 1, `byteorder` 1 - bytecode serialization (`export_program_bytecode` / `import_program_bytecode`).
- `chrono` 0.4 (serde), `uuid` 1 (v4, serde) - timestamps and IDs in audit entries and symbols.
- `thiserror` 2, `anyhow` 1 - error types (typed `ScanError` for scan faults).
- `tracing` 0.1, `tracing-subscriber` 0.3 (env-filter, json, fmt), `tracing-appender` 0.2 - logging; in-app log buffer in `src-tauri/src/logbuf.rs`.
- `futures` 0.3.
- `@tauri-apps/api` ^2.2.0 (runtime dependency) - `invoke` from `@tauri-apps/api/core` and `listen` from `@tauri-apps/api/event`, wrapped in `src/shared/lib/api.ts`.
- `svelte` ^5.19.0, `vite` ^6.0.7, `vitest` ^4.1.10, `svelte-check` ^4.1.4, `typescript` ^5.7.3.
- `@types/node` ^26.1.1 (dev).
- `@tauri-apps/cli` ^2.2.0 (dev) - `tauri dev` / `tauri build` (`package.json` scripts `tauri:dev`, `tauri:build`).
- `tauri-build` 2 - build script.
- No Tauri plugins are declared (`tauri-plugin-*` absent from `src-tauri/Cargo.toml`); `src-tauri/tauri.conf.json` has `"plugins": {}`.
- `cargo-audit` (CI job `supply-chain` in `.github/workflows/ci.yml`).
- `cargo-llvm-cov` (CI job `coverage`).
- Dependabot - `.github/dependabot.yml`.

## Configuration

- No runtime secrets or required `.env` file detected. `.gitignore` excludes `.env`, `.env.*` (except `.env.example`), `*.pem`, `*.key`, `secrets/`.
- Optional environment variables (`docs/SETUP.md`):
- Audit trail location is resolved at runtime from Tauri `app_data_dir()` (`src-tauri/src/lib.rs`), file `audit_trail.jsonl`.
- `vite.config.ts` - frontend build and dev server.
- `svelte.config.js` - Svelte preprocessing and runes.
- `tsconfig.json` - strict TypeScript.
- `vitest.config.ts` - unit tests and coverage scope.
- `src-tauri/tauri.conf.json` - app identity, window, bundle (targets `all`, category `DeveloperTool`), CSP.
- `src-tauri/build.rs` - Tauri build hook.
- `src-tauri/Cargo.toml` - release profile: `lto = true`, `codegen-units = 1`, `opt-level = 3`, `strip = true`, `panic = "abort"`; dev profile `opt-level = 1`.
- `.editorconfig`, `.gitattributes`, `.vscode/` - editor and line-ending settings.
- Content Security Policy (`src-tauri/tauri.conf.json`): `default-src 'self'`; `connect-src 'self' ipc: http://ipc.localhost`; `script-src 'self'`; `style-src 'self' 'unsafe-inline'`.
- Tauri capabilities: `src-tauri/capabilities/` (identifier `default`, window `main`, permissions `core:default`, `core:event:default`, `core:window:default`).
- Safety/security posture: `#![forbid(unsafe_code)]` in `src-tauri/src/lib.rs` and `src-tauri/src/main.rs`.

## Platform Requirements

- Rust toolchain (rustup, >= 1.88 per `docs/SETUP.md`).
- Node.js 20+ LTS with npm.
- Tauri system dependencies:
- Default Modbus port `5020` on `127.0.0.1` (non-privileged; see `docs/MODBUS.md`).
- Desktop installers built by Tauri bundler: macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`), Ubuntu 22.04, Windows (`.github/workflows/release.yml`, matrix at lines 23-29).
- Artifacts: `src-tauri/target/release/bundle/` locally; release process in `docs/RELEASES.md`.
- Builds are unsigned open-source builds (see `docs/SETUP.md` troubleshooting).

<!-- GSD:stack-end -->

<!-- GSD:conventions-start source:CONVENTIONS.md -->

## Conventions

## Naming Patterns

- Svelte components: PascalCase `.svelte` files in `src/features/ladder/components/` (e.g. `LadderEditor.svelte`, `LadderNetwork.svelte`, `ElementPalette.svelte`).
- Pure TS modules: camelCase (e.g. `src/features/ladder/lib/ladderEdit.ts`, `src/shared/lib/api.ts`, `src/shared/lib/waterTankModbusMap.ts`).
- Store: `src/shared/stores/plc.svelte.ts` (`.svelte.ts` suffix enables runes outside components).
- Ladder instruction packages: kebab-case folders under `src/features/ladder/elements/` (e.g. `contact-no`, `contact-nc`, `coil-negated`, `contact-rising`, `ton`, `ctu`, `math`), each containing `definition.ts`, `glyph.svelte`, `index.ts`.
- Shared element helpers folder: `src/features/ladder/elements/_shared/` (leading underscore marks non-instruction code: `registry.ts`, `id.ts`, `types.ts`).
- Tests: co-located with the module, same base name plus `.test.ts` (e.g. `src/features/ladder/lib/ladderEdit.test.ts`, `src/shared/lib/demoProgram.test.ts`).
- Rust modules: snake_case files under `src-tauri/src/` and `src-tauri/src/plc/` (e.g. `modbus_map.rs`, `memconfig.rs`, `engine.rs`, `compiler.rs`).
- camelCase, verb-first for operations: `insertBeforeCoils`, `updateNodeById`, `moveNodeById`, `makeParallelGroup`, `isCoilNode`, `newId`.
- Predicates prefixed `is`: `isCoilNode` in `src/features/ladder/lib/ladderEdit.ts`.
- Test factories are local `const` arrow helpers: `contact(id, index)`, `coil(id)` in `ladderEdit.test.ts`.
- snake_case; Tauri commands are `pub fn` with `#[tauri::command]` in `src-tauri/src/commands.rs` (e.g. `update_program`, `load_demo_program`, `start_simulation`).
- Test function names describe behaviour in snake_case: `divide_by_zero_faults`, `or_seal_in_holds_q0`, `falling_edge_contact_fires_one_scan` (`src-tauri/src/plc/engine.rs`).
- TypeScript: camelCase locals; `const` by default; `as const` not required.
- Rust: snake_case fields; serde payloads keep snake_case on the wire for ladder data (e.g. `or_branches`, `parallel`, `coil_negated`) and `#[serde(tag = "type", rename_all = "snake_case")]` for enums.
- TypeScript types live in `src/shared/lib/types.ts` (`LadderElement`, `RungNode`, `ParallelNode`, `LadderProgram`, `CommandResult`). `ElementType` is the registry key union and excludes `"parallel"`.
- Rust: `thiserror` error enums are named `*Error` (e.g. `ScanError` in `src-tauri/src/plc/engine.rs`, error enums in `compiler.rs` and `memory.rs`).
- Generated via `newId(prefix)` in `src/features/ladder/elements/_shared/id.ts`, producing `<prefix>_<base36>` (e.g. `c_abc123`, `ton_k9x2`).
- Per-element display labels use the metadata key `program.metadata["lbl:<elementId>"]`.

## Code Style

- `.editorconfig` (`/Users/krzysztof/Repo/plc-ladder-sim/.editorconfig`): UTF-8, LF, final newline, trimmed trailing whitespace, spaces.
- TypeScript formatting observed: double quotes, semicolons, trailing commas in multi-line literals, arrow functions for callbacks, one-line object literals when short (see `contact` helper in `ladderEdit.test.ts`).
- No Prettier or ESLint configuration is present in the repository. `npm run check` (svelte-check) is the static gate for TS/Svelte.
- Rust formatting is owned by `cargo fmt --all` (no custom `rustfmt.toml` in `src-tauri/`); keep code fmt-clean.
- Frontend: `svelte-check` via `npm run check` (`--tsconfig ./tsconfig.json`). Required state: 0 errors and 0 warnings (see `.github/instructions/frontend.instructions.md`).
- Rust: `cargo clippy --all-targets --all-features -- -D warnings`. Warnings are errors.
- `#![forbid(unsafe_code)]` is set in the crate root; do not introduce `unsafe`.
- `.vscode/settings.json` enables Rust formatting on save (rust-analyzer) and Svelte formatter for `.svelte` files.

## Import Organization

- None configured. Use relative imports.

## Error Handling

- Backend calls return `CommandResult<T>` (`{ ok: true, data } | { ok: false, error }`) defined in `src/shared/lib/types.ts`; callers check `ok` rather than catching exceptions.
- `src/shared/lib/api.ts` wraps `invoke` in try/catch, converting exceptions to `{ ok: false, error: msg }`, and falls back to `mockInvoke` when Tauri is not present (browser dev).
- Pure editing helpers (`src/features/ladder/lib/ladderEdit.ts`) return new arrays and do not throw on normal input.
- `#[tauri::command]` functions return `CommandResult<T>` built with `ok(data)` / `err(msg)` helpers (private in `src-tauri/src/commands.rs`, lines ~37-47). Map internal errors with `CommandResult::err(e.to_string())` (see `commands.rs` ~112, ~150).
- Domain errors use `#[derive(Debug, thiserror::Error)]` enums (`src-tauri/src/plc/compiler.rs`, `src-tauri/src/plc/memory.rs`, `src-tauri/src/plc/engine.rs`).
- Scan path must never panic: user-logic faults return `ScanError` and drive the engine to FAULT/STOP. Use `checked_add` / `checked_mul` and bounds-checked `PlcMemory` accessors.
- `anyhow` is a dependency for application-level glue; prefer typed `thiserror` enums inside `plc/`.

## Logging

- `tracing` macros (`info!`, `warn!`, `error!`) imported per module (e.g. `use tracing::{error, info, warn};` in `src-tauri/src/plc/engine.rs`).
- Subscriber is initialised in `src-tauri/src/lib.rs` using `tracing_subscriber` with env-filter, JSON and fmt layers; in-memory log buffer lives in `src-tauri/src/logbuf.rs`.
- Direct `console.warn` used only for mock-backend diagnostics in `src/shared/lib/api.ts` (`[mock] <cmd>`). Diagnostics UI lives in `src/features/diagnostics/LogsView.svelte`.
- Avoid adding new `console.*` calls in committed code paths beyond these.

## Comments

- Rust modules open with a `//!` block describing purpose, e.g. `src-tauri/src/plc/engine.rs` (`// PLC Scan Engine — deterministic cyclic execution...`), often framed with `// ====` rules.
- TS modules open with a `/** ... */` block describing purpose and constraints (`ladderEdit.ts`, `api.ts`).
- Explain why (safety posture, determinism, bytecode/hash invariants), not what.
- Document constraints such as "display-only, does not affect compiled bytecode or program hash".
- Used for module headers and occasionally for exported helpers. Not required on every function.

## Function Design

## Module Design

- `definition.ts`: pure factory (`create`), category, labels, help text. No store access.
- `glyph.svelte`: pure SVG. No store access, no click logic.
- `index.ts`: re-exports.
- Register with one line in `src/features/ladder/elements/_shared/registry.ts`.
- NO and NC are separate packages (`contact-no`, `contact-nc`).
- `Rung.elements` is `RungNode[]` (`LadderElement | { type: "parallel", branches }`). `Rung.or_branches` is the leading OR block.
- Edit through `src/features/ladder/lib/ladderEdit.ts` helpers, not ad-hoc array mutation in the store.
- Coils (`coil`, `coil_negated`, `coil_set`, `coil_reset`) belong on the output rail only.
- `src/features/ladder/elements/index.ts` and `src/features/ladder/elements/_shared/` act as barrels for the registry; individual instruction folders expose `index.ts`.
- Runes only (`$state`, `$derived`, `$effect`, `$props`). The store is a class with `$state` fields in `src/shared/stores/plc.svelte.ts`. Use `SvelteSet` from `svelte/reactivity` or reassign values instead of mutating plain `$state` objects for external libraries.

<!-- GSD:conventions-end -->

<!-- GSD:architecture-start source:ARCHITECTURE.md -->

## Architecture

## System Overview

```text

```

## Pattern Overview

- Thin IPC boundary: every backend command returns `CommandResult<T>`
- Compile-then-run: the ladder JSON (`LadderProgram`) is compiled to bytecode
- Shared state via `Arc<PlcMemory>`; the engine, Modbus service, and UI snapshot
- Deterministic scan with a documented refinement: inputs (I, IW) are captured
- Security posture is part of the architecture: Modbus off by default and

## Layers

- Purpose: Application frame, left navigation tree, view switching.
- Location: `src/app/`, `src/main.ts`
- Contains: `App.svelte` (view switch by `plc.view`), `app.css`.
- Depends on: `src/shared/stores/plc.svelte.ts`, all `src/features/*` views.
- Used by: Entry only.
- Purpose: One folder per UI area.
- Location: `src/features/{ladder,watch,symbols,modbus,memory,audit,diagnostics,docs}/`
- Contains: Svelte views/components and pure TypeScript helpers.
- Depends on: `src/shared/`, `src/features/ladder/elements/` (ladder only).
- Used by: `src/app/App.svelte`.
- Purpose: State, IPC, types, demo/sample program builders.
- Location: `src/shared/stores/`, `src/shared/lib/`
- Contains: `plc.svelte.ts` (`PlcStore` class, ~1090 lines), `api.ts` (invoke
- Depends on: Tauri JS API (`@tauri-apps/api/core`, `@tauri-apps/api/event`).
- Used by: All features.
- Purpose: Edit the rung tree without UI coupling.
- Location: `src/features/ladder/lib/` (`ladderEdit.ts`, `ladderMove.ts`,
- Depends on: `shared/lib/types.ts`.
- Used by: `shared/stores/plc.svelte.ts`, ladder components.
- Rule: `Rung.elements` is `RungNode[]` (elements plus inline `parallel` groups).
- Purpose: One package per IEC instruction (`definition.ts`, `glyph.svelte`,
- Location: `src/features/ladder/elements/<name>/`, registry in
- Depends on: `shared/lib/types.ts`.
- Used by: `createElement` used from the store, palette and host components.
- Purpose: Tauri IPC handlers that validate input and delegate.
- Location: `src-tauri/src/commands.rs`, registered in `src-tauri/src/lib.rs`
- Contains: `AppState` struct (`commands.rs`) managed via `app.manage` in `lib.rs`.
- Depends on: every `plc::*` module and `audit`.
- Purpose: Compile and execute the ladder program, own the process image.
- Location: `src-tauri/src/plc/`
- Contains: `compiler.rs` (AST `LadderElement`/`Instruction` → `CompiledProgram`,
- Depends on: `tokio-modbus`, `parking_lot`, `sha2`, `serde`.
- `src-tauri/src/audit.rs`: `AuditTrail` hash chain, persisted to
- `src-tauri/src/logbuf.rs`: `tracing` layer feeding an in-memory ring buffer

## Data Flow

### Program load and compile

### Scan cycle (runtime)

### Modbus TCP exposure

### Audit flow

- Backend: `Arc<PlcMemory>` with per-area locks; `snapshot()` locks all areas
- Frontend: one `PlcStore` instance (`plc` export of `plc.svelte.ts`) using Svelte

## Key Abstractions

- Purpose: Persisted editable ladder model (JSON import/export).
- Examples: `src/shared/lib/types.ts`, `src-tauri/src/plc/compiler.rs` (`LadderProgram` line ~210, `Rung` ~191).
- Pattern: Mirror types on both sides; Rust is the executor, TypeScript the editor.
- Purpose: Semantic model (Rust) and bytecode instructions.
- Examples: `src-tauri/src/plc/compiler.rs:75` (`LadderElement`), `:240` (`Instruction`).
- Pattern: AST lowered by `compile_elements` (`compiler.rs:433`) into flat bytecode.
- Purpose: UI descriptor for each instruction (kind, labels, help, `create()`).
- Examples: `src/features/ladder/elements/ton/definition.ts`,
- Pattern: Registry-by-folder; adding an instruction means one folder plus one
- Purpose: Typed addressing for the process image.
- Examples: `src-tauri/src/plc/memory.rs:88`, `src-tauri/src/plc/compiler.rs:14, 28`.
- Pattern: Bounds-checked accessors returning `MemoryError`; no direct indexing in
- Purpose: Decide what each Modbus address exposes and whether it is writable.
- Examples: `src-tauri/src/plc/modbus_map.rs`, `src/shared/lib/waterTankModbusMap.ts`.
- Pattern: Declarative rule table, mirrored by the frontend map view.
- Purpose: Uniform IPC result envelope.
- Examples: `src-tauri/src/commands.rs:37-44`, `src/shared/lib/types.ts`.

## Entry Points

- Location: `src-tauri/src/main.rs` (calls the library `run()`), `src-tauri/src/lib.rs::run`.
- Triggers: Launch of the Tauri binary.
- Responsibilities: Init tracing and log buffer, build `PlcMemory`, `PlcEngine`,
- Location: `index.html` → `src/main.ts` → `src/app/App.svelte`.
- Triggers: `npm run dev` on port 1500 (`vite.config.ts`). Without Tauri,
- Location: `src/main.ts`, `src/app/App.svelte`.
- Responsibilities: Mount shell, start store listeners, switch views via
- Tests are colocated inside Rust modules (`#[cfg(test)]` in `compiler.rs`,

## Architectural Constraints

- **Threading:** The scan runs on a dedicated `std::thread` (`plc/engine.rs`
- **Global state:** `LOG_STORE` static in `src-tauri/src/logbuf.rs` (`once_cell::Lazy`).
- **Circular imports:** None detected between Rust modules; the frontend has
- **Unsafe code:** Forbidden crate-wide (`#![forbid(unsafe_code)]` in `src-tauri/src/lib.rs`).
- **Dead file:** `src-tauri/src/plc/water_tank_compile_test.rs` is a one-line comment

## Anti-Patterns

### Editing rung structure directly in components

### Panicking or unchecked indexing in the scan path

### Logic in glyph components

### Doc drift: element UI location

## Error Handling

- `ScanError` (`plc/engine.rs:877`) for user-logic faults → FAULT/STOP.
- `EngineError` (`plc/engine.rs:869`), `MemoryError` (`plc/memory.rs:557`),
- Command handlers convert errors to `CommandResult::err(msg)`.
- Frontend `api.ts::invoke` returns `{ ok: false, error }` on rejected promises.

## Cross-Cutting Concerns

<!-- GSD:architecture-end -->

<!-- GSD:skills-start source:skills/ -->

## Project Skills

No project skills found. Add skills to any of: `.claude/skills/`, `.agents/skills/`, `.cursor/skills/`, `.github/skills/`, or `.codex/skills/` with a `SKILL.md` index file.
<!-- GSD:skills-end -->

<!-- GSD:workflow-start source:GSD defaults -->

## GSD Workflow Enforcement

Before using Edit, Write, or other file-changing tools, start work through a GSD command so planning artifacts and execution context stay in sync.

Use these entry points:
- `/gsd-fast` for a trivial task inline, with no subagents and no PLAN.md
- `/gsd-quick` for small fixes, doc updates, and ad-hoc tasks
- `/gsd-debug` for investigation and bug fixing
- `/gsd-execute-phase` for planned phase work

Do not make direct repo edits outside a GSD workflow unless the user explicitly asks to bypass it.
<!-- GSD:workflow-end -->

<!-- GSD:profile-start -->

## Developer Profile

> Profile not yet configured. Run `/gsd-profile-user` to generate your developer profile.
> This section is managed by `generate-claude-profile` -- do not edit manually.
<!-- GSD:profile-end -->
