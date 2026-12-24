---
phase: quick-261224-b3u
plan: 01
subsystem: frontend-store
tags: [modbus, security-defaults, vitest]
requires: []
provides:
  - "loadWaterTank() never starts the Modbus server or enables SCADA writes"
  - "Store tests that run in Node with a stateful api mock"
affects: [modbus, water-tank]
tech-stack:
  added: []
  patterns: ["fresh store per test via vi.resetModules() and dynamic import"]
key-files:
  created:
    - src/shared/stores/plc.svelte.test.ts
  modified:
    - vitest.config.ts
    - src/shared/stores/plc.svelte.ts
    - docs/WATER_TANK_MODBUS_MAP.md
    - docs/WATER_TANK_PUMP_STATION.md
    - docs/MODBUS.md
    - docs/SETUP.md
    - .github/instructions/frontend.instructions.md
decisions:
  - "D-01..D-04 implemented as locked in the plan"
requirements: [QUICK-261224-b3u]
status: complete
actuals:
  tokens: 3400
  tasks: 2
  commits: 3
commits: 3
plan_head_before: 957b2e59d71e8c39582f55b3b03204d0b97e8784
plan_head_after: d366321
metrics:
  completed: 2026-12-24
---

# Quick Task 261224-b3u: Cold start leaves Modbus and writes off - Summary

Loading Water Tank no longer starts the Modbus server or enables SCADA writes, and the load message now reports the state read from the backend.

## Status: done

The executor's HEAD assertion (#3819) refused commits on `main`. The user approved committing on `main`, and the orchestrator created the three commits in the planned order: `3ef8184` (test, RED), `4ecc2f3` (fix), `d366321` (docs). Nothing was pushed, and `.planning/config.json` was not changed.

## What changed

- `loadWaterTank()`: removed the enable-writes call and the conditional server start. Nothing is turned off. The message shows `MB ON|OFF :<port> · writes ON|OFF`, or `Modbus status unavailable: <error>`.
- `vitest.config.ts`: added the Svelte plugin so tests can import the store.
- Docs: the user enables the server and writes; the store is testable in Node.
- Program, seeds, symbols and the HR100-150 map load as before. `applyMap`, `api.ts` and the package files are unchanged against `957b2e5`.

## Verification

- RED (before the store change): 6 failed, 1 passed. The failures were assertions, and the passing case was the delivery guard, as planned.
- GREEN: `npm run build`, `npm run test` (13 files, 111 tests), `npm run check` (0 errors, 0 warnings), `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --all-features` (99 passed) all exit 0.
- All five doc `grep` criteria match.
- Not done: the optional manual check in the real app.
- The RED commit (`3ef8184`) comes before the fix commit (`4ecc2f3`).
- The orchestrator reran every check before committing, with the same results.

## Deviations from Plan

None in the code or docs. The commits were made by the orchestrator, not the executor (see Status).

## Noticed, left alone

`README.md` (section "Demo program") and `docs/SETUP.md` step 1 still say the demo program loads at start. This is an older inaccuracy unrelated to Modbus.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: all files listed under key-files.
- FOUND: commits 3ef8184, 4ecc2f3, d366321.
