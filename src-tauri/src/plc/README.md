# The ladder PLC

The window sends a program as JSON, `compiler` makes bytecode of it and `engine` runs that in a thread of its own over
`memory`. Nothing here knows Tauri.

| Module | What it does | Parts |
| --- | --- | --- |
| `compiler.rs` | program → bytecode, hash | `program` (JSON), `lower`, `bytecode`, `numbers` (INT, DINT, REAL), `operands`, `address`, `package`, `demo` |
| `engine.rs` | the scan and its thread | `execute` (interpreter), `blocks` (timers, counters), `values`, `operands`, `clock`, `events`, `errors`, `offline` (a run without a thread), `exchange` (another program in RUN, tried on a copy first) |
| `memory.rs` | process image I, Q, M, R, MR, IW | `access`, `forces`, `layout`, `points`, `snapshot`, `copy` |
| `memconfig.rs` | sizes of the areas | |
| `modbus.rs` | Modbus TCP slave | `controller`, `server`, `requests`, `mapping` |
| `modbus_map.rs` | which address shows what, and who may write | `rules`, `defaults` |
| `frame_guard.rs` | refuses broken Modbus frames | |
| `write_log.rs` | audit entries of Modbus writes | |
| `notation.rs` | networks as text: `(I0 \| Q0) & !I1 -> Q0` | `tokens`, `reader`, `format`, `address` |
| `siemens.rs` | addresses as Siemens writes them | |
| `symbols.rs` | PLC tags | |
| `trace.rs` | samples of every scan for the chart | |
| `exercise.rs` | checks the program of a learner; the tasks are in `src/features/exercises/exercises.json` | |

Rules:

- The scan never panics: checked arithmetic, bounds-checked memory, faults as `ScanError`. A release aborts on a panic.
- Every change of what a program does has a test, and a line in `docs/COMPATIBILITY.md` if a real S7 does it otherwise.
- New bytecode instructions go to the end of the enum: exported files count by position.
- What only the window shows (labels, comments) never changes the hash of the bytecode.
