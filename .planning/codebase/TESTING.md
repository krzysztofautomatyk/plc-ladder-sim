---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
# Testing Patterns

**Analysis Date:** 2026-12-24

## Test Framework

**Frontend runner:**
- Vitest (`^4.1.10` in `package.json` devDependencies)
- Config: `vitest.config.ts`
  - `include: ["src/**/*.{test,spec}.ts"]`
  - `environment: "node"` (no DOM; Svelte components are not unit-tested)
  - Coverage provider: `v8`, reporters `text-summary` and `lcov`

**Backend runner:**
- Built-in Rust test harness (`cargo test`), crate `plc-ladder-sim` (lib name `plc_ladder_sim_lib`) in `src-tauri/Cargo.toml`.
- No external test crates detected beyond the standard `#[test]` attribute; deterministic LCG is used for fuzz-style tests.

**Assertion library:**
- Frontend: Vitest `expect` (`describe`, `it`, `expect` imported from `"vitest"`).
- Backend: standard `assert!`, `assert_eq!`, and `Result`/`Option` checks.

**Run Commands:**
```bash
npm run test               # Vitest run (vitest run)
npm run test:watch         # Vitest watch mode
npm run test:coverage      # Vitest with v8 coverage (scoped by vitest.config.ts)

cd src-tauri && cargo test --all-features   # Rust unit tests
cd src-tauri && cargo llvm-cov              # Rust coverage (CI uses cargo llvm-cov)
cd src-tauri && cargo clippy --all-targets --all-features -- -D warnings
cd src-tauri && cargo fmt --all -- --check
```

Quality gates (from `AGENTS.md` and `.github/copilot-instructions.md`): frontend `npm run build`, `npm run test`, `npm run check` all green; Rust fmt, clippy and test all green. CI additionally runs `cargo audit` and `cargo llvm-cov`.

## Test File Organization

**Frontend location:** co-located with the pure module under test.
- `src/features/ladder/lib/*.test.ts` (addressFormat, ladderEdit, ladderLayout, ladderMove, memoryRead, shortcuts, strokeColors)
- `src/features/ladder/elements/_shared/id.test.ts`
- `src/shared/lib/*.test.ts` (demoProgram, waterTankProgram, waterTankModbusMap, waterTankModbusMapExport)

Total frontend test files: 12.

**Backend location:** inline `#[cfg(test)] mod tests { ... }` at the bottom of each module, not in a separate `tests/` directory.
- `src-tauri/src/plc/engine.rs` (scan semantics, timers, counters, edges, OR seal-in, parallel groups, fuzz no-panic test)
- `src-tauri/src/plc/compiler.rs`
- `src-tauri/src/plc/memory.rs`
- `src-tauri/src/plc/symbols.rs`
- `src-tauri/src/plc/modbus_map.rs`
- `src-tauri/src/plc/modbus.rs`
- `src-tauri/src/plc/memconfig.rs`
- `src-tauri/src/audit.rs`
- `src-tauri/src/logbuf.rs`

Total `#[test]` functions in `src-tauri/src`: 69. Test-bearing files: 10 (the list above, minus any without `#[test]`).

**Naming:**
- Frontend: `<moduleName>.test.ts` matching the source file base name.
- Backend: test functions named for the behaviour asserted (snake_case sentence form).

**Structure:**
```
src/features/ladder/lib/
├── ladderEdit.ts
└── ladderEdit.test.ts
src-tauri/src/plc/
├── engine.rs        # ... #[cfg(test)] mod tests { ... }
└── compiler.rs      # ... #[cfg(test)] mod tests { ... }
```

## Test Structure

**Frontend suite organization (example from `src/features/ladder/lib/ladderEdit.test.ts`):**
```typescript
import { describe, it, expect } from "vitest";
import { insertBeforeCoils, isCoilNode, makeParallelGroup } from "./ladderEdit";
import type { LadderElement, RungNode } from "../../../shared/lib/types";

const contact = (id: string, index = 0): LadderElement => ({
  type: "contact_no",
  id,
  address: { area: "discrete", index },
});
const coil = (id: string): LadderElement => ({
  type: "coil",
  id,
  address: { area: "coil", index: 0 },
});

describe("insertBeforeCoils", () => {
  it("inserts contacts before the output coil", () => {
    const nodes: RungNode[] = [contact("a"), coil("q")];
    const out = insertBeforeCoils(nodes, contact("b"));
    expect(out.map((n) => n.id)).toEqual(["a", "b", "q"]);
  });
});
```

**Patterns:**
- One `describe` per exported function; `it` titles state the expected behaviour in plain English.
- Local factory helpers (`contact`, `coil`, `makeParallelGroup`) build fixtures inline; no shared fixture files.
- Id uniqueness is checked with a loop of 1000 generated values (`id.test.ts`).

