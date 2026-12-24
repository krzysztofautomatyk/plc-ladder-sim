---
last_mapped_commit: 64820c2a0f8fbc287048d51513832e4fdd7bb257
last_mapped_at: 2026-12-24
---
# External Integrations

**Analysis Date:** 2026-12-24

## Summary

The application is a self-contained desktop simulator. It makes no outbound network calls to third-party APIs, cloud services, or databases. The only network surface is a local Modbus TCP slave that SCADA/HMI clients may connect to, plus the in-process Tauri IPC bridge between the Svelte frontend and the Rust backend.

## APIs & External Services

**Third-party SaaS / cloud APIs:**
- None detected. No HTTP client crates in `src-tauri/Cargo.toml` (no `reqwest`, `hyper`, `ureq`). No `fetch(`, `WebSocket`, or `XMLHttpRequest` usage under `src/`.

**Industrial protocol (inbound, served by the app):**
- Modbus TCP slave (server role) - exposes the simulated PLC process image to external SCADA/HMI clients.
  - Library: `tokio-modbus` 0.16.1 with `tcp-server` feature (`src-tauri/Cargo.toml`).
  - Implementation: `src-tauri/src/plc/modbus.rs` (start/stop, port), `src-tauri/src/plc/modbus_map.rs` (address map / translation matrix), `src-tauri/src/plc/memconfig.rs` (memory configuration).
  - Bind: `127.0.0.1` by default. Default port `5020` (`docs/MODBUS.md`, `docs/SETUP.md`). Port is changeable from the Modbus view (command `set_modbus_port` in `src-tauri/src/commands.rs`).
  - Function codes: FC 01-06, 15, 16 (`docs/MODBUS.md`).
  - Writes are disabled by default; enabled through `set_modbus_write_enabled` (`src-tauri/src/commands.rs`). Write-protect policy returns exception `0x02` in Strict mode.
  - Frontend control: `src/features/modbus/` (Modbus configuration UI), invoked through `src/shared/lib/api.ts`.
  - Docs: `docs/MODBUS.md`, `docs/WATER_TANK_MODBUS_MAP.md`, `docs/WATER_TANK_PUMP_STATION.md`.
  - Auth: none (Modbus TCP has no authentication). Mitigation is localhost-only binding and write gating.

## Frontend-to-Backend IPC (Tauri)

**Mechanism:** Tauri v2 `invoke` commands and events.
- Frontend wrapper: `src/shared/lib/api.ts` - imports `invoke` from `@tauri-apps/api/core` (line ~23) and `listen` from `@tauri-apps/api/event` (lines ~181, ~193, ~205).
- Backend handlers: `src-tauri/src/commands.rs`, marked `#[tauri::command]`. Examples: `start_simulation`, `stop_simulation`, `update_program`, `export_program_json`, `import_program_bytecode`, `start_modbus`, `set_modbus_map`, `get_audit_entries`, `verify_audit_chain`, `get_logs`, `set_memory_config`.
- Registration: `tauri::generate_handler![...]` in `src-tauri/src/lib.rs` (command list around lines 100-130).
- Events: emitted from Rust and consumed via `listen` in `src/shared/lib/api.ts`.
- Security: CSP in `src-tauri/tauri.conf.json` restricts `connect-src` to `'self'`, `ipc:`, and `http://ipc.localhost`. Capabilities in `src-tauri/capabilities/` grant only `core:default`, `core:event:default`, `core:window:default`. No Tauri plugins (filesystem, shell, http, dialog) are enabled.

**Browser fallback:** When not running inside Tauri, backend calls fall back to mocks (`docs/SETUP.md`, "Frontend only").

## Data Storage

**Databases:**
- None. No database client, ORM, or database driver in `src-tauri/Cargo.toml` or `package.json`.

**Local file storage:**
- Audit trail: append-only JSON Lines file `audit_trail.jsonl`, path resolved via Tauri `app_data_dir()` in `src-tauri/src/lib.rs` (around line 49-51), written by `src-tauri/src/audit.rs`. Each entry is SHA-256 hash-chained (`sha2` in `src-tauri/src/audit.rs`). Chain is restored and verified on startup.
  - macOS: `~/Library/Application Support/com.plc-ladder-sim.pro/audit_trail.jsonl`
  - Linux: `~/.local/share/com.plc-ladder-sim.pro/audit_trail.jsonl`
  - Windows: `%APPDATA%\com.plc-ladder-sim.pro\audit_trail.jsonl`
