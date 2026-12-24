---
phase: quick-261224-jg6
plan: 01
subsystem: modbus
tags: [rust, tokio, tokio-modbus, tauri, vitest]
status: complete

requires: []
provides:
  - "Disable Modbus and a port change disconnect every client"
  - "Start and port change return the real bind result; a busy port leaves the server stopped"
  - "Tests for the server lifecycle, the FC15 write gate and the store's bind error path"
affects: [modbus, commands, audit]

actuals:
  tokens: 6385   # chars/4 over `git diff c07dc1c HEAD` (25538 chars)
  tasks: 3
  commits: 5
commits: 5
plan_head_before: c07dc1c4cc919d547afd23cade63f349675521a8
plan_head_after: 3a27c35fa3ac613390afe3f3e027d2b56bff1837

tech-stack:
  added: []
  patterns:
    - "One server per named thread with its own current-thread runtime; dropping the runtime closes every client"

key-files:
  created: []
  modified:
    - src-tauri/src/plc/modbus.rs
    - src-tauri/src/commands.rs
    - src/shared/stores/plc.svelte.test.ts
    - docs/MODBUS.md

key-decisions:
  - "Stop signals the server thread and joins it, so no client or open port is left when it returns"
  - "Only the port this controller listened on last is retried (20 attempts); any other busy port fails at once"
  - "After a failed start or port change the server is stopped and enabled is false"
  - "The three lifecycle commands use #[tauri::command(async)] so waiting does not block the main thread"

requirements-completed: [QUICK-261224-jg6]

coverage:
  - id: D1
    description: "Disable Modbus and a port change disconnect every client"
    requirement: QUICK-261224-jg6
    verification:
      - kind: integration
        ref: "cargo test: stop_disconnects_every_client, port_change_disconnects_clients_and_serves_the_new_port"
        status: pass
    human_judgment: false
  - id: D2
    description: "A busy port returns an error and leaves the server stopped"
    requirement: QUICK-261224-jg6
    verification:
      - kind: integration
        ref: "cargo test: start_on_a_busy_port_returns_the_error, port_change_to_a_busy_port_returns_the_error_and_stays_stopped"
        status: pass
      - kind: unit
        ref: "src/shared/stores/plc.svelte.test.ts#busy Modbus port"
        status: pass
    human_judgment: false
  - id: D3
    description: "The FC15 write gate has a test"
    verification:
      - kind: unit
        ref: "cargo test: fc15_requires_enable_and_then_applies"
        status: pass
    human_judgment: false
  - id: D4
    description: "Behaviour in the running app: message and badge in the Modbus view, MODBUS_SET_PORT_FAILED in the audit view"
    verification: []
    human_judgment: true
    rationale: "The app was not launched; the command wiring is checked only by the compiler and clippy"

completed: 2026-12-24
---

# Quick task 261224-jg6: Modbus server stop and busy port Summary

**Disable Modbus and a port change now drop every client with the server's own Tokio runtime, and a busy port returns its bind error instead of showing "Modbus ON".**

## Tasks

| Task | Name | Commits | Files |
|------|------|---------|-------|
| 1 (tracer) | Start and stop report what happened and leave no client behind | `933f62f` (RED), `8658eba` (GREEN) | `modbus.rs`, `commands.rs` |
| 2 | FC15 write gate test | `6896748` | `modbus.rs` |
| 3 | Store error path guard and docs | `cbf8ae6`, `3a27c35` | `plc.svelte.test.ts`, `docs/MODBUS.md` |

## Evidence that the tests can fail

- **RED (Task 1):** `plc::modbus::tests` reported exactly five failures, the five tests the plan marked red (31 passed). `restart_waits_until_its_own_port_is_released` failed because `stop()` had not closed the port yet. The guard `restart_on_the_same_port_serves_again` passed.
- **FC15 gate (Task 2):** with the `allow_modbus_write` check removed from the `WriteMultipleCoils` arm, only `fc15_requires_enable_and_then_applies` failed (122 passed, 1 failed). The check was restored.
- **Store (Task 3):** with `refreshModbus()` removed from both error branches, both `busy Modbus port` cases failed (14 passed, 2 failed). `plc.svelte.ts` is identical to `c07dc1c`.

## Verification

- `npm run build`: passed
- `npm run test`: 172 passed
- `npm run check -- --fail-on-warnings`: 0 errors, 0 warnings
- `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`: clean
- `cargo test --all-features`: 123 passed (116 at `c07dc1c`)
- `plc::modbus::tests` run 100 times in a row: 0 failed runs
- Acceptance greps: `tauri::command(async)` 3, `MODBUS_SET_PORT_FAILED` 1, `os error 10048` 0, docs heading 1, `then rebuild` 0
- `Cargo.toml`, `Cargo.lock`, `package.json`, `package-lock.json`, `tauri.conf.json`: unchanged

`cargo audit` and `cargo llvm-cov` (CI) were not run.

## Deviations from Plan

No auto-fixed issues. Small choices inside the plan's wording:

- `start`, `stop` and `set_port` now take `&self` instead of `&Arc<Self>`, since nothing clones the controller any more. Command signatures are unchanged.
- `set_port` always goes through the stop path, so on a stopped server it also clears `last_error` and leaves `enabled` false.
- The log line "Modbus TCP stop requested" is gone; "shutdown signal received" and "Modbus TCP slave stopped" remain.
- `cargo clippy` and `cargo test` were run with `--locked`.
- STATE.md, ROADMAP.md and the docs commit were left to the orchestrator.

## Not part of this task

- The retry for Windows is only simulated by a test. CI runs on Ubuntu, so nobody has checked it on Windows.
- If the accept loop fails by itself, the server stops and the status is correct, but the UI learns it only at the next status refresh.
- `docs/SETUP.md` still advises changing the default port in the source.
- The optional manual check in the real app (hold port 5020, then Enable; connect with `nc`, then Disable) was not run.

## Known Stubs

None.

## Self-Check: PASSED

The four modified files exist, commits `933f62f`, `8658eba`, `6896748`, `cbf8ae6` and `3a27c35` are ancestors of HEAD, and no commit deletes a file.
