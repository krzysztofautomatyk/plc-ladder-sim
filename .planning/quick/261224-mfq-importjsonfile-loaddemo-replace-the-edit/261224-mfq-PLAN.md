---
phase: quick-261224-mfq
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - src/shared/stores/plc.loadFallback.test.ts
  - src/shared/stores/plc.modbus.test.ts
  - src/shared/stores/plc.svelte.ts
autonomous: true
requirements: [QUICK-261224-mfq]

estimate:
  tokens: 25000
  raw_tokens: 25000
  tasks: 1
  confidence: low

must_haves:
  truths:
    - "When the backend refuses an imported program or the demo twice, the editor keeps the program it showed before"
    - "After such a refusal the footer hash and version stay as they were and the message bar shows the backend error with the prefix 'Import failed: ' or 'Demo load failed: '"
    - "When the backend accepts the fallback program, the editor shows it, the footer shows the returned hash and version, and the message is 'Imported program (client parse)' or 'Demo program loaded'"
    - "A file that is not valid JSON leaves the program unchanged and shows the backend error"
  artifacts:
    - path: "src/shared/stores/plc.loadFallback.test.ts"
      provides: "7 store tests for both fallbacks; 6 fail without the fix"
    - path: "src/shared/stores/plc.modbus.test.ts"
      provides: "The 'Demo, backend error' case expects the new success message"
    - path: "src/shared/stores/plc.svelte.ts"
      provides: "Private helper replaceProgram(), used by both fallbacks"
      contains: "replaceProgram"
  key_links:
    - from: "src/shared/stores/plc.svelte.ts"
      to: "src/shared/lib/api.ts"
      via: "replaceProgram() awaits api.updateProgram(candidate) and assigns this.program only when res.ok"
    - from: "src/shared/stores/plc.svelte.ts"
      to: "src/app/App.svelte"
      via: "plc.message in the toolbar and status.program_hash in the footer"
    - from: "src/shared/stores/plc.loadFallback.test.ts"
      to: "src/shared/stores/plc.svelte.ts"
      via: "dynamic import of a fresh store with ../lib/api mocked by vi.mock"
---

<objective>
The fallbacks in `importJsonFile()` and `loadDemo()` replace the program in the editor only after the backend accepts it, and a refusal stays visible.

Purpose: today, when the backend refuses a program, the editor still shows it, although the backend holds another one. An import also covers the error with "Imported program (client parse)". That breaks the core value: errors must not pass silently.
Output: a new store test file, one updated expectation in an existing test, and the fix in the store.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@AGENTS.md
@src/shared/stores/plc.programHash.test.ts

In `src/shared/stores/plc.svelte.ts` only these parts matter: `applyProgramInfo()` and `pushProgram()` (lines 201-218), `loadDemo()` (line 430), `importJsonFile()` (line 549) and `normalizeProgram()` (line 1116).

Checked while planning on a scratch copy of the frontend at `f010e1b`, with the tests and the fix below. Do not research it again:

