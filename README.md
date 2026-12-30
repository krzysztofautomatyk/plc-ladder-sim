# PLC Ladder Simulator Pro

**Desktop PLC Ladder Diagram (LAD) editor and real-time simulator** with a built-in **Modbus TCP slave** for SCADA / lab integration.

[![Release](https://img.shields.io/github/v/release/krzysztofautomatyk/plc-ladder-sim?include_prereleases&label=release)](https://github.com/krzysztofautomatyk/plc-ladder-sim/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?logo=tauri)](https://tauri.app)
[![Svelte](https://img.shields.io/badge/Svelte-5-FF3E00?logo=svelte)](https://svelte.dev)
[![Rust](https://img.shields.io/badge/Rust-1.92+-orange?logo=rust)](https://www.rust-lang.org)

| Layer | Stack |
|--------|--------|
| Desktop shell | **Tauri v2** |
| Core engine | **Rust** (Tokio scan cycle, bytecode) |
| UI | **Svelte 5** + TypeScript |
| Fieldbus | **Modbus TCP** slave (default port **5020**) |
| Audit | SHA-256 **hash-chained** audit trail |

> **Disclaimer:** Training / lab / integration tool. Practices inspired by high-assurance systems (fault → STOP, program hash, audit chain, minimal Tauri capabilities). **Not certified** as a safety PLC or medical device. See [SECURITY.md](./SECURITY.md).

---

## Install

### Prebuilt desktop apps (recommended)

Download the installer for your OS from the latest GitHub Release (same pattern as [ProjectToText](https://github.com/krzysztofautomatyk/ProjectToText/releases)):

**→ [Releases](https://github.com/krzysztofautomatyk/plc-ladder-sim/releases/latest)**

| Platform | Typical assets |
|----------|----------------|
| **Windows** | `.msi` / `.exe` (NSIS) |
| **macOS** | `.dmg` (Apple Silicon + Intel) |
| **Linux** | `.deb` / `.AppImage` |

After install, launch **PLC Ladder Simulator Pro** from Applications / Start Menu.

v1 builds are **unsigned** (expect Gatekeeper / SmartScreen prompts). Details: [docs/RELEASES.md](./docs/RELEASES.md).

---

## Features

- **Project-centric workspace** — multiple independent projects with stable `ProjectId`, favorites, drag & drop, one-click switching, versioned `.plcproj` v2 with v1 migration, atomic save/backup recovery and Auto Save ([details](./docs/PROJECT_CENTRIC_IDE.md))
- **Main entry point calling real PLC programs** — `Main → Transport`, `Operator`, `Auxiliary`; missing/duplicate/cyclic calls are detected before RUN ([details](./docs/PROJECT_CENTRIC_IDE.md))
- **Premium Light / Dark / System UI** — quick icons with configurable shortcuts, Project Navigator, editor tabs, docked/floating Watch/Force panel, status bar ([screenshots](./docs/screenshots/))
- **Graphical LAD editor** — rungs, drag-and-drop, multi-coil stack, address dialog (I/Q/M/R, `R1.x`)
- **Bit logic** — NO / NC contacts, rising / falling edge, coil, negated coil, **SET / RESET**
- **Parallel OR branches** on rungs
- **Timers / counters** — TON, TOF, RTO, TP, CTU, CTD, CTUD; SR, RS, P_TRIG, N_TRIG; MIN, MAX, MOD, bit operations and shifts, LIMIT, SEL, MUX, NORM_X, SCALE_X
- **PLCopen XML** — LD programs to and from CODESYS, OpenPLC and others ([details](./docs/PLCOPEN.md))
- **Siemens projects** — S7-1200/1500 addresses, tags, OB1/FC/DB, and transfer to **TIA Portal** and back over Openness ([details](./docs/en/TIA_PORTAL.md))
- **Siemens S7 simulator** — runs an imported TIA Portal program inside the app: LAD, FBD, SCL, STL and GRAPH with live values, forcing, watch curves and saved states; a simulated plant with drives, sensors and carriers; start signals and a 2D visualization of the line that you or an AI client draw and edit; editors for its blocks; tells what it leaves out; a packing line to try it on is included ([details](./docs/en/S7_SIMULATOR.md))
- **Math / MOVE / Compare / CONV** — words, INT, DINT and REAL
- **Exercises** — 27 tasks from start/stop to sequences and scaling a measurement; the simulator checks the program and says what is wrong and when
- **Polish and English** window
- **Real-time scan** — cycle **5–100 ms**, live power-flow highlight
- **Modbus TCP slave** — coils, discrete, holding & input registers
- **Symbol table** + Modbus map UI
- **Export / import** — program JSON + bytecode
- **Audit trail** — SHA-256 hash chain kept in a file, with report export; the check at every start finds entries changed or removed inside the file, not a rewritten file or a cut-off end ([details](./docs/ARCHITECTURE.md#audit-log))

---

## Quick start (from source)

```bash
git clone https://github.com/krzysztofautomatyk/plc-ladder-sim.git
cd plc-ladder-sim
npm install
npm run tauri:dev
```

Prerequisites and troubleshooting: **[docs/SETUP.md](./docs/SETUP.md)**.

Frontend-only UI work: `npm run dev` → http://localhost:1500 (mock backend).

---

## Documents

| For | |
|-----|---|
| Users | [Podręcznik](./docs/PODRECZNIK.md) · [Manual](./docs/MANUAL.md) · [Known limitations](./docs/en/LIMITATIONS.md) · [Znane ograniczenia](./docs/OGRANICZENIA.md) · [Support](./docs/en/SUPPORT.md) · [Wsparcie](./docs/WSPARCIE.md) |
| IT | [Installing in a company](./docs/DEPLOYMENT.md) · [Privacy](./docs/PRIVACY.md) · [Security](./SECURITY.md) |

---

## Architecture

```
UI (Svelte 5) ──invoke/events──▶ Tauri commands
                                      │
                    compiler (AST→bytecode) → PlcEngine (scan)
                                      │
                                 PlcMemory (shared process image)
                                      │
                              Modbus TCP :5020
```

- Map of the folders, where a new thing goes: **[docs/STRUCTURE.md](./docs/STRUCTURE.md)**
- How the parts work together: **[docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md)**
- Project-centric IDE, `.plcproj` lifecycle: **[docs/PROJECT_CENTRIC_IDE.md](./docs/PROJECT_CENTRIC_IDE.md)**
- What is checked before every release: `npm run verify` ([scripts/checks.mjs](./scripts/checks.mjs))
- Modbus map & diagnostics: **[docs/MODBUS.md](./docs/MODBUS.md)**
- Installers & tags: **[docs/RELEASES.md](./docs/RELEASES.md)**
- AI over MCP: reads the whole project, also an imported S7 one, tests on a copy, writes ladder programs and Modbus maps that you approve and, with a separate access, operates the simulation (prototype): **[docs/INDUSTRIAL_MCP.md](./docs/INDUSTRIAL_MCP.md)**
- AI agents & GitHub Copilot (PL/EN): **[docs/AI_AGENTS.md](./docs/AI_AGENTS.md)**

### Instruction packages (frontend)

Each IEC instruction lives in its own folder:

```
src/shared/ladder/elements/contact-no/
  definition.ts   # factory, labels, help
  glyph.svelte    # pure SVG graphic
  index.ts
```

NO and NC are **separate** packages. New instruction = new folder + one registry line.

---

## Demo program

The first start offers the first exercise; [**Water_Tank_Dual_Pump**](./docs/WATER_TANK_PUMP_STATION.md) stands in the navigator. The **Demo** icon (magic wand) at the top loads **Demo_Start_Stop**:

1. **(I0 OR Q0) AND NOT I1 → Q0** — seal-in via OR branches  
2. **Q0 → TON 2000 ms → Q1**  
3. **I2** edges → **CTU** → **Q2** (reset **I3**)  
4. Compare / MOVE demo rungs as shipped  

Toggle inputs in the **Process Image** panel while RUN is active.

---

## Development

```bash
npm run build                 # frontend production build
npm run verify                # all checks, as before a release
npm run structure             # file size, imports, paths in the documentation
cd src-tauri && cargo test    # engine / compiler tests
```

Contributing guide: [CONTRIBUTING.md](./CONTRIBUTING.md).

Checks and installers run on the maintainer's own computers (`npm run verify`, `scripts/release.ps1`), not on GitHub. The application checks for updates and installs them after a click.

---

## Trademarks

This project is not affiliated with Siemens AG and not endorsed or tested by it. SIMATIC, STEP 7, TIA Portal, S7-1200, S7-1500,
S7-GRAPH, PLCSIM, SINAMICS and WinCC are trademarks of Siemens. They are named only to say what the simulator works with. No file of Siemens
is distributed with it. Other names belong to their owners.

## License

[MIT](./LICENSE) © PLC Ladder Simulator contributors
