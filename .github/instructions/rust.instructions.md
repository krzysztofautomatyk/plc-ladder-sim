---
applyTo: "src-tauri/**/*.rs"
---

# Rust / Tauri backend instructions

This is the **safety-conscious** core of a PLC simulator. Correctness and
determinism matter more than cleverness.

## Non-negotiable rules

- **Never panic in the scan path.** User-logic faults (divide-by-zero, overflow,
  out-of-range address) must return a typed `ScanError` → the engine sets
  FAULT/STOP. Use checked arithmetic (`checked_add`, `checked_mul`, …) and the
  bounds-checked `PlcMemory` accessors — never index slices directly with input data.
- `#![forbid(unsafe_code)]` is set in `lib.rs`/`main.rs`. Do not introduce `unsafe`.
- Locks are `parking_lot`. `PlcMemory::snapshot()` takes all four process-image
  locks together for a coherent image — keep it that way.
- Modbus stays **localhost-bound** and **write-gated** (`allow_modbus_write`).
  Don't widen the bind address or remove the write gate.
- The audit trail is a SHA-256 chain without a key, restored and checked on startup
  (limits: `docs/ARCHITECTURE.md#audit-log`). Add only to the session's own end of
  the log file and never change the hash format (`compute_hash` and the fields it
  covers). Don't break `verify_chain`; new audited actions call `AuditTrail::record`.

## Conventions

- `foo.rs` is the entry of a module, its parts are in `foo/`; no file over 600 lines ([map](../../docs/STRUCTURE.md)).
- A new variant of the bytecode `Instruction` goes to the end of the enum.
- A new command is registered in `src-tauri/src/lib.rs` and `src-tauri/src/commands/tests/registry.rs`.
- Errors use `thiserror` enums; commands return `CommandResult<T>` (`ok`/`err`).
- Serde enums are `#[serde(tag = "type", rename_all = "snake_case")]`. When adding a
  `LadderElement` variant, also add the arm in `compiler::compile_elements` and, if it
  is renderable, a TS type + registry entry + glyph on the frontend.
- The compiled program **hash** is derived from bytecode only — display-only fields
  (labels, comments) must not change it.

## Definition of done (run inside `src-tauri/`)

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings   # warnings are errors
cargo test --all-features
```

Any change to execution semantics needs a matching test in
`src-tauri/src/plc/engine/tests/` or `src-tauri/src/plc/compiler/tests/`. Prefer a deterministic test (see the existing LCG-based fuzz
tests) over randomness with a real RNG.