- `api.updateProgram()` never throws; `src/shared/lib/api.ts` turns exceptions into `{ ok: false, error }`. `data` and `error` in `CommandResult` may be missing or null.
- `src/shared/stores/plc.modbus.test.ts` pins the old demo fallback message in the case "Demo, backend error": `/^Program loaded · 3 instr/`. The new message makes its 4 tests fail, so this expectation has to change.
- The same file pins the message for an unparseable file as exactly `import refused`. That message therefore stays without a prefix.
- Without the fix: 10 failed and 169 passed (6 failures in the new file, 4 in `plc.modbus.test.ts`). With the fix: 179 passed in 17 files, svelte-check 0 errors and 0 warnings, build ok.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: A refused import or demo leaves the editor in step with the backend</name>
  <files>src/shared/stores/plc.loadFallback.test.ts, src/shared/stores/plc.modbus.test.ts, src/shared/stores/plc.svelte.ts</files>
  <precondition>`node_modules` exists at the checkout root (if not, run `npm ci`), and `git status --short -- src src-tauri` prints nothing. If it prints something, another session is working on the code: stop and report.</precondition>
  <behavior>
    The `../lib/api` mock refuses everything by default: `importJson` and `loadDemo` answer `first refusal`, `updateProgram` answers `retry refusal`. The startup status holds `startup-hash` / `0.0.1`. The store starts with `Water_Tank_Dual_Pump`.

    Three tests run for both paths (`importJsonFile()` with a valid program JSON named `Imported_Program`, and `loadDemo()` with `Demo_Start_Stop`). All six are red at HEAD:
    - Refused twice: `updateProgram` was called exactly once, with the candidate; the program is still `Water_Tank_Dual_Pump`; the message is `Import failed: retry refusal` or `Demo load failed: retry refusal`; the whole status equals the startup status; `busy` is false. Assert the program before the message, so the red run shows the editor out of step
    - Retry refused without an error text: the message is the same prefix followed by `first refusal`
    - Retry accepted with `retry-hash` / `1.0.1`: while `updateProgram` runs, the program is still `Water_Tank_Dual_Pump` and `busy` is true; afterwards the program is the candidate, the status differs from the startup status only in hash and version, `busy` is false, and the message is `Imported program (client parse)` or `Demo program loaded`

    One test for the import alone, green at HEAD, guards the parse error path:
    - Unparseable file: `updateProgram` is not called, the message is `first refusal`, program and status are unchanged
  </behavior>
  <action>
    RED. Write `src/shared/stores/plc.loadFallback.test.ts` with the cases above, in the style of `src/shared/stores/plc.programHash.test.ts`: `vi.mock` for `../lib/api` including the three listen functions, `vi.resetModules()` and `vi.clearAllMocks()` before each test, and a `freshStore()` helper with dynamic imports that sets `plc.status` to a copy of the startup status. Only `importJson`, `loadDemo` and `updateProgram` need a mock. Run the shared cases with `describe.each` over the two paths. In the accepted case, record the program name and `busy` inside the `updateProgram` mock implementation. Open the file with a short block comment: the store retries a refused import or demo with a client-side program, and the editor must keep the old program until the backend accepts the new one.

    In `src/shared/stores/plc.modbus.test.ts` change only the expected message of the case "Demo, backend error" to `/^Demo program loaded$/`.

    Run both files and check that exactly the 6 new cases and the 4 "Demo, backend error" cases fail, on the assertions described above. Keep this output for the summary. Commit the two test files: `test(261224-mfq): cover refused import and demo fallbacks`.

    GREEN. In `src/shared/stores/plc.svelte.ts` add a private async method `replaceProgram(candidate: LadderProgram)` directly below `pushProgram()`. It normalizes the candidate with `normalizeProgram`, sets `busy` to true, awaits `api.updateProgram` with the normalized program, and sets `busy` to false. Only when `res.ok` is true does it assign the normalized program to `this.program` and call `applyProgramInfo(res.data)`. `res.ok` alone means accepted; `data` may be null in browser mode. It returns the result and does not set a message. Give it a one-line comment saying why it exists: the editor must never show a program that the backend refused.

    `loadDemo()`, only the else branch: await `replaceProgram(createDemoProgram())`. On success the message is `Demo program loaded`, otherwise `Demo load failed: ` followed by the retry's error, else the first error, else a short fixed text.

    `importJsonFile()`, only the else branch: keep the try/catch around parsing and normalizing alone. When that throws, the message stays `res.error ?? "import failed"` as today and the method returns. Otherwise await `replaceProgram` with the parsed program. On success the message is `Imported program (client parse)`, otherwise `Import failed: ` followed by the retry's error, else the first error, else a short fixed text.

    Change nothing else: not the `res.ok` branches of these two methods, `pushProgram()` and its other callers, `start()`, `loadWaterTank()`, `src/shared/lib/api.ts` or `src/app/App.svelte`.

    Run the full check from the verify block, and only when it passes commit the store: `fix(261224-mfq): keep the editor program until the backend accepts a new one`. If a Rust check fails, report it instead of fixing it here; no Rust change is expected.

    Another session has uncommitted files under `.planning/` in this working tree (ROADMAP.md, STATE.md, phases/02-*, state.json). Stage every file by its explicit path and commit with the paths given after `--`. Never stage everything at once, and never push, stash, reset or switch branches.
  </action>
  <verify>
    <automated>npm run test -- src/shared/stores/plc.loadFallback.test.ts src/shared/stores/plc.modbus.test.ts && npm run build && npm run test && npm run check -- --fail-on-warnings && cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check && cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings && cargo test --manifest-path src-tauri/Cargo.toml --all-features</automated>
  </verify>
  <acceptance_criteria>
    - The test commit comes before the fix commit; the first contains only the two test files, the second only the store
    - The RED run reports 10 failed tests: 6 in `plc.loadFallback.test.ts` and 4 in `plc.modbus.test.ts`
    - `grep -cF 'this.replaceProgram(' src/shared/stores/plc.svelte.ts` prints 2 [HEAD=0 EXPECT==2 @f010e1b]
    - `git diff f010e1b -- src/shared/stores/plc.modbus.test.ts` changes one line
    - `npm run check -- --fail-on-warnings` reports 0 errors and 0 warnings
  </acceptance_criteria>
  <done>A program that the backend refuses never reaches the editor, the footer stays as it was and the error is visible; an accepted fallback program is shown with its hash; the full check passes.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| JSON file → store | The user can import any file; its content is untrusted |
| Store → Rust backend | Only the backend compiles a program and decides whether it is valid |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-mfq-01 | Spoofing | The editor shows a program that the backend does not hold | medium | mitigate | `replaceProgram()` assigns `this.program` only after `res.ok`; the refused and accepted tests check it for both paths |
| T-mfq-02 | Repudiation | A success message covers the backend's refusal | medium | mitigate | The success message is set only when `retry.ok`; tests compare the exact error message |
| T-mfq-03 | Tampering | A malformed import file | low | mitigate | Parsing stays in try/catch; the backend validates the program before the editor shows it |
| T-mfq-SC | Tampering | npm/cargo installs | low | accept | No package is added |
</threat_model>

<verification>
1. The automated command of the task passes completely.
2. The two commits contain only the three files from `files_modified`. The files of the other session under `.planning/` are still uncommitted and unchanged.
</verification>

<success_criteria>
- A refused import or demo changes neither the program in the editor nor the footer, and the backend error is visible.
- An accepted fallback shows the program with the returned hash and version.
- The new tests fail without the fix and pass with it.
- Every check from the `AGENTS.md` definition of done passes.

Not part of this task; list it in the summary:

- `start()` runs the previous program after a failed compile. Phase 2 (`02-02-PLAN.md`) covers this.
- `loadWaterTank()` assigns the program before the backend accepts it, and callers of `pushProgram()` such as `updateElement()` keep a refused edit in the editor.
- `02-02-PLAN.md`, Task 1, describes the import fallback as a call to `pushProgram()` and takes its error text from `02-UI-SPEC.md`. After this fix the fallback uses `replaceProgram()` with the prefix `Import failed: `. The Phase 2 plan has to be aligned before it is executed. Do not edit it here; it belongs to another session.
</success_criteria>

<output>
Create `.planning/quick/261224-mfq-importjsonfile-loaddemo-replace-the-edit/261224-mfq-SUMMARY.md` when done. Include the failing output of the RED run (test names and assertion messages). Do not commit the summary or STATE.md with the code.
</output>
