# Architecture

## Stack

| Layer | Technology |
|--------|------------|
| Desktop shell | Tauri v2 |
| Core engine | Rust (Tokio scan cycle, bytecode) |
| UI | Svelte 5 + TypeScript |
| Fieldbus | Modbus TCP slave (`tokio-modbus`) |
| Audit | SHA-256 hash-chained trail |

## Runtime overview

```
┌─────────────────────────────────────────────────────────┐
│  Svelte 5 UI  (ladder editor · watch · symbols · …)     │
│       │ invoke / events                                  │
│       ▼                                                  │
│  Tauri Commands  (update_program, start/stop, …)        │
│       │                                                  │
│  ┌────┴─────┐    ┌──────────────┐    ┌───────────────┐  │
│  │ Compiler │───▶│ Scan Engine  │───▶│  PlcMemory    │  │
│  │ AST→BC   │    │ Tokio interval│    │ Arc + locks   │  │
│  └──────────┘    └──────────────┘    └───────┬───────┘  │
│                                              │          │
│                                    ┌─────────▼────────┐ │
│                                    │ Mapping Engine   │ │
│                                    │ Direct/Bit↔Word  │ │
│                                    │ WriteProtect     │ │
│                                    └─────────┬────────┘ │
│                                    ┌─────────▼────────┐ │
│                                    │ Modbus TCP :5020 │ │
│                                    └──────────────────┘ │
│  AuditTrail (hash chain) ← operator / system actions    │
└─────────────────────────────────────────────────────────┘
```

Modbus exposure is driven by the **Translation Matrix** (`plc/modbus_map.rs`):
Direct, BitToRegister, and RegisterToBit rules with per-rule write protection
and Strict/SilentDrop deny modes. See [MODBUS.md](MODBUS.md).

## Frontend layout

```
src/
├── main.ts
├── app/                    # shell + global CSS
├── shared/
│   ├── lib/                # types, api, demo program
│   └── stores/             # plc.svelte.ts
└── features/
    ├── ladder/
    │   ├── components/     # editor chrome
    │   ├── lib/            # address, layout, strokes
    │   └── elements/       # ★ one folder per IEC instruction
    ├── watch/
    ├── symbols/
    ├── modbus/
    ├── audit/
    └── docs/
```

### Instruction packages

Each ladder instruction is a package:

```
features/ladder/elements/<name>/
  definition.ts   # kind, labels, help, create()
  glyph.svelte    # pure graphic
  index.ts
```

Registered in `elements/_shared/registry.ts`.

Rules:

1. One IEC instruction = one folder  
2. NO and NC are separate packages  
3. Glyphs have no store / click logic  
4. Factory + labels live in `definition.ts`  

## Backend layout

```
src-tauri/src/
├── main.rs / lib.rs
├── commands.rs
├── close_guard.rs
├── audit.rs
└── plc/
    ├── memory.rs
    ├── compiler.rs
    ├── engine.rs
    ├── modbus.rs
    ├── modbus_map.rs
    └── symbols.rs
```

## Tauri commands (selected)

| Command | Purpose |
|---------|---------|
| `update_program` | Compile ladder JSON → bytecode |
| `check_program` | Compile without loading; Export uses it |
| `start_simulation` / `stop_simulation` | Scan control |
| `get_memory_snapshot` | Process image |
| `set_cycle_ms` | 5–100 ms scan period |
| `set_discrete_input` | Force I bits from UI |
| `set_coil` | Force an output Q (the Process image view offers this outside RUN) |
| `export_program_json` / `import_program_json` | Program exchange |
| `export_audit_report` / `verify_audit_chain` | Audit |
| `set_unsaved_changes` / `discard_and_close` | Window close with unsaved edits; neither changes the simulator |

## Events (backend → UI)

| Event | Payload |
|-------|---------|
| `plc://scan-tick` | Active elements/rungs, metrics |
| `plc://memory` | Memory snapshot |
| `plc://fault` | Fault stop |
| `app://close-requested` | None; the window was asked to close while it has unsaved edits |

## Unsaved changes

An edit counts as unsaved in these cases:

| What | Unsaved when it differs from |
|------|------------------------------|
| Ladder program | the one last loaded (Water Tank, Demo, Import) or exported; RUN and Download to PLC do **not** save it |
| PLC tags | the saved tags |
| Modbus map | the map last loaded into the Modbus view |
| Memory allocation | the saved allocation |

Water Tank (program, tags, and the map only while SCADA writes are off), Demo and
Import (program) and **Zastosuj mapę + włącz zapis** in **Mapa rejestrów** (map) ask before they replace unsaved
edits. Closing the window and ⌘Q ask about all four.

Only an exported file keeps the program. One that does not compile is exported too,
but stays unsaved, because Import refuses such a file. A saved map, tags and allocation live
until the app is closed.

