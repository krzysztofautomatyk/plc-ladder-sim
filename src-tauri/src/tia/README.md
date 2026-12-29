# TIA Portal

| Subject | Modules |
| --- | --- |
| A ladder project to TIA Portal and back | `export.rs`, `import.rs`, `sync.rs` (changes on both sides), `station.rs` (example) |
| The steps of a transfer | `service.rs`: look, preview, apply, read back; `commands.rs` for the window |
| A whole project to look at | `mirror.rs`, `refs.rs`, `find.rs`, `panel.rs`, `pictures.rs`, `starts.rs`, `trace.rs` |
| A project as text | `readable.rs`, `document.rs` |
| The worker | `bridge.rs` compiles and runs `src-tauri/tia-bridge/`; `access.rs` |
| Basics | `model.rs`, `xml.rs` |

Rules:

- Never an original project, always a copy. Nothing is downloaded to a real PLC. No password is bypassed.
- Every changed byte of the worker makes TIA Portal ask the user for access again.
- Tests with a real TIA Portal are `tia_lab_*` in `tests/lab.rs`, ignored by default.
- No names, addresses or files of real plants in code or tests.
