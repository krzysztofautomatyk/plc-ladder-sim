---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
# Codebase Concerns

**Analysis Date:** 2026-12-24

Verification legend: items marked *(verified)* were confirmed by reading the cited lines. Items marked *(unverified)* are inferred from structure or general knowledge and need a code read before acting on them.

## Tech Debt

**Oversized modules with mixed responsibilities:**
- Issue: A few files carry many responsibilities and are hard to change safely. Line counts from `git ls-files | xargs wc -l` *(verified)*: `src-tauri/src/plc/engine.rs` (1745), `src-tauri/src/plc/modbus.rs` (1159), `src-tauri/src/plc/compiler.rs` (1116), `src/shared/stores/plc.svelte.ts` (1093), `src-tauri/src/plc/modbus_map.rs` (807), `src/features/ladder/components/LadderNetwork.svelte` (777).
- Files: `src-tauri/src/plc/engine.rs`, `src-tauri/src/plc/modbus.rs`, `src-tauri/src/plc/compiler.rs`, `src/shared/stores/plc.svelte.ts`
- Impact: Changes to scan semantics, Modbus, or store state touch large files with many call sites, which raises regression risk.
- Fix approach: Split by responsibility when touching these areas (for example, Modbus request dispatch vs. the TCP server lifecycle in `modbus.rs`; store slices vs. Tauri IPC wrappers in `plc.svelte.ts`). Keep the split behind existing public APIs.

**Water-tank demo content lives in shared runtime code:**
- Issue: Demo and lab-specific programs and maps are compiled into the shared library code path.
- Files: `src/shared/lib/waterTankProgram.ts` (558 lines), `src/shared/lib/waterTankModbusMap.ts` (491 lines), `src-tauri/src/plc/compiler.rs` (test at ~line 801 parses water-tank JSON).
- Impact: Lab content and core code evolve together, so a map or program change can ripple into the engine tests and the generic UI.
- Fix approach: Keep demo data in data files or a `demo/` feature folder and load it through the same public API that user programs use.

**Silent error swallowing in the scan-path memory writes:**
- Issue: Results of several memory writes are discarded with `let _ =`.
- Files: `src-tauri/src/plc/memory.rs:375`, `:386`-`:388` *(verified)*.
- Impact: If a write fails (out-of-range index), the failure is invisible. The values written are constants or clamped, so the current risk is low, but the pattern weakens the "faults return a typed `ScanError`" rule from `AGENTS.md`.
- Fix approach: Propagate with `?` or assert the index is in range at compile time, and add a test for the boundary.

**Unused / questionable dependencies:**
- Issue: `src-tauri/Cargo.toml` lists `once_cell` (line 42) *(verified)*, which is largely superseded by `std::sync::OnceLock` / `LazyLock`, and `bincode = "1"` (line 41) *(verified)*. Whether the 1.x line is still maintained should be checked against RustSec *(unverified)*.
- Files: `src-tauri/Cargo.toml`
- Impact: Extra supply-chain surface and possible `cargo audit` advisories.
- Fix approach: Confirm each crate is actually used (`rg 'once_cell|bincode' src-tauri/src`) and remove or replace it. Run `cargo audit` (already a CI job, `.github/workflows/ci.yml:75-88`) and review advisories.

## Known Bugs

No confirmed bugs were reproduced; the items below are code-level defects visible in the source.

**Audit record can be lost without any signal:**
- Symptoms: If the audit log file cannot be opened or appended to, the record is dropped silently. The in-memory chain still advances, so the on-disk chain can diverge from memory.
- Files: `src-tauri/src/audit.rs:145-146` *(verified)* (`if let Ok(mut f) = OpenOptions::new()...open(path)`, with no error branch).
- Trigger: Log file permissions change, disk full, or the path is removed at runtime.
- Workaround: None in code. Check the log directory manually.

**Hard-coded audit actor for write-enable toggle:**
- Symptoms: Every `MODBUS_SET_WRITE_ENABLED` audit entry is attributed to `"operator"` regardless of who or what changed the setting.
- Files: `src-tauri/src/commands.rs:518-530` *(verified; the `state.audit.record("operator", ...)` call sits inside `set_modbus_write_enabled`)*.
- Trigger: Any call to the command.
- Workaround: None. Audit entries cannot distinguish UI actions from scripted ones.

## Security Considerations

**Audit chain is tamper-evident only, not tamper-proof:**
- Risk: Entries are chained with unkeyed SHA-256 over `prev_hash || timestamp || actor || action || detail || program_hash || sequence` *(verified: `src-tauri/src/audit.rs:122-130`)*. Anyone with write access to the log file can rewrite the whole chain consistently, and `AuditLog` verification on startup (`audit.rs:63-96`) will accept it.
- Files: `src-tauri/src/audit.rs`
- Current mitigation: Verification on restore detects partial edits and unparseable lines (`audit.rs:87`, tests at `audit.rs:292-295` tamper a file to prove detection).
- Recommendations: If the audit trail must resist an attacker with file access, add a keyed MAC (HMAC) with a key kept outside the log, or anchor the head hash externally. Document the current guarantee in `docs/ARCHITECTURE.md` so the marketing term "military/medical grade" in `src-tauri/src/audit.rs:2` is not read as a stronger claim.