For the close question the UI reports to `close_guard.rs` whether anything is
unsaved, and Rust decides. A window that reports nothing for 5 s after a close
request is treated as dead and closes at the next request.

Known limits:

- Quit from the Dock, logging out and killing the process do not ask.
- On macOS a page reload triggered by code does not ask: WKWebView ignores
  `beforeunload`. The context menu, which has Reload, is therefore disabled
  outside text fields and selected text.
- The app cannot tell whether the file from Export reached the disk.
- Values typed in an open element properties dialog, and a Modbus port typed but not
  applied, do not count as unsaved.

## Scan semantics

The engine follows the IEC 61131-3 cyclic model with one **documented, deliberate**
refinement:

- **Discrete inputs (I) and input registers (IW)** are captured **once** into a
  frozen process-image at the start of every scan (`ScanInputImage::capture`).
  All contact reads within the scan see this stable snapshot.
- **Coils (Q), markers (M), holding (R), and internal registers (MR)** are read
  **live** during rung evaluation. This is intentional: it lets an output
  referenced later in the same scan (e.g. an OR **seal-in** of `Q0`) reflect the
  value just written. It is a conscious divergence from controllers that snapshot
  the *entire* image; it is safe here because outputs are single-writer within a scan.
- Process image areas: **I, Q, M, R, MR, IW** (six banks). Timer/counter status is
  published into holding at **R2048+** (T) and **R3072+** (C), disjoint from user R.
- `PlcMemory::snapshot()` takes all process-image locks together so the image
  exposed to the UI / Modbus is **coherent** across areas. Live UI uses
  `snapshot_ui()` (256 bits / 128 words / 32 IR) shared by the scan loop and IPC.

## Outputs on STOP and FAULT

- **Cleared on leaving RUN:** every transition from RUN to STOP or FAULT sets all
  outputs **Q** to 0, including outputs latched by a Set coil and outputs the
  program never writes. Q is cleared before the new state becomes visible, and a
  scan in progress cannot write the old values back.
- **Retained:** I, M, R, MR and the timer and counter image in holding registers
  keep their values. The internal state of the blocks does not: the next RUN
  counts every timer and counter from zero, RTO included.
  Their image (ET/CV and the done bit) and their done address, also one in M or R,
  are reset before the first scan, so a contact ahead of the block does not see the
  old done bit.
- **Loading a program in RUN:** a block keeps its state while its element id and
  number stay, so editing a preset does not restart it. A new block starts from zero,
  also when it takes the number of a removed one. So does a block that was missing
  from a loaded program (removed, or its network disabled) or got another number.
- **Only on leaving RUN:** STOP while the engine is already stopped or faulted
  changes nothing. RUN does not clear Q either, so a forced output keeps its value
  in RUN until the program writes it. One the program never writes stays until the
  next STOP or FAULT.
- **Forcing:** in STOP and FAULT a click on a Q bit in the **Process image** view toggles
  it (the view lists at most the first 64 allocated outputs). In RUN those bits are
  read-only in the view; the `set_coil` command itself does not check the engine
  state. The conditions for a Modbus client are described in
  [Forcing Q after STOP or FAULT](MODBUS.md#forcing-q-after-stop-or-fault).
- **Last events of a run:** the scan thread sends `plc://scan-tick` (state `stop`
  or `fault`, no active elements), then `plc://memory`, and after a fault also
  `plc://fault`, all after the events of every scan. No scan events arrive outside
  RUN, so the window then reads the process image itself every 500 ms.
- **Failed start:** if the runtime of the scan thread cannot be built, the engine
  goes to FAULT with code 100, which clears Q like any other fault. If the scan
  thread cannot be created at all, the engine stays in STOP and Q is not touched.

## Quality notes

- User-logic faults (e.g. divide-by-zero, arithmetic overflow, out-of-range
  address) → **FAULT / STOP** with a typed `ScanError` — **never a panic** in the
  scan path (verified by a deterministic fuzz sweep in the engine tests).
- A timer number (TON, TOF, RTO) or counter number (CTU, CTD) used twice in
  enabled networks, and a bit address such as `R1.3` used as a word operand of
  MOVE, MATH or CMP, are compile errors; a saved program with a repeated number
  has to be renumbered by hand.
- Program integrity: SHA-256 of compiled bytecode.
- **Audit trail spans restarts:** the SHA-256 hash chain is mirrored to an
  append-only `audit_trail.jsonl` and **restored + re-verified on startup**
  (`AuditTrail::load_persisted`), so tamper-evidence is not reset each session.
- Release profile: LTO, `panic = "abort"`, stripped symbols.

**Not certified** for safety-critical or clinical use — see [SECURITY.md](../SECURITY.md).
