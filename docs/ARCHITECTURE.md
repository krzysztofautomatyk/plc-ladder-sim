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
│  │ AST→BC   │    │ own OS thread │    │ Arc + locks   │  │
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
│  AuditTrail (hash chain) ← operator / system / Modbus   │
└─────────────────────────────────────────────────────────┘
```

Modbus exposure is driven by the **Translation Matrix** (`plc/modbus_map.rs`):
Direct, BitToRegister, and RegisterToBit rules with per-rule write protection. See [MODBUS.md](MODBUS.md).

## Layout

Every folder and module, and where a new thing goes: [STRUCTURE.md](STRUCTURE.md).

- The window has three levels, `app` → `features` → `shared`, and imports go only in this direction.
- The store `plc` is one object whose class is built in layers, one subject each
  ([README](../src/shared/stores/plc/README.md)).
- Large views are loaded when they are first opened (`src/app/shell/ViewHost.svelte`).
- One ladder instruction is one folder in `src/shared/ladder/elements/`; NO and NC are two.

## Tauri commands (selected)

| Command | Purpose |
|---------|---------|
| `update_program` | Compile ladder JSON → bytecode |
| `check_program` | Compile without loading; Export uses it |
| `start_simulation` / `stop_simulation` | Scan control |
| `get_memory_snapshot` | Process image |
| `set_trace_points` / `read_trace` | Signals recorded on every scan, for the Watch chart |
| `set_cycle_ms` | 5–100 ms scan period |
| `set_discrete_input` | Force I bits from UI |
| `set_coil` | Force an output Q (the Process image view offers this outside RUN) |
| `export_program_json` / `import_program_json` | Program exchange |
| `export_audit_report` / `verify_audit_chain` | Audit |
| `get_audit_status` | State of the audit log file, for the warnings |
| `set_unsaved_changes` / `discard_and_close` | Window close with unsaved edits; neither changes the simulator |

A test in `commands/tests/registry.rs` sorts every registered command into those that change
the state and the others, and fails when a new command is in neither group.

## Events (backend → UI)

During RUN the first two come at most every 45 ms, whatever the cycle time is: what a person sees does not need every
scan. The time chart gets every scan through `read_trace`.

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
  `snapshot_ui()` (256 bits and words, or as many as the project has allocated, and 32 IR) shared by the scan loop and IPC.
- **Scan period:** scans are due one cycle apart, so a late start does not move the
  following ones. After an overrun the next scan starts at once and the period is
  counted from it; missed scans are not made up for. Windows 10 older than version
  1803 has no high-resolution timer, so short cycles take up to about 16 ms there.
- **Timers (TON, TOF, RTO, TP)** count the time that passed since the previous scan, not
  the cycle setting, so they keep their preset when scans are late. The first scan of a
  run counts as one cycle. One scan adds at most 1000 ms and a longer gap leaves a
  warning in the log, so waking the computer from sleep does not finish every timer.

- **Numbers:** MATH, MOVE, CMP and CONV work with unsigned words by default, or with INT, DINT and REAL. DINT and REAL
  take two registers, the high word first. A result that does not fit is a fault, not a wrap-around.

## Outputs on STOP and FAULT

- **Cleared on leaving RUN:** every transition from RUN to STOP or FAULT sets all
  outputs **Q** to 0, including outputs latched by a Set coil and outputs the
  program never writes. Q is cleared before the new state becomes visible, and a
  scan in progress cannot write the old values back. Active forces of Q
  (`set_force_value`) are released first, with a `RELEASE_FORCE` entry in the audit
  trail; forces of the other areas stay. Outside RUN an output can be forced again.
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

## Audit log

Actions of the operator, the system and Modbus clients form a SHA-256 hash chain,
held in memory and written to `audit_trail.jsonl` in the app data folder
([location](./SETUP.md#6-audit-log-location)). Each hash covers the hash of the
entry before it and every field of the entry, each with its length. The hash has no key.
Entries up to version 1.16.0 have no `form`; their hash leaves out the `id` and joins the
fields with `|`. They are checked as they were made, and new ones (`"form": 2`) go on behind them.

A thread of its own writes the file and waits until the disk has it, so neither the window nor
the scan waits. It is some milliseconds behind; closing the app waits for it. When the file has
20 MB it is set aside under a name with the time, and the first entry of the new one names it
and its last hash.

The actor of an entry is `operator`, `system`, `modbus` or, for the optional
[industrial MCP server](INDUSTRIAL_MCP.md#audit-log), `mcp` or `mcp:<id>`. `operator` means the
application window, not a particular person.

**What leaves an entry:**

- every command that changes the state of the simulator: loading a program, start,
  stop, reset, the cycle time, forcing I, Q, R, M and MR, tags, the Modbus server
  (start, stop, port, write switch and map), the memory allocation and clearing
  the logs;
- the exports of the program and of the audit report;
- the start of the app, a log that was full and set aside, saved diagnostics, and a warning when the chain in the file is broken or its end does not fit the seal;
- write requests of Modbus clients, as described in
  [Writes in the audit log](MODBUS.md#writes-in-the-audit-log).

**What leaves no entry:**

- values that the ladder program changes;
- what the engine does by itself, including a change to FAULT;
- reads, from the window or from a Modbus client;
- a refused command, except those whose action ends in `_FAILED`: a program that
  does not compile (but not one imported as bytecode), and a failed simulation
  start, Modbus start or port change;
- an edit that is still only in the window, such as a ladder change before RUN or
  **Download to PLC**, or tags and a Modbus map that are not saved.

**What the check finds.** The file is checked when the app starts. The check
finds a changed field that the hash covers, and an entry removed, inserted or
moved before the end of the file. A line that cannot be read as an entry is a
break too. The app reports the line number of the first break.

**The seal of the end (Windows).** `audit_trail.seal.json` holds the number and the hash of the
last entry, signed (HMAC-SHA256) with a key from the Credential Manager. The next start compares
it with the log and leaves an `AUDIT_END_WARNING` entry when the end was cut off, the file was
emptied, replaced or rewritten, or the seal is gone, changed or from another computer. The seal is
written when the log has been quiet for 5 seconds and at close, so after a crash the newest
entries are not covered yet; that alone is no warning. macOS and Linux have no seal: the
installers have no certificate, and the system would ask for the key again after every update.

**What is not found:**

- a change by a program of the same user, which can use the key as well;
- without a seal: a file rewritten with new hashes, a cut-off end, an emptied or deleted
  file. When no file was there at start-up, the Audit trail view says so and shows
  `NEW LOG` instead of `CHECK PASSED`;
- in entries up to version 1.16.0: a change to the `id`, and a `|` moved between
  neighbouring fields.

**While the app runs,** the file is looked at only when the next entry is written,
so a file that vanished or changed is noticed only then. The app compares the
length of the file and its last 128 bytes with what it left. A change to an older
line that keeps the length therefore shows only at the next start.

**A failed write** does not fail the operation, and the scan goes on. The entries
wait in memory and are written to the file in order with the next entry; nothing
retries in the background. Entries still waiting when the app closes are lost.
The app cuts off the piece of a line that a failed write left behind; if it cannot,
the next entry tries again.

**The app writes nothing to the file** in these cases:

- the file could not be read at start-up (no permission, a folder in its place,
  an I/O error): the session never writes to it, and its entries are lost when the
  app closes;
- a file that the session has not read appeared after the start: the same;
- the file vanished while the app was running: no new log is started in the middle
  of the chain. Entries wait until the file is put back;
- the file was changed while the app was running (replaced, shortened, emptied or
  written to by another program): entries wait until the original is put back.

Without a data folder the entries wait too: until the folder can be created, or,
when the system gives no folder at all, until they are lost at close.

**A broken file is left as it is.** The app does not repair, move or delete it.
New entries are added behind what is there, and an `AUDIT_CHAIN_WARNING` entry
records the line. The warning returns at every start until the file is moved away.
`verify_audit_chain` and the exported report say the chain is not valid for a
broken file and for one that could not be read. They describe the entries the app
holds, not a file that goes missing or changes while the app runs. When a write
finds such a file, the message after `Export report` says that it is not checked.

**A break does not show its cause or who made it.** Usual causes:

- versions up to 1.0.2 started a new chain at every launch;
- two copies of the app running at once, which versions up to 1.15.0 allow;
- a manual edit of the file;
- a power loss or a killed process during a write: the torn line stays in the file.

**Where the state shows:** a warning bar above every view, the Audit trail view
and the Logs view. The window reads the state with `get_audit_status` once a
second. `Hide` hides the bar only, until a new kind of problem appears or the app
starts again.

## Quality notes

- User-logic faults (e.g. divide-by-zero, arithmetic overflow, out-of-range
  address) → **FAULT / STOP** with a typed `ScanError` — **never a panic** in the
  scan path (verified by a deterministic fuzz sweep in the engine tests).
- A timer number (TON, TOF, RTO, TP) or counter number (CTU, CTD, CTUD) used twice in
  enabled networks, and a bit address such as `R1.3` used as a word operand of
  MOVE, MATH or CMP, are compile errors; a saved program with a repeated number
  has to be renumbered by hand.
- Program integrity: SHA-256 of compiled bytecode.
- **Audit trail spans restarts:** the SHA-256 hash chain continues from
  `audit_trail.jsonl`, which is checked at every start; [Audit log](#audit-log)
  says what the check finds and what it does not.
- Release profile: LTO, `panic = "abort"`, stripped symbols.

**Not certified** for safety-critical or clinical use — see [SECURITY.md](../SECURITY.md).
