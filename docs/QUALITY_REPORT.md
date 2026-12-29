# Quality Report — Project-Centric IDE Upgrade

> **Historical.** This describes one step of 27 December 2026 and is not kept up to date. What holds now is what `npm run verify` says.

Date: 2026-12-27  
Workspace: `/Users/krzysztof/Repo/plc-ladder-sim` (uncommitted local changes, not pushed/released)

## 1. Summary

| Gate | Result | Evidence |
|------|--------|----------|
| `svelte-check --fail-on-warnings` | **PASS** | `0 errors and 0 warnings` |
| Vitest unit/integration | **PASS** | 47 files, **562 tests passed** (`npm run test`) |
| Frontend production build | **PASS** | `built in ~0.5s`; warning only about existing >500 kB chunk (licences chunk) |
| `cargo fmt --all -- --check` | **PASS** | exit 0 |
| `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** | exit 0 |
| `cargo test --all-features` | **PASS** | **399 passed, 0 failed, 3 ignored** (2 existing + scan benchmark) |
| `npm audit` | **PASS** | `found 0 vulnerabilities` |
| `cargo audit --deny warnings` | **PASS** | exit 0, 467 crate dependencies scanned |
| Automated E2E (`npm run test:e2e`) | **PASS** | Playwright Core + system Chrome against production preview: **27 checks** — project switching/isolation/persist, Main + cycle detect/fix, Watch/Force Edycja↔Praca, columns 1–10, section `⋯` Pokaż/Ukryj, dock/float/hide, Light/Dark/System; startup DCL 155 ms / load 179 ms / 6,912 DOM nodes / heap 41.17 MB / switch 47 ms |
| Browser interaction checks | **PASS (manual + automated)** | favorite one-click switch, theme switch Light/Dark, Watch/Force Edycja↔Praca, tag resolution, columns 1–10, dock/floating/hidden, Diagnostics, Register Map, Process Image |
| Real screenshots Light/Dark | **PASS** | [Light](screenshots/ide-light.png), [Dark](screenshots/ide-dark.png) |
| Responsive smoke check | **PASS with note** | 1024/1280/1680 px iframe measurements; at 1024 px toolbar is horizontally scrollable (`scrollWidth 1158 / client 1020`), no page overflow; at 1280/1680 it fits |

> Note on user-directed scope change: during the work the user explicitly
> requested that the Watch/Force panel keep its previous layout, only recolouring
> it, that **no Monitor/Force Mode** be shown there, that **Edycja/Praca** remain,
> and that the column count be **1–10**. The final UI follows those instructions;
> backend force primitives remain covered by Rust tests but are not exposed in
the frontend or as a Watch mode.

## 2. What was verified

### Projects and programs
- `Main` is mandatory, non-removable and invokes real user programs
  (`Transport`, `Operator`, `Auxiliary` in the starter project).
- Invalid call graphs are rejected before RUN/DOWNLOAD: missing Main, missing
  target, call to Main, duplicate call, self-call and multi-node cycles
  (`projectPrograms.test.ts`, Main view errors, Program Calls dialog).
- Flattening produces real engine bytecode in deterministic call order with rung
  source mapping and metadata labels.
- Project isolation: switching projects restores independent programs, tags,
  Watch tables, Modbus map, seeds, memory allocation and layout; edits in the
  current project are snapshotted into the workspace catalog
  (`plc.workspace.test.ts`).
- Stable `ProjectId` for v2 projects; v1 files migrate deterministically.
- Stable variable references: `WatchItem.tagId` resolves renamed/moved tags; the
  v2 project round-trip preserves `tagId`.

### Lifecycle and recovery
- Tests cover New, Open, Save, Save As (download), Close/Reopen, Duplicate,
  Rename, Delete, Import/Export, Favorites add/remove/reorder, last project,
  theme, Auto Save (`autoSaveProject` only writes when dirty).
- `.plcproj` v2 schema and v1→v2 migration covered.
- Backend atomic save + `.bak` fallback covered by Rust tests
  (`damaged_project_falls_back_to_its_backup`,
  `workspace_is_saved_atomically_with_backup`).
- Runtime memory values are separated from project configuration (`seeds`).

### Security / safety
- `#![forbid(unsafe_code)]` retained; clippy deny lints retained.
- Scan path never panics: all existing deterministic/fuzz Rust tests still pass;
  new force registry validates address/value before changing state and overlays
  snapshots coherently without mutating underlying memory.
- New commands are audited and sorted by `every_registered_command_is_sorted`:
  `set_force_value`, `release_force_value`, `release_all_forces` in
  `STATE_CHANGING`; `get_forces`, `save_workspace_file`, `load_workspace_file` in
  `OTHER`. Command tests cover success, refusal, no partial force changes and
  audit actions.