**Backend suite organization (example style from `src-tauri/src/plc/engine.rs`):**
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::plc::compiler::{compile, demo_program, Address, LadderElement, LadderProgram, Rung};

    fn run_n(engine: &PlcEngine, n: u32, cycle_ms: u32) { /* drives scan N times */ }

    #[test]
    fn divide_by_zero_faults() { /* asserts FAULT/STOP via ScanError */ }
}
```

**Patterns:**
- Helper `run_n(...)` executes N scans with fresh timer/counter/edge maps (`HashMap::new()`).
- Use `use super::*;` to reach private items.
- Assert on process-image values from `PlcMemory` after scans.

**Setup/teardown:** none beyond constructing fresh engine/memory per test. No global fixtures.

## Mocking

**Frontend:**
- No mocking library is wired in; `vi.mock` / `vi.fn` are not used in the current tests.
- Backend boundary is avoided by design: `src/shared/lib/api.ts` already provides a browser mock (`mockInvoke`) used at runtime when Tauri is absent. Prefer testing pure modules over mocking IPC.

**Backend:**
- No mock crate. Dependencies are exercised directly; `PlcMemory` is constructed in-process.
- Modbus behaviour is tested against in-memory structures (`modbus_map.rs`, `modbus.rs`) rather than live sockets (verify before extending).

**What to Mock:**
- External IO only (Tauri `invoke` in frontend, if a component test is ever introduced).

**What NOT to Mock:**
- Pure ladder editing (`ladderEdit.ts`), address formatting, layout, and the Rust scan engine. Test them with real data.
- `PlcMemory` and the compiler: construct real instances.

## Fixtures and Factories

**Frontend test data:**
- Inline factories in each test file (`contact`, `coil`).
- Demo program fixture provided by production code: `src/shared/lib/demoProgram.ts`, tested in `demoProgram.test.ts`. Water tank fixtures in `src/shared/lib/waterTankProgram.ts` and `waterTankModbusMap.ts`.

**Backend test data:**
- `demo_program()` from `src-tauri/src/plc/compiler.rs` is reused as a fixture in engine tests.
- Deterministic LCG pseudo-random generator is used in fuzz tests (`fuzz_scan_never_panics` in `engine.rs`) instead of a real RNG.

**Location:**
- No dedicated fixtures directory. Fixtures live in the test module or in the demo/water-tank source modules under `src/shared/lib/`.

## Coverage

**Requirements:** No numeric threshold is enforced in `vitest.config.ts`. CI runs `cargo llvm-cov` for Rust; values are not gated in the repository config as observed.

**Frontend coverage scope** (`vitest.config.ts`):
- `src/features/ladder/lib/**/*.ts`
- `src/features/ladder/elements/_shared/id.ts`
- `src/shared/lib/demoProgram.ts`
- Excludes `src/**/*.test.ts` and `src/**/*.d.ts`.

**View Coverage:**
```bash
npm run test:coverage          # text summary + lcov in coverage/
cd src-tauri && cargo llvm-cov # Rust coverage
```

## Test Types

**Unit tests:**
- Frontend: pure TypeScript modules in `features/ladder/lib/` and `shared/lib/`.
- Backend: per-module `#[cfg(test)]` tests in `plc/` and `audit.rs`, `logbuf.rs`.

**Integration tests:**
- No separate integration test directory. Engine tests that compile a `LadderProgram` and run scans act as integration tests across compiler and engine.

**Svelte component tests:**
- Not used. `.github/instructions/frontend.instructions.md` states components need a browser environment and are covered by `npm run check` and the Rust engine tests.

**E2E Tests:**
- Not used.

## Common Patterns

**Async Testing:**
- Frontend pure modules are synchronous; no async test pattern is established.
- Backend scan tests drive the engine synchronously via `run_n`; the engine runs on a Tokio task in production, so tests avoid spawning it.

**Error Testing (Rust):**
```rust
#[test]
fn divide_by_zero_faults() {
    // Scan path returns a typed ScanError and the engine transitions to FAULT/STOP.
    // Assertion targets the engine state, never a panic.
}
```

**Error Testing (TypeScript):**
```typescript
it("treats a parallel group as a series node (not a coil)", () => {
  const group = makeParallelGroup("g", [[contact("b")]]);
  expect(isCoilNode(group)).toBe(false);
});
```

**Rules for new tests:**
- Any execution-semantics change needs a Rust test in `src-tauri/src/plc/engine.rs` or `compiler.rs`, using a deterministic scenario.
- New pure ladder logic gets a co-located `*.test.ts` file.
- Keep fuzz/no-panic coverage intact when touching the scan path.

---

*Testing analysis: 2026-12-24*
