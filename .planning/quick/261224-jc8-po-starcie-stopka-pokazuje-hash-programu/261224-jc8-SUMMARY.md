---
phase: quick-261224-jc8
plan: 01
subsystem: ui
tags: [svelte, store, program-hash, vitest]
status: complete
requires: []
provides:
  - "Every program load path writes the backend hash and version into the store status"
affects: [footer, plc-store]
actuals:
  tokens: 1675
  tasks: 1
  commits: 0
commits: 0
plan_head_before: a77639256b2b30b808a3d17ac377f3350d075c95
plan_head_after: a77639256b2b30b808a3d17ac377f3350d075c95
key-files:
  created:
    - src/shared/stores/plc.programHash.test.ts
  modified:
    - src/shared/stores/plc.svelte.ts
key-decisions:
  - "loadWaterTank() applies the hash right after the compile error return, before seeding, because the backend already holds the new program at that point"
requirements-completed: [QUICK-261224-jc8]
coverage:
  - id: D1
    description: "Cold start, Water Tank load, Demo load, JSON import and pushProgram put the backend hash and version into the status; a rejected Water Tank keeps the previous ones"
    requirement: "QUICK-261224-jc8"
    verification:
      - kind: unit
        ref: "src/shared/stores/plc.programHash.test.ts (7 tests)"
        status: pass
    human_judgment: false
duration: not measured
completed: 2026-12-24
---

# Quick Task 261224-jc8: Program hash in the footer Summary

**The store now copies the hash and version returned by the backend into `status` on every program load, so the footer no longer keeps the hash of the previously loaded program.**

## Commits

Commits are made by the orchestrator. The executor ran no `git add` or `git commit`, because HEAD is on `main`, where the project keeps its executor branch guard on. That is why `commits` is 0 and both `plan_head_*` values are the same: the changes were uncommitted when this summary was written.

Committed afterwards by the orchestrator, in this order (RED before fix):

1. `9651c5a` - `test(261224-jc8): add failing tests for the program hash after a load`
2. `ec395d5` - `fix(261224-jc8): show the hash of the loaded program in the footer`

## Accomplishments

- Added the private helper `applyProgramInfo()` and called it from `pushProgram()`, `loadDemo()`, `loadWaterTank()` and `importJsonFile()`.
- Added 7 store tests with a different hash per backend call, comparing the whole status object.

## TDD Record

- **RED** (store unchanged): `Tests  5 failed | 2 passed (7)`. All five failures were on the status assertion, with `startup-hash` / `0.0.1` received. The two passing cases were `pushProgram()` and the rejected Water Tank.
- **GREEN**: `Tests  7 passed (7)`.

The RED run happened in the working tree only; no RED commit existed at the time.

## Verification

The full verify block of the plan ran in one chain; every step exited 0.

| Check | Result |
|-------|--------|
| `npm run test -- src/shared/stores/plc.programHash.test.ts` | 1 file, 7 passed |
| `npm run build` | built, 219 modules transformed, no warnings |
| `npm run test` | 16 files, 170 passed |
| `npm run check -- --fail-on-warnings` | 412 files, 0 errors, 0 warnings |
| `cargo fmt --all -- --check` | clean, no output |
| `cargo clippy --all-targets --all-features -- -D warnings` | finished with no warnings |
| `cargo test --all-features` | 116 passed, 0 failed; the two other targets have 0 tests |
| `grep -c 'applyProgramInfo(res.data)'` | 4 |

Tracer gate: the verify block passed end to end. There is no expansion task in this plan.

The optional manual check in the real application (hash in the footer unchanged after RUN) was not run.

## Deviations from Plan

No code deviations. The commit steps of the plan were not executed, as instructed by the orchestrator.

`STATE.md` and `ROADMAP.md` were not updated, as instructed.

## Follow-up (not part of this task)

When the backend rejects an import and the client-side parse succeeds, `importJsonFile()` replaces the error message from a failed `pushProgram()` with "Imported program (client parse)", so the user does not see that the backend refused the program.

## Known Stubs

None.

## Self-Check: PASSED

- `src/shared/stores/plc.programHash.test.ts` exists (untracked).
- `src/shared/stores/plc.svelte.ts` is modified (11 insertions, 7 deletions).
- No commit hashes to check; commits are made by the orchestrator.