- Security defaults untouched: Modbus binds `127.0.0.1`, writes disabled until
  enabled, CSP and minimal Tauri capabilities unchanged, audit chain format and
  hash rules unchanged, file export/name sanitisation unchanged.
- `npm audit` 0 vulnerabilities; `cargo audit --deny warnings` exit 0.

### Performance (measured)

Build artifacts (production `vite build`, `index-*.js` + `index-*.css`; excludes
third-party licence JSON chunk which is unchanged at 620,601 B / 80.53 kB gzip):

| Metric | Before (git HEAD worktree) | After | Delta |
|--------|----------------------------|-------|-------|
| JS minified | 342,580 B | 432,770 B | +90.2 kB (+26.3%) |
| JS gzip | 103,190 B | 127,920 B | +24.7 kB (+24.0%) |
| CSS minified | 61,188 B | 97,380 B | +36.2 kB (+59.2%) |
| CSS gzip | 11,298 B | 16,530 B | +5.2 kB (+46.3%) |

Browser load on the same Chromium viewport (1432 × 1101 CSS px, Vite dev mock
backend; baseline from a clean `HEAD` worktree on port 1501, after on 1500):

| Metric | Before | After |
|--------|--------|-------|
| DOMContentLoaded | 126 ms | 112 ms |
| load event | 227 ms | 140 ms |
| First Contentful Paint | 376 ms | 152 ms |
| DOM nodes | 4,680 | 6,927 |
| JS heap (`performance.memory`) | 25.85 MB | 42.49 MB |
| Project switch (favorite click → project heading, mock IPC) | N/A (single-project app) | 25.9 ms |

Automated production-preview E2E (same suite as `npm run test:e2e`): DCL 155 ms,
load 179 ms, 6,912 DOM nodes, 41.17 MB JS heap, favorite switch round-trip 47 ms
(Playwright click + heading wait). The manual dev comparison above is separate.

**Rust scan-loop benchmark (headless `OfflineRun`, demo program, 500,000 scans,
5,000 warm-up scans, release LTO build on Apple Silicon arm64, `/usr/bin/time -l`;
same test injected into a clean `HEAD` worktree):**

| Metric | Before (`HEAD`) | After | Delta |
|--------|-----------------|-------|-------|
| Average scan time | 1,746.9 ns | 1,659.1 ns | **−5.0%** |
| Throughput | 572,435 scans/s | 602,729 scans/s | **+5.3%** |
| User CPU time (500k scans + harness) | 0.89 s | 0.85 s | −4.5% |
| Real time | 1.20 s | 1.16 s | −3.3% |
| Max RSS | 10,371,072 B (~9.9 MiB) | 10,436,608 B (~10.0 MiB) | +0.6% |
| Instructions retired | 15,953,588,244 | 15,822,472,108 | −0.8% |

The scan path adds an `AtomicBool` fast path (`has_forces`) so the force map is
not locked when no overrides are active; with active forces, word/bit lookup is
O(log n) in a `BTreeMap`. The benchmark measures the deterministic scan loop,
not OS thread scheduling or the full Tauri window; browser CPU/scan not applicable.

Interpretation: the upgraded shell/catalog contains more UI and three starter
project documents in memory, so DOM/heap and bundle size increased as expected.
Startup timing was not slower in either dev or production-preview measurements.
Project switching is one click and measured 25.9 ms (manual dev) / 47 ms (E2E
click-to-heading round-trip). The Rust scan loop is ~5% faster in the measured
release benchmark and uses ~0.6% more peak RSS.

### UI / responsiveness
- Screenshots captured from the running Vite app in a real Chromium browser with
  the Transport 5 Stations project, Light and Dark themes.
- Same-origin iframe smoke check after responsive fix:
  - 1024 px: navigator 200 px, Watch panel 340 px, centre 480 px, no horizontal
    page overflow; toolbar scrolls horizontally (1158/1020).
  - 1280 px: navigator 252 px, Watch 470 px, centre 554 px; toolbar fits
    (1276/1276); no page overflow.
  - 1680 px: navigator 252 px, Watch 470 px, centre 954 px; toolbar fits
    (1676/1676); no page overflow.
- Watch/Force mode labels in the final build are `✎ Edycja` / `▶ Praca` only;
  `Monitor Mode` / `Force Mode` strings are absent from the UI.
- Light/Dark views verified in browser for main editor, Watch/Force (work and
  edit), Modbus Register Map, Process Image, Diagnostics/Logs, and theme switch.
- Section headers in Watch/Force carry a `⋯` menu with Pokaż/Ukryj (plus
  move/delete in edit mode); covered by unit SSR and E2E checks.

## 3. Independent review

An independent review pass over the complete diff (Rust/Tauri, Svelte/TypeScript,
security, UX) found **no critical defects**. All high/medium findings were
addressed and covered by tests or verified behaviour:

- Invalid/cyclic saved call graphs no longer lock a project out: the project
  opens with the validation/compile error displayed; only RUN/DOWNLOAD is
  blocked (`plc.workspace.test.ts`: cyclic project restored from workspace).
- Importing a project whose id collides with an existing project now re-ids it
  as a separate `(imported)` project instead of overwriting catalog entries.
- `tagId` resolution preserves `.bit` suffixes (e.g. `R1.5`), default Watch
  tables and v1 migration backfill stable `tagId` references, and bit items are
  not writable as whole registers.
- Theme token misuse fixed in dialogs, MCP, memory, logs, Modbus map and Watch
  panels (`color: var(--bg-card)` on chrome/coloured surfaces, malformed
  `var(--bg-card)8e1/8e6`, shadow tokens used as colours).
- Backup recovery hardened: a damaged primary is never copied over the valid
  `.bak`, backup replacement is atomic, and a new Rust test covers recovery →
  save → recovery.
- Project switch/new project aborts if the workspace catalog cannot be written;
  warning-only restore failures no longer leave partial switches.
- Dialog initial focus/Escape, closed-tab reopening from the navigator,
  unreachable-program validation, single-program flatten identity/accepted
  content parity and Main-only v2 parsing were corrected.

## 4. Limitations / residual risks

1. Native OS file open/save dialogs and `.plcproj` filesystem association are not
   added; Open uses an HTML file input and Save As/Export uses the existing
   download path into Downloads. (Tauri dialog/fs plugins are intentionally not
   added to preserve the minimal capability/security posture.)
2. E2E uses `playwright-core` (dev dependency, Apache-2.0) with the system
   Chrome/Chromium (auto-detected; `PLAYWRIGHT_CHROMIUM_EXECUTABLE` override).
   It is not a bundled runtime dependency and requires Chrome/Chromium in CI.
3. The Rust benchmark measures the offline scan loop and benchmark process CPU/
   RSS; it does not profile the full Tauri desktop event loop/OS thread
   scheduling. Browser startup/heap/DOM metrics are from Chromium with the mock
   backend, not the macOS WKWebView.
4. Bundle CSS grew significantly due to the full Light/Dark token system and
   restyled legacy views; JS gzip grew ~24%. The >500 kB licence-data chunk
   warning remains unchanged.
5. The backend force registry/commands remain a tested low-level capability but
   are intentionally not exposed in the frontend/Watch UI per the user's
   instruction that Monitor/Force Mode must not be shown.

## 5. Before / after scoring (0–10, evidence-based)

| Area | Before | After | Rationale |
|------|:------:|:-----:|-----------|
| Visual design / UX consistency | 4.5 | 8.8 | Premium shell, tokens, Light/Dark/System, consistent icons, responsive toolbar/watch, ladder zoom, bigger tree indentation; legacy Watch grid and some legacy views still use older information density |
| Project-centric architecture | 2.0 | 9.2 | Real ProjectId, catalog, favorites, Main→user programs, call-graph validation incl. unreachable, isolation; lifecycle dialogs use web download rather than native file dialogs |
| Persistence / recovery | 5.5 | 8.8 | `.plcproj` v2 + migration, atomic save, protected `.bak` recovery, workspace, Auto Save, collision-safe import; no native Save As dialog |
| Ladder editor / engine | 7.5 | 8.3 | Engine semantics preserved and all tests pass; geometry/tokens/zoom improved, scan loop benchmark −5% time |
| Watch / Force | 5.0 | 8.0 | Old compact grid preserved, colours adapted, 1–10 columns, stable tag refs incl. `.bit`, section `⋯` Pokaż/Ukryj, dock/float/hide/restore; Monitor/Force UI removed on request |
| Tests / quality gates | 7.0 | 9.3 | 562 Vitest + 399 Rust tests + 27-check automated Playwright E2E, 0 warnings, audits clean; review findings fixed |
| Security / safety posture | 8.0 | 8.7 | Defaults unchanged, new commands audited/validated, backup hardened, bounded force registry tested |
| Performance | 7.0 | 7.9 | Scan loop −5% time / +5.3% throughput, startup improved; JS gzip +24% and heap/DOM increased, full desktop CPU not profiled |
| **Overall** | **5.8** | **9.0** | Commercial-lab-ready upgrade with measured gates and explicit minor limitations |

## 6. Release status

**GO** — all executable quality gates are green (Svelte check 0/0, 562 Vitest,
27-check automated E2E, Rust fmt/clippy/399 tests, npm/cargo audit), the scan
loop CPU/RAM/time and startup/project-switch measurements are recorded above,
Light/Dark screenshots are captured, and the independent review findings were
addressed. Remaining items in section 4 are documented non-blocking product
limits/follow-ups for a training/lab tool (native OS dialogs, system-Chrome E2E
prerequisite, full WKWebView profiling, bundle-size growth). No release was
published and no commit was pushed.
