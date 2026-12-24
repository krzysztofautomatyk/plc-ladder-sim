---
phase: quick-261224-c6b
plan: 01
subsystem: modbus
tags: [modbus, security, water-tank, write-protection]
status: complete
completed: 2026-12-24
requires: []
provides:
  - "Water Tank map with six writable holding registers and no writable coil"
  - "All-or-nothing FC05/06/15/16 writes"
  - "Guarded map load and PlcStore.applyWaterTankMap()"
tech-stack:
  added: []
  patterns: ["plan-then-apply for multi-writes"]
key-files:
  created: []
  modified:
    - src/shared/lib/waterTankModbusMap.ts
    - src/shared/lib/waterTankModbusMap.test.ts
    - programs/water_tank_modbus_map.json
    - src/features/modbus/ModbusConfigView.svelte
    - src-tauri/src/plc/modbus.rs
    - docs/MODBUS.md
    - src/shared/stores/plc.svelte.ts
    - src/shared/stores/plc.svelte.test.ts
    - src/features/modbus/WaterTankRegisterMapView.svelte
    - src/app/App.svelte
    - docs/WATER_TANK_MODBUS_MAP.md
    - docs/WATER_TANK_PUMP_STATION.md
decisions:
  - "D-01 to D-06 implemented as locked in the plan"
actuals:
  tokens: 14100
  tasks: 3
  commits: 3
commits: 3
plan_head_before: d6e8725f026d9c6cebad106352e388f8f6a67808
plan_head_after: 9a9055e
---

# Quick task 261224-c6b: Water Tank map write restriction Summary

With the Water Tank map a Modbus client can now write only HR104, 105, 106, 108, 109 and 110 and no coil, a rejected write changes nothing, and a project load keeps the current map while SCADA writes are on or the Modbus status cannot be read.

The orchestrator committed the three tasks as `8f5e37b`, `2553e7c` and `9a9055e`. In a clean export of `9a9055e`, `npm run build`, `npm run test` (13 files, 126 tests) and `npm run check` (0 errors, 0 warnings) passed. The sections below describe the tree before those commits.

## Changed files and results per task

### Task 1: six writable registers (D-01, D-04)

Files: `src/shared/lib/waterTankModbusMap.ts`, `src/shared/lib/waterTankModbusMap.test.ts`, `programs/water_tank_modbus_map.json`, `src/features/modbus/ModbusConfigView.svelte`

- Red: `Tests 5 failed | 10 passed (15)` (fallback, the three read-only ranges, HR122-150).
- JSON equality test red after changing only the function: `1 failed | 14 passed (15)`; green after regenerating the file.
- Green: `13 files, 119 passed`; `svelte-check` 0 errors, 0 warnings.
- `grep -c 'przyszła rozbudowa'` prints 0.

### Task 2: all-or-nothing writes (D-05)

Files: `src-tauri/src/plc/modbus.rs`, `docs/MODBUS.md`

- Red against the old implementation: `19 passed; 11 failed; 86 filtered out` (`plc::modbus::tests`).
- Green: `cargo test --all-features` `116 passed; 0 failed`; `clippy -D warnings` and `fmt --check` clean.
- Contract test can fail: with `identity_fallback: true` in the JSON, the `water_tank_` filter gave `3 passed; 3 failed` (FC06 sweep, FC05 sweep, reads outside the map). The file was edited back (same SHA-256 as before) and gave `6 passed`. The filter also matches one compiler test.
- `modbus_map.rs` and `memory.rs` have no diff against d6e8725. `grep -c` in `docs/MODBUS.md`: `FC16` 1, `WATER_TANK_MODBUS_MAP` 1.

### Task 3: guarded load and apply (D-02, D-03, D-06)

Files: `src/shared/stores/plc.svelte.ts`, `src/shared/stores/plc.svelte.test.ts`, `src/features/modbus/WaterTankRegisterMapView.svelte`, `src/app/App.svelte`, `docs/WATER_TANK_MODBUS_MAP.md`, `docs/WATER_TANK_PUMP_STATION.md`

- Red: `12 failed | 2 passed (14)`. The 6 load tests failed on assertions. The 6 `applyWaterTankMap` tests failed with `TypeError: plc.applyWaterTankMap is not a function`.
- Green: store tests `14 passed (14)`.
- Full definition of done, run before the other session's files appeared: `npm run build` ok, Vitest `13 files, 126 passed`, `svelte-check` 0/0, `fmt --check` ok, `clippy -D warnings` ok, `cargo test` `116 passed`.
- Acceptance greps: `applyWaterTankMap` 1, `setModbusWriteEnabled(true)` 0, `IR0` 1, `HR114` 1.

## State of the shared tree at the end

The session 261224-c4d started writing after the full run. Its `src/shared/lib/api.ts` (modified), `src/shared/lib/api.test.ts` and `src/shared/stores/plc.modbus.test.ts` (both new) were in the tree at the last rerun:

- Vitest `15 files, 163 passed`, including their `plc.modbus.test.ts` (29 tests) against the store change.
- `npm run build` ok (run before `plc.modbus.test.ts` appeared).
- `npm run check` reports **1 error in their `src/shared/lib/api.test.ts` line 15** (`Mock<Procedure | Constructable>` not assignable). Not fixed here.
- The `api.ts` "no diff" criterion no longer applies (the diff is theirs).

## Deviations from the plan

1. **[Rule 1 - Bug] `coverageHint` type error.** `length` is optional in the TypeScript type and the first version gave 3 `svelte-check` errors. Fixed with `e.length ?? 1`.
2. **One contract case was red at the start.** The plan expects the contract test to be green from the start, but `water_tank_fc16_cannot_span_a_read_only_register` failed on the old code, because "R100 is unchanged" is the atomicity requirement itself. The other four contract tests were green.
3. **Save-error message wording.** The message is the one from the task action, `Błąd mapy Modbus (zapis i serwer bez zmian): <error>`. It says that the write gate and server are unchanged but does not print ON/OFF, while the must-have truth says the message "shows the real write and server state". The action and the behavior list were followed.

## Notes

- `docs/WATER_TANK_PUMP_STATION.md`: the R120-R123 rows in the holding register table (`P1_RUN_MS`, `P2_RUN_MS`, `P1_STARTS`, `P2_STARTS`) are older than the current program (R120-R127, hours/minutes/seconds and starts). Left as they are, as the plan says.
- Not run: the optional manual check in the real app.

## Known Stubs

None.

## Self-Check: PASSED

All 12 files listed above show as modified in `git status`. There are no task commits to verify.
