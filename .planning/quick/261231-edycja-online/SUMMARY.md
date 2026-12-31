---
status: complete
date: 2026-12-31
---
# Online change, Simulation mode, menu of the navigator

- Online change for the ladder PLC (`plc/engine/exchange.rs`) and the simulated S7 (`s7/sim/change.rs`, `s7/exec/carry.rs`):
  trial on a copy, exchange between two scans, or a refusal with the reason; the old program runs on.
- One switch Edit | Simulation; a left click writes a value once, the right button forces and releases.
- Right-click menus on the project, the S7 tree and the pages of the navigator.
- Checked: cargo test, clippy, fmt, vitest, svelte-check, structure, e2e, `npm run test:desktop` (23 checks, real scan).
- Not done: momentary button for inputs, warning for an output that no network writes any more.
- Not committed: the owner did not ask for it.
