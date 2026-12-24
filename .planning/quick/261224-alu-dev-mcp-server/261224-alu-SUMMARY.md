---
phase: quick-261224-alu
plan: 01
subsystem: dev-tooling
tags: [mcp, tauri, webview, testing, security]
status: complete

requires: []
provides:
  - "Dev-only MCP server in the Tauri process with one tool, ui_eval (feature dev-mcp)"
affects: [phase-01-uat]

tech-stack:
  added: []
  patterns:
    - "Dev-only code gated by cfg(all(feature, debug_assertions))"
    - "Injected eval function, so the HTTP and JSON-RPC handling is tested over tokio::io::duplex"

key-files:
  created:
    - src-tauri/src/dev_mcp.rs
  modified:
    - src-tauri/Cargo.toml
    - src-tauri/src/lib.rs
    - docs/SETUP.md

key-decisions:
  - "The reply is followed by a bounded drain of unread input, so an early refusal is not lost to a connection reset"
  - "read_timeout is a Server field (10 s in production), so the stalled-request path is tested"

requirements-completed: [QUICK-261224-alu]

estimate:
  tokens: 45000
  tasks: 2
actuals:
  tokens: 10078
  tasks: 2
  commits: 3
commits: 3
plan_head_before: 2d94ed95eb3f12aec448bffe6598d742f3076d46
plan_head_after: e040fcd6997233240a0f9f78289411e4b8d716ad

duration: 4min
completed: 2026-12-24
---

# Quick Task 261224-alu: Dev MCP server Summary

**A token-protected MCP server on 127.0.0.1:5030 inside the debug app, whose `ui_eval` tool runs a function body in the real main window and returns the result as JSON.**

## Accomplishments

- `src-tauri/src/dev_mcp.rs`: configuration from the environment, loopback listener, capped HTTP parser, JSON-RPC, `ui_eval` with a wrapper that always returns one JSON string. 12 tests.
- Feature `dev-mcp`, empty and off by default. `Cargo.lock`, `tauri.conf.json`, capabilities, `src-tauri/src/plc` and `src` are unchanged.
- `docs/SETUP.md`: variables, run and connect instructions, security caveat.

## Commits

1. `ae697de` test(261224-alu): add failing tests for the dev MCP server (RED: 11 of 12 failed against stubs)
2. `04b907f` feat(261224-alu): add dev-only MCP server with ui_eval tool (GREEN)
3. `e040fcd` docs(261224-alu): describe the dev MCP server

## How to run

```bash
export PLC_MCP_TOKEN="$(openssl rand -hex 32)"
npm run tauri:dev -- --features dev-mcp
```

A client sends `POST http://127.0.0.1:5030/mcp` with `Authorization: Bearer <token>`,
`Content-Length` (chunked bodies are refused), no `Origin` header, and one JSON-RPC
object as the body. No session id; one request per connection.

## Verification

- fmt, clippy `-D warnings` and `cargo test` clean with and without the feature (98 and 86 tests).
- Release check: `dev_mcp.rs` is absent from the release dep-info with `--all-features`, present in debug.
- Live run against the real window: value returned, 401 without a token, 403 with an `Origin`.
- Extra live probe: initialize, string and object results, syntax error, exception, returned promise and returned function behaved as specified; the app answered afterwards; the listener was bound to 127.0.0.1 only; the token did not appear in the log; a Node `fetch` client was accepted.
- Frontend (untouched): svelte-check 0/0, vitest 104 passed, build OK.
- After each live run ports 1500 and 5030 were free and no started process remained.
- A script that never answers was tested only with the fake webview, not live.

## Deviations from Plan

**1. [Rule 2 - Missing critical] Drain after the reply**
- **Found during:** Task 1
- **Issue:** closing a socket with unread input (for example after 401 or 413) can reset the connection and lose the reply.
- **Fix:** after writing and shutting down, read and discard the rest, at most 272 KiB and 1 s.
- **Commit:** 04b907f

Small additions: status codes 408, 411 and 431 for the timeout, missing length and oversized header block; a note in the docs that `claude mcp add` stores the header in the client config.

## Known Stubs

None.

## TDD Gate Compliance

RED (`ae697de`) precedes GREEN (`04b907f`). No refactor commit.

## Notes for the phase 1 UAT

- `ui_eval` is synchronous. After a click, IPC and Svelte updates land later, so read the result in a separate call.
- Calls made before the page has loaded return `isError` ("dropped"); retry.
- `tauri dev` restarts the app when files under `src-tauri/` change, which resets the simulator state.

## Self-Check: PASSED

- FOUND: src-tauri/src/dev_mcp.rs, src-tauri/Cargo.toml, src-tauri/src/lib.rs, docs/SETUP.md
- FOUND: ae697de, 04b907f, e040fcd (ancestors of HEAD)
