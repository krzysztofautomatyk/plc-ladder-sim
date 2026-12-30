# Setup — PLC Ladder Simulator Pro

Development and SCADA lab setup guide.

## 1. Prerequisites

| Tool | Version | Notes |
|------|---------|--------|
| **Rust** | 1.92+ | [rustup.rs](https://rustup.rs) |
| **Node.js** | 22.12+ LTS | npm included |
| **Platform deps** | OS-specific | [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) |

### macOS

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
brew install node   # example
```

### Linux (Debian/Ubuntu)

```bash
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Windows

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (C++ workload)
- [Rust](https://rustup.rs) and [Node.js](https://nodejs.org)
- WebView2 (usually preinstalled on Windows 10/11)

All of it at once, on a new computer: `powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1 -Install`
(what else to bring along: [NOWY_KOMPUTER.md](NOWY_KOMPUTER.md), in Polish).

## 2. Install & run

```bash
git clone https://github.com/krzysztofautomatyk/plc-ladder-sim.git
cd plc-ladder-sim
npm install
npm run tauri:dev
```

First run compiles the Rust core (several minutes). Later runs are incremental.

### Production build (local)

```bash
npm run tauri:build
```

Artifacts: `src-tauri/target/release/bundle/`  
Prebuilt installers for all platforms: see [RELEASES.md](./RELEASES.md).

### Frontend only (UI iteration)

Backend calls fall back to mocks when not running under Tauri:

```bash
npm run dev
# http://localhost:1500
```

## 3. Environment variables

| Variable | Purpose |
|----------|---------|
| `RUST_LOG` | e.g. `info,plc_ladder_sim_lib=debug` |
| `TAURI_DEV_HOST` | Vite HMR host (optional) |
| `PLC_MCP_TOKEN` | Bearer token of the dev MCP server, 32+ characters (`dev-mcp` builds only) |
| `PLC_MCP_PORT` | Port of the dev MCP server (default `5030`) |
| `PLC_INDUSTRIAL_MCP_CONFIG` | Configuration file of the read-only [industrial MCP server](INDUSTRIAL_MCP.md), instead of the MCP view of the window |
| `PLC_GITHUB_CLIENT_ID` | At build time: turns on signing in to GitHub [through the browser](en/GITHUB.md#sign-in-through-the-browser) |

```bash
RUST_LOG=debug npm run tauri:dev
```

### Dev MCP server (agents)

A development-only [MCP](https://modelcontextprotocol.io) server inside the app
process lets an agent read and click the real app window. It needs the `dev-mcp`
Cargo feature **and** `PLC_MCP_TOKEN`:

```bash
export PLC_MCP_TOKEN="$(openssl rand -hex 32)"
npm run tauri:dev -- --features dev-mcp
```

Connect with MCP over HTTP at `http://127.0.0.1:5030/mcp`, sending
`Authorization: Bearer <token>`. For example, from a shell that has the token:

```bash
claude mcp add --transport http plc-sim http://127.0.0.1:5030/mcp \
  --header "Authorization: Bearer $PLC_MCP_TOKEN"
```

| Tool | Arguments | What it does |
|------|-----------|--------------|
| `ui_eval` | `js` | Runs the body of a synchronous function in the main window; `return` gives the result, which must be JSON-serializable. Promises are not awaited |
| `window` | `action`: `state`, `close`, `minimize`, `restore`, `focus`, `resize` (with `width`, `height`) | Reads or controls the main window. `close` is a close request, as from the close button, so the app asks about unsaved edits |
| `menu` | `action`: `list`, `quit` | Lists the native menu, or runs what the app's own Quit item runs. It does not press the item or its shortcut |
| `logs` | `limit` (50), `level` (`info`) | The latest lines of the in-app log |
| `plc_state` | — | Run state, fault, scan count, program hash, outputs Q that are on and the Modbus status, read from the backend and not from the window |

For example, `ui_eval` with this `js` returns the text of the window:

```js
return document.body.innerText;
```

> **Caveat:** whoever holds the token can do anything the UI can, including
> enabling Modbus writes. Use a fresh token per session and do not commit it
> (`claude mcp add` stores the header in your Claude Code config; remove the entry
> with `claude mcp remove plc-sim` afterwards). The server is off by default,
> listens on `127.0.0.1` only, refuses requests carrying an `Origin` header, and
> is never part of a release build.

### The real application in a test

```bash
npm run test:desktop
```

builds a debug version with the identifier `com.plc-ladder-sim.e2e`, opens its window for some seconds and drives it: the scan, a FAULT,
Modbus TCP, the example for S7 and the audit log after a restart. It has a data folder and secrets of its own, so nothing of yours is
touched, and it removes them at the end. The first build takes some minutes (`src-tauri/target/desktop`); `-- --no-build` uses the last one.

## 4. Demo workflow

1. Launch app; click **Demo** on the toolbar to load **Demo_Start_Stop**, which the next steps use
2. Click **▶ RUN**
3. Toggle **I0** (start) → **Q0** seal-in
4. Toggle **I1** (stop) → **Q0** drops
5. With **Q0** on, wait ~2 s → **Q1** (TON)
6. Pulse **I2** five times → **Q2** (CTU); **I3** resets
7. Optional: in the **Modbus TCP** view click **Enable Modbus** (and tick **Allow SCADA writes** if SCADA has to write), then connect SCADA to `:5020` — see [MODBUS.md](./MODBUS.md)

## 5. Tests & checks

```bash
cd src-tauri && cargo test && cd ..
npm run build
npm run check   # Svelte/TS check
```

On Windows the tests need no extra steps. Tauri needs a Windows manifest that asks
for Common Controls v6, and `tauri-build` (2.8 or later) links the one of the
application into every program of the package, the tests too.

## 6. Audit log location

| OS | Typical path |
|----|----------------|
| macOS | `~/Library/Application Support/com.plc-ladder-sim.pro/audit_trail.jsonl` |
| Linux | `~/.local/share/com.plc-ladder-sim.pro/audit_trail.jsonl` |
| Windows | `%APPDATA%\com.plc-ladder-sim.pro\audit_trail.jsonl` |

Only **one copy** of the app runs per user account: a second one says so and ends
(`application.lock` in the same folder). Versions up to 1.15.0 do not check this; there
the copy that finds the other one's entry in the log stops saving and warns.

**To start a new log:** Close the app, move `audit_trail.jsonl` to another place
(keep it, it is the record of the earlier sessions) and start the app again.

`NEW LOG` in the Audit trail view means that no file was there when the app started.
That is normal at the first start and after you moved the file; otherwise look for
the old file.

A warning bar above the views starts with `Audit log`. Entries that wait are
written only together with a new entry, so after a fix do any action, for example
toggle an input, before you close the app.

| Warning | What to do |
|---------|------------|
| `Audit log is not being saved.` with an `Error:` line | Free disk space or allow writing to the file, then do any action |
| `Audit log is not being saved.` The log file is missing | Put the file back and do any action. A restart starts a new log, and the entries not saved yet are lost |
| `Audit log is not being saved.` The log file was changed | Put the original file back and do any action. A restart continues the current file, and the entries not saved yet are lost |
| `Audit log file cannot be read.` | Close the app, fix access to the file and start it again. If the `Error:` line says that the file appeared after the start, a restart is enough |
| `Audit log: the hash chain breaks at line …` | New entries are still saved. To start a new log, see above. A break does not by itself mean that someone changed the file |
| `Audit log: the data folder cannot be created.` | Check that you can write to the location in the `Folder:` line, then do any action |
| `Audit log: no data folder.` | Check your user account, then restart the app. This session's entries are not saved |

A log of more than 20 MB is set aside at the next start as `audit_trail-<time>.jsonl` in the same folder. The first entry of the new
one, `AUDIT_LOG_SET_ASIDE`, holds its name and its last hash.

The log of the application (not the audit) is described in [DEPLOYMENT.md](./DEPLOYMENT.md#where-the-data-is).

What the check of the file finds, what it does not find and the usual causes of a
break: [Audit log](./ARCHITECTURE.md#audit-log).

## 7. Troubleshooting

| Symptom | Action |
|---------|--------|
| Port 5020 in use | Free the local port or change default in `src-tauri/src/plc/modbus.rs` |
| UI shows mock / no live scan | Use `npm run tauri:dev`, not Vite alone |
| Windows: `cargo test` ends with `0xc0000139` (`STATUS_ENTRYPOINT_NOT_FOUND`) before any test | The test program has no Common Controls v6 manifest — see [Tests & checks](#5-tests--checks) |
| Blank window | Check Vite port **1500** conflicts |
| A warning bar that starts with `Audit log` | See [Audit log location](#6-audit-log-location) |
| macOS Gatekeeper on downloaded app | Unsigned OSS builds — see [RELEASES.md](./RELEASES.md) |

## Version matrix

| Component | Target |
|-----------|--------|
| Tauri | 2.x |
| Svelte | 5.x |
| Vite | 8.x |
| tokio-modbus | 0.17.x |
| Rust edition | 2021 |