**Modbus TCP is unauthenticated, and writes are a single global switch:**
- Risk: Any client that can reach the Modbus port can read the full process image. With the global gate open, it can also write coils and registers.
- Files: `src-tauri/src/plc/modbus.rs:23` (`DEFAULT_MODBUS_BIND = "127.0.0.1"`), `:30` (`pub bind: String`, configurable), `:425-465` (write gate checks), `src-tauri/src/plc/memory.rs:144` (default `false`, verified).
- Current mitigation: Default bind is localhost, writes default to disabled, and the write gate returns an exception on denied writes (`modbus.rs:425-437`).
- Recommendations: Make the bind address change visible in the UI with a warning when it is not loopback. Consider auto-reverting `allow_modbus_write` after a timeout or on Modbus stop. Confirm via `src/features/modbus/ModbusConfigView.svelte` whether the bind field is user-editable *(unverified)*.

**Relaxed CSP for inline styles:**
- Risk: `style-src 'self' 'unsafe-inline'` allows injected inline styles. Script execution is still restricted to `'self'`.
- Files: `src-tauri/tauri.conf.json:27` *(verified)*.
- Current mitigation: `script-src 'self'` and a minimal capability set (`src-tauri/capabilities/default.json`: `core:default`, `core:event:default`, `core:window:default`) *(verified)*.
- Recommendations: Remove `'unsafe-inline'` if Svelte-generated styles allow it, or accept and document it as a known trade-off.

**Non-test `expect` in startup:**
- Risk: Application startup aborts with a panic if the Tauri builder fails.
- Files: `src-tauri/src/lib.rs:134` *(verified)*.
- Current mitigation: This is startup-only, not the scan path.
- Recommendations: Acceptable as is. Keep it out of the scan loop.

## Performance Bottlenecks

**Large per-cycle snapshot cloning for coherent Modbus reads:**
- Problem: Snapshots clone coils and registers so Modbus reads see a coherent image *(verified: comment at `src-tauri/src/plc/memory.rs:489`)*.
- Files: `src-tauri/src/plc/memory.rs` (snapshot code near line 489), `src-tauri/src/plc/modbus.rs`.
- Cause: Full-table copy on each snapshot.
- Improvement path: Measure first (no benchmark exists in the repo *(unverified)*). If it shows up, move to per-region locking or a double-buffered image.

**Frontend store recomputes on every event:**
- Problem: `src/shared/stores/plc.svelte.ts` (1093 lines) is the single reactive store for scan state, memory, and symbols. Updates that touch the whole store may re-render large components such as `src/features/watch/WatchPanel.svelte` (629 lines) and `src/features/ladder/components/LadderNetwork.svelte` (777 lines).
- Files: `src/shared/stores/plc.svelte.ts`, `src/features/watch/WatchPanel.svelte`, `src/features/ladder/components/LadderNetwork.svelte`
- Cause: Coarse-grained reactive state *(unverified; no profiling was done)*.
- Improvement path: Profile with the Svelte devtools during a long run, then split derived state into separate `$derived` stores per panel.

## Fragile Areas

**Scan engine and bytecode compiler must stay in sync:**
- Files: `src-tauri/src/plc/engine.rs`, `src-tauri/src/plc/compiler.rs`, `src-tauri/src/plc/memory.rs`
- Why fragile: Execution semantics live in both the compiler output and the engine interpreter. A change to one without the other changes program hashes and bytecode round-trips. Tests exist (`compiler.rs` round-trip and hash tests around lines 815-920 and 1038-1039) but depend on fixtures.
- Safe modification: Follow `AGENTS.md` rule 1. Add a Rust test for any execution-semantics change, and run `cargo test --all-features` before merging.
- Test coverage: Round-trip and hash stability are tested; fault paths (divide-by-zero, overflow, out-of-range) are only partly covered *(unverified; not every branch was read)*.

**Rung model and ladder editing:**
- Files: `src/features/ladder/lib/ladderEdit.ts` (344 lines), `src/features/ladder/lib/ladderMove.ts` (634 lines), `src/features/ladder/components/LadderElementHost.svelte` (441 lines)
- Why fragile: `Rung.elements` is a `RungNode[]` mixing elements and inline `parallel` groups (`AGENTS.md` rule 4). Moves across parallel groups have many edge cases.
- Safe modification: Edit only through the pure helpers in `ladderEdit.ts` and extend `ladderEdit.test.ts` / `ladderMove.test.ts` for each new case.
- Test coverage: Unit tests exist for both helpers (`src/features/ladder/lib/ladderEdit.test.ts`, `ladderMove.test.ts`); component-level interaction tests were not found in the file list.

**Per-element labels stored in metadata strings:**
- Files: `program.metadata["lbl:<id>"]` (referenced in `AGENTS.md` rule 4); consumer code in `src/shared/stores/plc.svelte.ts`.
- Why fragile: Keys are built from element IDs by string concatenation. Deleting or re-IDing an element can orphan labels.
- Safe modification: Route all reads and writes through one helper; check orphan cleanup on delete.