- Application logs: `tracing` output via `src-tauri/src/lib.rs` (`tracing-subscriber` with `fmt` and `json` layers, `tracing-appender` for rolling files), in-memory buffer in `src-tauri/src/logbuf.rs`, exposed through `get_logs` / `clear_logs` commands.
- Program files: user-driven JSON export/import (`export_program_json`, `import_program_json`) and bytecode export/import (`export_program_bytecode`, `import_program_bytecode`) in `src-tauri/src/commands.rs`. Paths are chosen by the user; no fixed project-level data directory.
- Example programs: `programs/` directory in the repository.

**File Storage:**
- Local filesystem only. No cloud object storage (S3, GCS, Azure Blob) detected.

**Caching:**
- None. In-memory state only (`parking_lot`, `dashmap`, process image in `src-tauri/src/plc/memory.rs`).

## Authentication & Identity

**Auth provider:**
- None. The application has no user accounts, login, or OAuth flows. Modbus TCP is unauthenticated by protocol design; access control relies on localhost binding and the write-enable switch.

**Audit integrity:**
- Not authentication. SHA-256 hash chain in `src-tauri/src/audit.rs` provides tamper-evidence for the audit log only.

## Monitoring & Observability

**Error tracking:**
- None (no Sentry, Bugsnag, or similar SDK detected).

**Logs:**
- `tracing` crate with `RUST_LOG` env filter (`docs/SETUP.md`). Output goes to stdout, the in-app log buffer (`src-tauri/src/logbuf.rs`), and rolling files via `tracing-appender`.
- Audit trail (`audit_trail.jsonl`) as described above.

**Security scanning (CI):**
- `cargo audit` job in `.github/workflows/ci.yml`.
- Dependabot configured in `.github/dependabot.yml`.

## CI/CD & Deployment

**Hosting / distribution:**
- GitHub repository `krzysztofautomatyk/plc-ladder-sim` (URL in `package.json` `repository` field).
- Releases: GitHub Actions workflow `.github/workflows/release.yml` using `tauri-apps/tauri-action@v0`. Matrix: macOS (arm64 and x64), Ubuntu 22.04, Windows. Process in `docs/RELEASES.md`.

**CI Pipeline:**
- GitHub Actions, `.github/workflows/ci.yml`:
  - `frontend` job: Node 20, `npm ci`, `npm run build`, `npm run test`, `npm run check`.
  - `rust` job: `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features` (working directory `src-tauri`).
  - `supply-chain` job: `cargo audit`.
  - `coverage` job: `cargo llvm-cov --all-features --summary-only`.
- `.github/workflows/copilot-setup-steps.yml` - environment setup for GitHub Copilot agent.
- Actions used: `actions/checkout@v4`, `actions/setup-node@v4`, `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2`, `taiki-e/install-action@v2`, `tauri-apps/tauri-action@v0`.

**Code signing / notarization:**
- Not configured. Builds are unsigned open-source artifacts (`docs/RELEASES.md`, `docs/SETUP.md`). No signing secrets referenced in `src-tauri/tauri.conf.json`.

## Environment Configuration

**Required environment variables:**
- None required for build or run.

**Optional environment variables:**
- `RUST_LOG` - log level filter.
- `TAURI_DEV_HOST` - remote HMR host for Vite.
- `TAURI_ENV_PLATFORM`, `TAURI_ENV_DEBUG` - set by Tauri CLI during builds.

**Secrets location:**
- No secrets are used by the application. `.gitignore` excludes `.env*`, `*.pem`, `*.key`, and `secrets/` as a precaution. Existence of any such files was not inspected for contents.

## Webhooks & Callbacks

**Incoming:**
- None. No HTTP server; the only listener is the Modbus TCP slave (`127.0.0.1:5020` default), which is a protocol endpoint, not a webhook.

**Outgoing:**
- None. No webhook calls, callbacks, or outbound HTTP.

---

*Integration audit: 2026-12-24*
