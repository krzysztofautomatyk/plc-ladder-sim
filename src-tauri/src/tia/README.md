# TIA Portal

| Subject | Modules |
| --- | --- |
| A ladder project to TIA Portal and back | `export.rs`, `import.rs`, `sync.rs` (changes on both sides), `station.rs` (example) |
| The steps of a transfer | `service.rs`: look, preview, apply, read back; `commands.rs` for the window |
| A whole project to look at | `mirror.rs`, `refs.rs`, `find.rs`, `logic.rs` (everything in a block that runs, GRAPH as well), `panel.rs`, `pictures.rs`, `starts.rs`, `trace.rs` |
| Changed S7 blocks back to TIA Portal | `write.rs` with `write/` (LAD and FBD, STL, SCL, GRAPH, interfaces; `samples.rs`: versions of instructions from the other blocks) puts a block on top of the file that TIA Portal has now; `service/give_back.rs`: plan, send, read back |
| A project as text | `readable.rs`, `document.rs` |
| The worker | `bridge.rs` compiles and runs `src-tauri/tia-bridge/`; `access.rs` |
| Basics | `model.rs`, `xml.rs` |

A changed block is never written blindly: `write::block` reads its own file again and refuses when it would not say the same
as the editor. What it has no pattern for is an error with its place, not a guess.

Rules:

- Never an original project, always a copy. Nothing is downloaded to a real PLC. No password is bypassed.
- Every changed byte of the worker makes TIA Portal ask the user for access again.
- Tests with a real TIA Portal are `tia_lab_*` in `tests/lab.rs`, ignored by default.
- No names, addresses or files of real plants in code or tests.