## Scaling Limits

**Process image size and register map:**
- Current capacity: Fixed-size memory tables defined in `src-tauri/src/plc/memory.rs` (coil/discrete/holding/input regions) and `src-tauri/src/plc/modbus_map.rs` (807 lines) *(sizes not read in detail)*.
- Limit: Address ranges are fixed in code; exceeding them returns Modbus exceptions or fault codes.
- Scaling path: Make table sizes configurable through `src-tauri/src/plc/memconfig.rs` (already present) and validate against the address space.

**Audit log grows without rotation:**
- Current capacity: One append-only JSONL file (`audit.rs:145-146`) whose full contents are read and re-verified on startup (`audit.rs:66-70`).
- Limit: Startup time and memory grow linearly with the number of entries.
- Scaling path: Add periodic checkpoints (head hash snapshots) so verification can start from the last checkpoint.

## Dependencies at Risk

**Frontend build toolchain versions:**
- Risk: `package.json` pins `vitest` and `@vitest/coverage-v8` at `^4.1.10`, `@types/node` at `^26.1.1`, and `vite` at `^6.0.7` *(verified)*. Caret ranges plus a lockfile are fine for CI, but the Node types major must match the runtime.
- Impact: Type or runtime mismatch in CI or local dev if the local Node major differs.
- Migration plan: Pin the Node version in `.nvmrc` (if present) and align `@types/node` with it. Verify whether `.nvmrc` exists *(unverified)*.

**`tokio-modbus` 0.16:**
- Risk: Protocol server behavior is delegated to this crate (`src-tauri/Cargo.toml:26`). Exception codes and frame handling depend on its version.
- Impact: Upgrades may change exception semantics relied on by `src-tauri/src/plc/modbus.rs:425-465`.
- Migration plan: Pin and run the Modbus tests (`modbus.rs` test module starts at line 699) after any upgrade.

## Missing Critical Features

**No authentication or authorization for operator actions:**
- Problem: Commands such as `set_coil`, `set_modbus_write_enabled`, and `set_symbols` (`src-tauri/src/commands.rs`) run without any identity check. The app is single-user by design.
- Blocks: Multi-user or networked deployments. The current design depends on the localhost bind and the OS user account.

**No safety interlock or watchdog in the scan loop:**
- Problem: The project is a training tool and states it is not a certified safety PLC (`AGENTS.md`). The engine has fault/stop handling (`ScanError` → FAULT/STOP) but no external watchdog that forces outputs to a safe state if the scan stalls *(unverified; not every engine path was read)*.
- Blocks: Using this app to drive real equipment. Keep the disclaimer in place.

## Test Coverage Gaps

**Frontend components and Tauri command layer:**
- What's not tested: Only pure helpers have `*.test.ts` files (listed under `src/features/ladder/lib/`, `src/features/ladder/elements/_shared/id.test.ts`, and `src/shared/lib/*.test.ts`). No component tests were found for `src/features/modbus/ModbusConfigView.svelte`, `src/features/memory/MemoryView.svelte`, or `src/app/App.svelte`.
- Files: `src/features/modbus/`, `src/features/memory/`, `src/app/App.svelte`
- Risk: UI wiring to Tauri commands (including the write-enable toggle) can break without any test failing.
- Priority: Medium

**Tauri command handlers:**
- What's not tested: `src-tauri/src/commands.rs` (628 lines) has no `#[cfg(test)]` module (checked with `grep -n "#\[cfg(test)\]"`, *verified*).
- Files: `src-tauri/src/commands.rs`
- Risk: Argument validation and audit recording in each handler (for example the `operator` audit call at `commands.rs:518-530`) are untested.
- Priority: High

**Audit write-failure path:**
- What's not tested: Behavior when `OpenOptions::open` fails at `src-tauri/src/audit.rs:145-146`. Existing tests (`audit.rs` test module from line 240) cover tamper detection and chain continuation only.
- Files: `src-tauri/src/audit.rs`
- Risk: Silent loss of audit records (see Known Bugs).
- Priority: High

**Engine fault paths:**
- What's not tested: Full coverage of divide-by-zero, overflow, and out-of-range faults in `src-tauri/src/plc/engine.rs` *(unverified; test module starts at line 9 and was not fully read)*.
- Files: `src-tauri/src/plc/engine.rs`
- Risk: A panic in the scan path would violate `AGENTS.md` rule 1.
- Priority: High

**Unchecked indexing in the scan path:**
- What's not checked: The rule that the scan path never panics is checked by grep only. Non-test `unwrap()` and `expect()` calls outside `lib.rs:134` were not found in `src-tauri/src` *(verified by grep)*, but direct slice indexing (`x[i]`) was not audited in `engine.rs` and `compiler.rs` *(unverified)*.
- Files: `src-tauri/src/plc/engine.rs`, `src-tauri/src/plc/compiler.rs`
- Risk: Index panics on malformed programs.
- Priority: Medium. Audit these files with `rg '\[[a-z_]+\]' src-tauri/src/plc/engine.rs`.

---

*Concerns audit: 2026-12-24*
